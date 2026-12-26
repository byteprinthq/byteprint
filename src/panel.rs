//! Talking to a panel, on this machine or in a Docker container.
//! Only the panel's own commands change anything; values are passed as arguments, never built into scripts.

use crate::package::{self, Files, Manifest};
use crate::still::{self, Heard};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

const NO_DATABASE: &str = "The panel's database does not answer, so byp cannot see what is on. Start the database, then run the command again.";

const BOOT: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$c = config('database.connections.'.config('database.default'));
if (!in_array($c['driver'], ['mysql', 'mariadb'], true)) { fwrite(STDERR, 'only MySQL and MariaDB are supported'); exit(3); }
$run = function (array $names, array $extra, $in, $out) use ($c) {
  foreach ($names as $n) { $bin = trim((string) shell_exec('command -v '.escapeshellarg($n).' 2>/dev/null')); if ($bin !== '') break; }
  if ($bin === '') { fwrite(STDERR, implode(' or ', $names).' is not installed'); exit(4); }
  $to = empty($c['unix_socket']) ? ['--host='.$c['host'], '--port='.$c['port']] : ['--socket='.$c['unix_socket']];
  $tls = str_contains((string) shell_exec(escapeshellarg($bin).' --version 2>&1'), 'MariaDB') && empty($c['options']) ? ['--skip-ssl-verify-server-cert'] : [];
  $p = proc_open([$bin, ...$tls, ...$to, '--user='.$c['username'], ...$extra, $c['database']], [0 => $in, 1 => $out, 2 => STDERR], $pipes, null, ['MYSQL_PWD' => (string) $c['password'], 'PATH' => getenv('PATH')]);
  return proc_close($p);
};
"#;

/// Says what is there: the owner of a v2 panel, or "v1", its version and whether Blueprint is in it.
/// Everything runs as the owner of storage. A link there counts only if it belongs to the same user as its target.
const FIND: &str = r#"[ -f artisan ] || exit 9
if [ -f config/extensions.php ]; then [ -d storage ] && [ "$(stat -c %u storage)" = "$(stat -Lc %u storage)" ] && exec stat -Lc '%u %g' storage; exit 9; fi
[ -f config/pterodactyl.php ] || exit 9
printf 'v1 %s ' "$(sed -n "s/^ *'version' => '\([^']*\)'.*/\1/p" config/app.php | head -n 1)"
if [ -d .blueprint ] || [ -f blueprint.sh ]; then echo blueprint; fi"#;

/// The panel versions byp was tried with. A newer one works as long as its commands answer the way byp knows.
pub const TRIED: &str = "2.0";

/// Where panels usually are, for a machine without Docker.
const USUAL: &[&str] = &["/var/www/pterodactyl", "/var/www/panel", "/var/www/html/pterodactyl", "/srv/pterodactyl"];

/// Where a byp notes that it is putting the database back: beside the .env in a container, and on a machine in storage.
const LOADING: &[&str] = &["var/.byteprint-database.json", "storage/.byteprint-database.json"];

/// Folders the panel itself writes to.
const WRITABLE: &str = "extensions public/assets/extensions storage bootstrap/cache";
/// Only in folders named after their content: whatever lies elsewhere may change at the same address.
const DATES: &str = r#"for d in public/assets/extensions/*/*/; do d=${d%/}; v=${d##*/}
[ ${#v} = 64 ] && [ ! -L "$d" ] && [ ! -L "${d%/*}" ] || continue
case $v in *[!a-f0-9]*) continue ;; esac
TZ=UTC0 find "$d" -type f -exec touch -c -t 201601010000 {} + 2>/dev/null; done; true"#;

#[derive(Debug, Clone)]
pub enum Place {
    Host(String),
    Docker(String),
}

pub struct Panel {
    pub place: Place,
    /// `uid:gid` that owns the storage folder; everything runs as this user.
    owner: Option<(u32, u32)>,
    url: Option<String>,
    /// Goes along with every command as its environment, so that no value of it can be read in the list of processes.
    extra: Vec<(String, String)>,
}

/// The two secrets that make the database readable. Never shown, never logged.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    #[serde(rename = "APP_KEY")]
    pub app_key: String,
    #[serde(rename = "HASHIDS_SALT")]
    pub salt: String,
}

#[derive(Deserialize)]
pub struct Secrets {
    pub keys: Keys,
    /// Keys the container or service sets itself; the .env file cannot change those.
    pub fixed: Vec<String>,
    pub environment_only: bool,
    /// The panel's disk for uploads; "local" is storage/app/private.
    pub uploads: String,
    pub env: String,
}

#[derive(Debug, Deserialize)]
pub struct Mount {
    #[serde(rename = "Type")]
    pub kind: String,
    #[serde(rename = "Source", default)]
    pub source: String,
    #[serde(rename = "Destination")]
    pub target: String,
}

pub struct Output {
    pub ok: bool,
    pub out: Vec<u8>,
    pub err: String,
}

impl Output {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.out).into_owned()
    }

    /// The panel's own words for what went wrong, on one line.
    pub fn reason(&self) -> String {
        let all = format!("{}\n{}", self.text(), self.err);
        let lines: Vec<&str> = all.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let at = lines.iter().position(|l| l.starts_with("ERROR")).or_else(|| lines.iter().position(|l| l.contains("Exception")).map(|n| (n + 1).min(lines.len() - 1)));
        let line = at.or(lines.len().checked_sub(1)).map_or("no reason given", |n| lines[n]);
        let line = package::plain(line.trim_start_matches("ERROR").trim());
        if line.chars().count() > 220 { line.chars().take(220).collect::<String>() + "…" } else { line }
    }
}

#[derive(Debug, Clone)]
pub struct Installed {
    pub manifest: Manifest,
    pub enabled: bool,
    pub error: String,
    /// The panel runs it, but byp does not understand its extension.json.
    pub unread: bool,
}

/// What the panel still has under the name of an extension it cannot read, or that is not installed.
#[derive(Debug, Default, Deserialize)]
pub struct Rows {
    pub extension: Option<Row>,
    pub settings: Vec<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct Row {
    pub version: String,
    #[serde(deserialize_with = "yes")]
    pub enabled: bool,
}

/// The database gives 1, "1" or true.
fn yes<'de, D: serde::Deserializer<'de>>(from: D) -> Result<bool, D::Error> {
    Ok(matches!(serde_json::Value::deserialize(from)?.to_string().trim_matches('"'), "1" | "true"))
}

impl Rows {
    pub fn read(bytes: &[u8]) -> Self {
        serde_json::from_slice(bytes).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.extension.is_none() && self.settings.is_empty()
    }
}

/// Held as long as byp changes the panel. It lies in the panel itself, so everybody who works on this panel meets it.
pub struct Hold {
    child: std::process::Child,
    /// What a byp left in the panel about a database it was putting back. Read under the lock.
    pub note: Option<Vec<u8>>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        // The other side waits for the end of its input.
        drop(self.child.stdin.take());
        let _ = self.child.wait();
    }
}

#[derive(Debug, Clone, Default)]
pub struct State {
    pub version: String,
    pub extensions: BTreeMap<String, Installed>,
    /// The theme everybody sees; "classic" is the panel's own.
    pub theme: String,
    /// Why the panel shows its own look instead of that theme.
    pub theme_problem: Option<String>,
    /// Folders the panel cannot read, with its reason.
    pub invalid: BTreeMap<String, String>,
    /// The panel's own commands die while extensions are on.
    pub crashed: bool,
    /// Visitors see the maintenance page.
    pub closed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Web {
    Fine,
    Broken(String),
    Unknown(String),
}

/// In MB.
pub struct Room {
    pub disk: Option<u64>,
    pub memory: Option<u64>,
}

impl Panel {
    pub fn find(wanted: Option<&str>, url: Option<String>) -> Result<Self, String> {
        let mut panel = Panel::at(Self::place(wanted)?, None, url);
        if let Place::Docker(name) = &panel.place {
            // In the middle of a move byp itself has stopped it: then only the move says what to do.
            if let Some(why) = crate::moving::unfinished(Some(&format!("docker:{name}"))) {
                return Err(why);
            }
            crate::standin::need(name)?;
        }
        let found = panel.read(FIND, &[], &[], false)?;
        if let Some(old) = found.text().strip_prefix("v1 ") {
            return Err(v1_words(&panel.place_text(), old));
        }
        if !found.ok {
            return Err(match &panel.place {
                Place::Host(dir) => format!("There is no Pterodactyl v2 panel in {dir}."),
                Place::Docker(name) if found.err.contains("permission denied") => format!("Docker does not let you look into the container {name}. Run byp with sudo."),
                Place::Docker(name) => format!("There is no running Pterodactyl v2 panel in the container {name}."),
            });
        }
        let text = found.text();
        let mut ids = text.split_whitespace().filter_map(|n| n.parse().ok());
        panel.owner = ids.next().zip(ids.next());
        if let Place::Host(dir) = &panel.place && is_root() && panel.owner.is_none_or(|(uid, _)| uid == 0) {
            return Err(format!("The folder storage in {dir} belongs to root, so byp cannot see which user the panel runs as, and will not run it as root. Give it to the user of your web server first, for example: chown -R www-data:www-data {dir}/storage"));
        }
        Ok(panel)
    }

    fn place(wanted: Option<&str>) -> Result<Place, String> {
        Ok(match wanted {
            Some(w) if w.starts_with("docker:") => Place::Docker(w[7..].to_string()),
            Some(w) => Place::Host(whole(w)),
            None => match on_this_machine() {
                Some(folder) => Place::Host(folder),
                None => Self::in_docker()?,
            },
        })
    }

    /// A panel the caller knows already.
    pub fn at(place: Place, owner: Option<(u32, u32)>, url: Option<String>) -> Self {
        Panel { place, owner, url, extra: Vec::new() }
    }

    /// The same panel, with these values in the environment of every command.
    pub fn with(&self, extra: Vec<(String, String)>) -> Self {
        Panel { place: self.place.clone(), owner: self.owner, url: self.url.clone(), extra }
    }

    pub fn owner(&self) -> Option<(u32, u32)> {
        self.owner
    }

    /// Whatever panel is there: 1 or 2, its version, and whether Blueprint is in it.
    pub fn any(wanted: Option<&str>, url: Option<String>) -> Result<(Self, u8, String, bool), String> {
        let mut panel = Panel::at(Self::place(wanted)?, None, url);
        let found = panel.read(FIND, &[], &[], false)?;
        let text = found.text();
        let (kind, blueprint) = match text.strip_prefix("v1 ") {
            Some(rest) => (1, rest.contains("blueprint")),
            None if found.ok => (2, false),
            None if found.err.contains("permission denied") => return Err("Docker does not let you look into that container. Run byp with sudo.".into()),
            None => return Err(format!("There is no Pterodactyl panel here: {}. Say where it is with --panel /path/to/panel or --panel docker:NAME.", panel.place_text())),
        };
        let ids = panel.sh("[ -d storage ] && exec stat -Lc '%u %g' storage", &[], &[], false)?.text();
        let mut ids = ids.split_whitespace().filter_map(|n| n.parse().ok());
        panel.owner = ids.next().zip(ids.next());
        let version = panel.version()?;
        Ok((panel, kind, version, blueprint))
    }

    fn in_docker() -> Result<Place, String> {
        let names = Self::containers()?;
        // Nothing for v2, but one made for v1: looking at it gives the right words.
        if names.is_empty() && let Some(old) = v1_container(&Self::running()?) {
            return Ok(Place::Docker(old));
        }
        match names.as_slice() {
            [] => Self::fallen().map(Place::Docker).ok_or_else(|| "No panel found. Say where it is with --panel /path/to/panel or --panel docker:NAME.".into()),
            [one] => Ok(Place::Docker(one.clone())),
            many => Err(format!("There are several panels: {}. Pick one with --panel docker:NAME.", many.join(", "))),
        }
    }

    /// Running containers made from the panel's image.
    pub fn containers() -> Result<Vec<String>, String> {
        let text = Self::running()?;
        Ok(text.lines().filter_map(|l| l.split_once('\t')).filter(|(_, image)| image.contains("pterodactyl/panel")).map(|(name, _)| name.to_string()).collect())
    }

    /// The one container of a panel on this machine that is there and does not run.
    fn fallen() -> Option<String> {
        let list = docker().args(["ps", "-a", "--filter", "status=exited", "--format", "{{.Names}}\t{{.Image}}"]).output().ok()?;
        let text = String::from_utf8_lossy(&list.stdout).into_owned();
        let mut names = text.lines().filter_map(|l| l.split_once('\t')).filter(|(_, image)| image.contains("pterodactyl/panel")).map(|(name, _)| name.to_string());
        names.next().filter(|_| names.next().is_none())
    }

    /// Every running container with the image it was made from.
    fn running() -> Result<String, String> {
        let list = match docker().args(["ps", "-q"]).output() {
            Ok(list) if list.status.success() => String::from_utf8_lossy(&list.stdout).into_owned(),
            Ok(_) => return Err("There is no panel in /var/www/pterodactyl, and Docker does not answer. Start Docker, run byp with sudo, or use --panel /path/to/panel.".into()),
            Err(_) => return Ok(String::new()),
        };
        let ids: Vec<&str> = list.split_whitespace().collect();
        if ids.is_empty() {
            return Ok(String::new());
        }
        // `docker ps` forgets the name of the image once a newer one was pulled. A container that is gone by now only leaves out its own line.
        let about = docker().args(["inspect", "--type", "container", "--format", "{{.Name}}\t{{.Config.Image}}"]).args(&ids).output().map_err(|e| format!("Docker does not answer: {e}."))?;
        Ok(String::from_utf8_lossy(&about.stdout).lines().map(|l| l.trim_start_matches('/').to_string() + "\n").collect())
    }

    /// The name of this panel's folder among the restore points: readable, and never the same for two panels.
    pub fn key(&self) -> String {
        key_for(&match &self.place {
            // Through every link to where it really is.
            Place::Host(dir) => format!("host{}", std::fs::canonicalize(dir).map_or_else(|_| dir.clone(), |d| d.to_string_lossy().into_owned())),
            Place::Docker(name) => format!("docker-{name}"),
        })
    }

    /// The note is read up to 64 kB: anything longer is not one of byp's.
    /// Nobody else can change the panel through byp until this is dropped. Nothing when somebody does already.
    pub fn hold(&self) -> Result<Option<Hold>, String> {
        // The file artisan is there on every panel, so the lock leaves nothing behind and works on a full disk too.
        const HOLD: &str = r#"$f = @fopen('artisan', 'r+') ?: @fopen('artisan', 'r'); $busy = 0; $held = $f && flock($f, LOCK_EX | LOCK_NB, $busy); $note = '';
if ($held) foreach (array_slice($argv, 1) as $n) if (file_exists($n)) { $note = ' '.(is_file($n) ? bin2hex((string) @file_get_contents($n, false, null, 0, 65536)) ?: '-' : '-'); break; }
echo $held ? "held$note\n" : ($busy ? "busy\n" : "none\n"); while (fgets(STDIN) !== false);"#;
        let mut child = self.command("exec php -d display_errors=0 -d max_execution_time=0 -r \"$1\" -- \"$2\" \"$3\"", &[HOLD, LOADING[0], LOADING[1]], true, self.owner).spawn().map_err(|e| format!("The panel cannot be reached: {e}."))?;
        let mut answer = Vec::new();
        let mut out = child.stdout.take().ok_or("no output")?;
        let mut one = [0];
        while matches!(out.read(&mut one), Ok(1)) && one[0] != b'\n' {
            answer.push(one[0]);
        }
        let note = answer.strip_prefix(b"held ").map(|hex| hex.as_chunks::<2>().0.iter().filter_map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect());
        let hold = Hold { child, note };
        match answer.as_slice() {
            held if held.starts_with(b"held") => Ok(Some(hold)),
            b"busy" => Ok(None),
            _ => {
                let mut hold = hold;
                drop(hold.child.stdin.take());
                let mut why = String::new();
                if let Some(mut errors) = hold.child.stderr.take() {
                    let _ = errors.read_to_string(&mut why);
                }
                if why.contains("not found") {
                    return Err("PHP was not found on this machine. byp needs the same php command the panel uses; is it in the PATH of root?".into());
                }
                Err(format!("The panel could not be locked against a second change, so nothing was done. {}", package::plain(why.lines().next().unwrap_or("It gave no reason."))))
            }
        }
    }

    /// Whether another byp is changing the panel at this moment.
    pub fn busy(&self) -> bool {
        matches!(self.hold(), Ok(None))
    }

    /// What a byp left in the panel about a database it was putting back, for whoever only looks.
    pub fn loading_note(&self) -> Result<Option<Vec<u8>>, String> {
        let got = self.sh("for f; do [ -e \"$f\" ] && { echo yes; [ -f \"$f\" ] && head -c 65536 \"$f\"; exit 0; }; done; echo no", LOADING, &[], true)?;
        if got.out.starts_with(b"yes\n") { Ok(Some(got.out[4..].to_vec())) } else if got.ok { Ok(None) } else { Err(got.reason()) }
    }

    /// Leaves such a note, on the volume that also keeps the panel's .env. Nothing byp puts back writes over it.
    pub fn note_loading(&self, note: &[u8]) -> Result<(), String> {
        let script = r#"f=$2; [ -d var ] && f=$1; umask 077
if cat > "$f.part" && [ -s "$f.part" ]; then sync "$f.part" 2>/dev/null; mv -f "$f.part" "$f" && exit 0; fi; rm -f "$f.part"; exit 1"#;
        let done = self.sh(script, LOADING, note, true)?;
        if done.ok { Ok(()) } else { Err(done.reason()) }
    }

    pub fn forget_loading(&self) -> Result<(), String> {
        let done = self.sh("rm -f \"$@\"", LOADING, &[], true)?;
        if done.ok { Ok(()) } else { Err(done.reason()) }
    }

    /// Whether visitors see the maintenance page.
    pub fn closed(&self) -> bool {
        self.sh("[ -e storage/framework/down ] && echo closed", &[], &[], true).is_ok_and(|o| o.text().contains("closed"))
    }

    /// What a command has to add to find this panel, when byp would not come here on its own.
    pub fn must_be_named(&self, remembered: Option<&str>) -> Option<String> {
        let name = match &self.place {
            Place::Host(dir) => dir.clone(),
            Place::Docker(name) => format!("docker:{name}"),
        };
        if let Some(known) = remembered {
            return (known != name).then_some(name);
        }
        let alone = match &self.place {
            Place::Host(dir) => on_this_machine().is_some_and(|d| d == *dir),
            Place::Docker(_) => on_this_machine().is_none() && Self::containers().is_ok_and(|all| all.len() == 1),
        };
        (!alone).then_some(name)
    }

    pub fn place_text(&self) -> String {
        match &self.place {
            Place::Host(dir) => dir.clone(),
            Place::Docker(name) => format!("Docker, {name}"),
        }
    }

    /// Runs a fixed script in the panel folder. `off` keeps every extension out of the way.
    pub fn sh(&self, script: &str, args: &[&str], stdin: &[u8], off: bool) -> Result<Output, String> {
        self.run(script, args, stdin, off, self.owner)
    }

    /// The same for what only looks or hands something over: it ends when nothing comes for ten minutes. A command that changes the
    /// database is never ended like that, for nobody knows how far it is.
    pub fn read(&self, script: &str, args: &[&str], stdin: &[u8], off: bool) -> Result<Output, String> {
        self.run_for(script, args, stdin, off, self.owner, Some(still::most()))
    }

    fn command(&self, script: &str, args: &[&str], off: bool, owner: Option<(u32, u32)>) -> Command {
        let mut command = match &self.place {
            Place::Host(dir) => {
                // Away from the administrator's terminal: code of an extension could type into it.
                let mut c = if is_root() { Command::new("setsid") } else { Command::new("sh") };
                if is_root() {
                    c.arg("sh");
                }
                c.current_dir(dir);
                #[cfg(unix)]
                if let Some((uid, gid)) = owner.filter(|(uid, _)| *uid != 0 && is_root()) {
                    use std::os::unix::process::CommandExt;
                    c.uid(uid).gid(gid);
                }
                if off {
                    c.env("PTERODACTYL_EXTENSIONS_ENABLED", "false");
                }
                c.envs(self.extra.iter().map(|(name, value)| (name, value)));
                c
            }
            Place::Docker(name) => {
                let mut c = docker();
                c.args(["exec", "-i", "-w", "/app"]);
                if let Some((uid, gid)) = owner {
                    c.args(["-u", &format!("{uid}:{gid}")]);
                }
                if off {
                    c.args(["-e", "PTERODACTYL_EXTENSIONS_ENABLED=false"]);
                }
                for (name, value) in &self.extra {
                    c.args(["-e", name]).env(name, value);
                }
                c.args([crate::standin::name(name).as_str(), "sh"]);
                c
            }
        };
        command.arg("-c").arg(script).arg("byp").args(args);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        command
    }

    pub fn run(&self, script: &str, args: &[&str], stdin: &[u8], off: bool, owner: Option<(u32, u32)>) -> Result<Output, String> {
        self.run_for(script, args, stdin, off, owner, None)
    }

    fn run_for(&self, script: &str, args: &[&str], stdin: &[u8], off: bool, owner: Option<(u32, u32)>, most: Option<Duration>) -> Result<Output, String> {
        let mut out = Vec::new();
        let (ok, err) = self.pipe(script, args, (&mut &*stdin, Some(stdin.len())), &mut out, (off, owner), most)?;
        Ok(Output { ok, out, err })
    }

    /// The same for what is too large to be held in memory, with its length if that is known. Returns whether it went well, and what it said about it.
    pub fn pipe(&self, script: &str, args: &[&str], (stdin, length): (&mut (dyn Read + Send), Option<usize>), out: &mut dyn Write, (off, owner): (bool, Option<(u32, u32)>), most: Option<Duration>) -> Result<(bool, String), String> {
        // Docker can lose the end of the input when it comes before the command has started, and PHP would wait for it for ever. So the length is told,
        // or it goes in pieces with the length of each before it, and an empty one at the end.
        const COUNTED: &str = r#"n=$1 s=$2; shift 2; [ "$n" != 0 ] || exec sh -c "$s" byp "$@" </dev/null; head -c "$n" | sh -c "$s" byp "$@""#;
        const PIECES: &str = r#"p=$1 s=$2; shift 2; php -d display_errors=0 -r "$p" | sh -c "$s" byp "$@""#;
        const JOIN: &str = r#"$get = function ($n) { $all = ''; while (strlen($all) < $n) { $part = fread(STDIN, $n - strlen($all)); if ($part === false || $part === '') exit(1); $all .= $part; } return $all; };
while ($n = unpack('N', $get(4))[1]) { if (!fwrite(STDOUT, $get($n))) exit(1); }"#;
        let docker = matches!(self.place, Place::Docker(_));
        let count = length.map(|n| n.to_string());
        let mut command = match &count {
            _ if !docker => self.command(script, args, off, owner),
            Some(count) => self.command(COUNTED, &[&[count.as_str(), script], args].concat(), off, owner),
            None => self.command(PIECES, &[&[JOIN, script], args].concat(), off, owner),
        };
        let mut child = command.spawn().map_err(|e| format!("The panel cannot be reached: {e}."))?;
        let mut input = child.stdin.take().ok_or("no input")?;
        let mut output = child.stdout.take().ok_or("no output")?;
        let errors = child.stderr.take().ok_or("no errors")?;
        let (heard, late) = (still::from_now(), AtomicBool::new(false));
        let child = Mutex::new(child);
        std::thread::scope(|scope| {
            let heard = &heard;
            scope.spawn(move || {
                // The other side may stop reading early; its exit code tells.
                let mut stdin = Heard { from: stdin, at: heard };
                let _ = if docker && length.is_none() { in_pieces(&mut stdin, &mut input) } else { std::io::copy(&mut stdin, &mut input).map(|_| ()) };
            });
            let err = scope.spawn(move || {
                let mut text = Vec::new();
                let _ = Heard { from: errors, at: heard }.read_to_end(&mut text);
                String::from_utf8_lossy(&text).into_owned()
            });
            let (over, ended) = std::sync::mpsc::channel::<()>();
            if let Some(most) = most {
                let (child, late) = (&child, &late);
                scope.spawn(move || {
                    while ended.recv_timeout(Duration::from_millis(500).min(most)) == Err(RecvTimeoutError::Timeout) {
                        if still::silent(heard) > most {
                            late.store(true, Ordering::Relaxed);
                            self.end(child);
                            break;
                        }
                    }
                });
            }
            let copied = std::io::copy(&mut Heard { from: &mut output, at: heard }, out);
            // With this end closed, a command that is still writing stops too.
            drop(output);
            let status = loop {
                let status = child.lock().map_err(|e| e.to_string())?.try_wait().map_err(|e| e.to_string());
                match status {
                    Ok(None) => std::thread::sleep(Duration::from_millis(1)),
                    Ok(Some(status)) => break Ok(status),
                    Err(why) => break Err(why),
                }
            };
            drop(over);
            if late.load(Ordering::Relaxed) {
                return Err(format!("The panel gave no answer for {} minutes, so byp stopped waiting", most.unwrap_or_default().as_secs() / 60));
            }
            copied.map_err(|e| e.to_string())?;
            Ok((status?.success(), err.join().unwrap_or_default()))
        })
    }

    /// Ends a call, on the machine itself with everything it started.
    fn end(&self, child: &Mutex<Child>) {
        let Ok(mut child) = child.lock() else { return };
        if matches!(self.place, Place::Host(_)) && is_root() {
            let _ = Command::new("kill").args(["-KILL", &format!("-{}", child.id())]).status();
        }
        let _ = child.kill();
    }

    pub fn artisan(&self, args: &[&str], off: bool) -> Result<Output, String> {
        // PHP waits a whole day for a database that vanished without a word. Ten minutes are enough for any table.
        self.sh("exec php -d mysqlnd.net_read_timeout=600 artisan \"$@\" --no-ansi --no-interaction </dev/null", args, &[], off)
    }

    /// The version of PHP the panel's commands run with.
    pub fn php(&self) -> Result<String, String> {
        let said = self.sh("exec php -r 'echo PHP_VERSION;' </dev/null", &[], &[], true)?;
        if said.ok { Ok(said.text()) } else { Err(said.reason()) }
    }

    /// Runs a script of ours as a file, because it starts itself once more. Its last line is the answer.
    pub fn php_file(&self, script: &str, args: &[&str]) -> Result<String, String> {
        // Also for commands that only look and hold no lock, so it is not named like what a change hands over.
        let path = self.stage_as("/tmp/byteprint.", script.as_bytes(), false)?;
        let done = self.sh("f=$1; shift; exec php -d mysqlnd.net_read_timeout=60 \"$f\" \"$@\" </dev/null", &[&[path.as_str()], args].concat(), &[], true);
        self.unstage(&path);
        let done = done?;
        if done.ok { Ok(done.text()) } else { Err(done.reason()) }
    }

    /// Hands the notes to the section in the admin area. Switched off it has no such command, and asking for it would be an error in the log.
    /// The panel alone says whether it is there: byp forgets what it installed when that is undone.
    pub fn note(&self, notes: &[u8]) -> Result<Output, String> {
        const NOTE: &str = "$do = Illuminate\\Support\\Facades\\Artisan::class; exit(isset($do::all()['byteprint:note']) ? $do::call('byteprint:note') : 0);";
        self.sh("[ -f extensions/byteprint/extension.json ] || exit 0; exec php -d display_errors=stderr -r \"$1\"", &[&format!("{BOOT} {NOTE}")], notes, false)
    }

    /// extension.json as it lies in the panel. The caller has checked the name.
    pub fn about(&self, id: &str) -> Result<serde_json::Value, String> {
        let read = self.sh("exec cat \"extensions/$1/extension.json\"", &[id], &[], false)?;
        serde_json::from_slice(&read.out).map_err(|_| format!("extension.json of {id} cannot be read."))
    }

    pub fn log(&self, lines: &str) -> Result<String, String> {
        let read = self.sh("f=$(ls -t storage/logs/laravel*.log 2>/dev/null | head -n 1); [ -n \"$f\" ] || exit 0; exec tail -n \"$1\" \"$f\"", &[lines], &[], false)?;
        if read.ok { Ok(read.text()) } else { Err(format!("The log cannot be read: {}.", read.reason())) }
    }

    /// Whether something listens where the panel looks for its database. Without this every command of the panel waits for it on its own, and
    /// all together for minutes. Asked once; a socket, an address in one piece or anything else unusual is left to the panel.
    pub fn database_there(&self) -> Result<(), String> {
        const ASK: &str = r#"command -v timeout >/dev/null || exit 0
timeout 12 php -d display_errors=0 -r "$1" </dev/null; code=$?; case $code in 124|137|143) echo late;; esac; true"#;
        const LOOK: &str = r#"$c = is_file('bootstrap/cache/config.php') ? (include 'bootstrap/cache/config.php')['database'] ?? null : null;
if ($c) { $c = $c['connections'][$c['default']] ?? []; } else {
  $f = is_readable('.env') ? (string) file_get_contents('.env') : '';
  $e = function ($n) use ($f) { $v = getenv($n); if ($v !== false) { return $v; } return preg_match('/^\h*(?:export\h+)?'.$n.'\h*=\h*(["\']?)([^"\'\s#]*)\1/m', $f, $m) ? $m[2] : ''; };
  $c = ['driver' => $e('DB_CONNECTION') ?: 'mysql', 'url' => $e('DB_URL') ?: $e('DATABASE_URL'), 'unix_socket' => $e('DB_SOCKET'), 'host' => $e('DB_HOST') ?: '127.0.0.1', 'port' => $e('DB_PORT') ?: '3306'];
}
$h = $c['host'] ?? null; $p = (int) ($c['port'] ?? 0);
if (!in_array($c['driver'] ?? '', ['mysql', 'mariadb'], true) || !empty($c['url']) || !empty($c['unix_socket']) || !is_string($h) || $h === 'localhost' || !$p) { exit; }
echo "at $h:$p\n"; $t = microtime(true); do { if (@fsockopen($h, $p, $no, $why, 5)) { echo 'there'; exit; } usleep(500000); } while (microtime(true) - $t < 3); echo 'gone';"#;
        static ASKED: std::sync::Once = std::sync::Once::new();
        let mut answer = Ok(());
        ASKED.call_once(|| {
            let Ok(got) = self.sh(ASK, &[LOOK], &[], false) else { return };
            let text = got.text();
            if let Some(place) = text.lines().find_map(|l| l.strip_prefix("at ")) && text.lines().any(|l| l == "gone" || l == "late") {
                let start = if matches!(self.place, Place::Docker(_)) { "Is its container running? docker ps -a shows it" } else { "Is it running on that machine? For example: systemctl status mariadb" };
                answer = Err(format!("The panel's database does not answer at {}. No extension is why, and nothing was changed. {start}. Start it, then run the command again.", package::plain(place)));
            }
        });
        answer
    }

    pub fn state(&self) -> Result<State, String> {
        self.database_there()?;
        const READ: &str = r#"php -d mysqlnd.net_read_timeout=60 artisan p:extension:list --no-ansi --no-interaction </dev/null
printf '\n\036theme\n'; php -d mysqlnd.net_read_timeout=60 artisan p:theme:list --no-ansi --no-interaction </dev/null
[ ! -e storage/framework/down ] || printf '\n\036closed\n'
printf '\n\036version\n'; sed -n "s/^ *'version' => '\([^']*\)'.*/\1/p" config/app.php
for f in extensions/*/; do [ -d "$f" ] || continue; f=${f%/}
if [ -f "$f/extension.json" ]; then printf '\036%s\n' "$f/extension.json"; cat "$f/extension.json"; else printf '\036%s/none\n' "$f"; fi; done
printf '\n\036rows\n'; php -d display_errors=0 -d mysqlnd.net_read_timeout=60 -r "$1" </dev/null; true"#;
        // Without its database the panel shows every extension as "not registered" and the theme it came with, and no error.
        // Asked last, so it was there the whole time. A broken table is something else: that must not stop the way back.
        const ROWS: &str = r#"$db = Illuminate\Support\Facades\DB::connection(); try { $db->getPdo(); } catch (Throwable) { echo 'gone'; exit; }
try { echo json_encode($db->table('extensions')->pluck('identifier')); } catch (Throwable $e) { try { $db->select('select 1'); } catch (Throwable) { echo 'gone'; } }"#;
        let rows = format!("{BOOT} {ROWS}");
        let mut crashed = false;
        let mut read = self.read(READ, &[&rows], &[], false)?;
        let answered = |o: &Output| o.text().split('\u{1e}').next().is_some_and(|t| t.contains("| ID") || t.contains("No extensions installed"));
        if !answered(&read) {
            crashed = true;
            let first = read.reason();
            read = self.read(READ, &[&rows], &[], true)?;
            if !answered(&read) {
                return Err(self.unusable(&read, &first));
            }
        }
        let text = read.text();
        let mut parts = text.split('\u{1e}');
        let first = parts.next().unwrap_or_default();
        let table = parse_table(first);
        let mut state = State { crashed, ..State::default() };
        let mut abouts: BTreeMap<String, String> = BTreeMap::new();
        let mut known: Vec<String> = Vec::new();
        let mut understood = first.contains("No extensions installed") || !table.is_empty();
        for part in parts {
            let (head, body) = part.split_once('\n').unwrap_or((part, ""));
            if head == "version" {
                state.version = body.trim().to_string();
                continue;
            }
            if head == "rows" {
                if body.contains("gone") {
                    return Err(NO_DATABASE.into());
                }
                known = serde_json::from_str(body.trim()).unwrap_or_default();
                continue;
            }
            if head == "closed" {
                state.closed = true;
                continue;
            }
            if head == "theme" {
                // Without an answer it is taken for the panel's own look: a broken table must not stop the way back.
                understood &= !body.contains("+--") || (body.contains("| ID") && body.contains("active"));
                (state.theme, state.theme_problem) = active_theme(body);
                continue;
            }
            let folder = head.split('/').nth(1).unwrap_or_default();
            // The panel looks only at folders with an extension.json, so it does not list this one at all.
            if head.ends_with("/none") {
                state.invalid.insert(package::plain(folder), "extension.json is missing".into());
            } else {
                abouts.insert(folder.to_string(), body.to_string());
            }
        }
        // The panel's list decides what is there, not what byp can read of it.
        for (id, row) in table {
            if row.state == "error" {
                state.invalid.insert(id, row.error);
                continue;
            }
            // It came back only now.
            if row.state == "not registered" && known.contains(&id) {
                return Err(NO_DATABASE.into());
            }
            let (manifest, read) = package::installed_manifest(&id, abouts.get(&id).map_or(b"", |b| b.as_bytes()), &row.version);
            state.extensions.insert(id, Installed { manifest, enabled: row.state == "enabled", error: row.error, unread: !read });
        }
        if !understood {
            return Err(strange(&state.version));
        }
        Ok(state)
    }

    /// Why the panel's own commands gave no answer byp can use, in words that name the next step.
    fn unusable(&self, read: &Output, first: &str) -> String {
        let said = format!("{}\n{}", read.text(), read.err);
        if said.contains("php: not found") || said.contains("php: command not found") {
            return "PHP was not found on this machine. byp needs the same php command the panel uses; is it in the PATH of root?".into();
        }
        // A table came, but not the one byp knows.
        let other = read.text().split('\u{1e}').next().is_some_and(|t| t.contains("+--"));
        if other || ["p:extension", "p:theme"].iter().any(|n| said.contains(&format!("no commands defined in the \"{n}\" namespace")) || said.contains(&format!("Command \"{n}:list\" is not defined"))) {
            return strange(&self.version().unwrap_or_default());
        }
        format!("The panel does not answer, even with every extension off: {first}")
    }

    /// The name of the web server, when it sends the panel's own files uncompressed. Nothing when it compresses or cannot be asked.
    /// First by the address people use, for a proxy in front can compress too.
    pub fn uncompressed(&self) -> Option<String> {
        const ASK: &str = r#"$files = array_filter(glob('public/assets/*.js') ?: [], fn ($f) => filesize($f) > 4096); usort($files, fn ($a, $b) => filesize($a) <=> filesize($b));
if (!$files) exit; preg_match('/^APP_URL=[\"\']?([^\"\'\s]+)/m', (string) @file_get_contents('.env'), $m);
foreach (array_unique(array_filter([$argv[1], getenv('APP_URL') ?: ($m[1] ?? ''), 'http://127.0.0.1'])) as $u) {
  $c = stream_context_create(['http' => ['ignore_errors' => true, 'timeout' => 5, 'protocol_version' => 1.1, 'header' => "Accept-Encoding: gzip, br\r\nConnection: close"], 'ssl' => ['verify_peer' => false, 'verify_peer_name' => false]]);
  $b = @file_get_contents(rtrim($u, '/').'/assets/'.basename($files[0]), false, $c); $said = strtolower(implode("\n", $http_response_header ?? [])); $http_response_header = [];
  if (!preg_match('~^http/\S+ 200~', $said) || !preg_match('~\ncontent-type: *(text|application)/(x-)?javascript~', $said)) continue;
  if (!str_contains($said, "\ncontent-encoding:")) { preg_match('~\nserver: *([a-z]+)~', $said, $s); echo 'plain ', $s[1] ?? ''; }
  exit;
}"#;
        if self.falls().is_some() {
            return None;
        }
        let got = self.sh("exec php -d display_errors=0 -r \"$1\" -- \"$2\"", &[ASK, self.url.as_deref().unwrap_or("")], &[], true).ok()?;
        got.text().trim_end_matches('\n').strip_prefix("plain ").map(str::to_string)
    }

    /// The name of its container when that one ends by itself and byp works in one beside it.
    pub fn falls(&self) -> Option<&str> {
        let Place::Docker(name) = &self.place else { return None };
        (crate::standin::name(name) != *name).then_some(name)
    }

    /// Whether people can open the panel. A crash can still answer 200 with an empty page.
    pub fn web(&self) -> Web {
        const ASK: &str = r#"$u = $argv[1]; if ($u === '') { $u = 'http://127.0.0.1/'; if ($argv[2] === 'host') { preg_match('/^APP_URL=[\"\']?([^\"\'\s]+)/m', (string) @file_get_contents('.env'), $m); if (!$m) { echo '0 0'; exit; } $u = $m[1]; } }
$c = stream_context_create(['http' => ['ignore_errors' => true, 'timeout' => 20], 'ssl' => ['verify_peer' => false, 'verify_peer_name' => false]]);
$b = @file_get_contents($u, false, $c); $s = 0; foreach ($http_response_header ?? [] as $h) { if (preg_match('~^HTTP/\S+ (\d+)~', $h, $m)) { $s = $m[1]; } } echo $s, ' ', strlen(trim((string) $b));"#;
        if self.falls().is_some() {
            // Whether an extension is why, PHP itself says: State.crashed.
            return Web::Unknown("its container stops as soon as it starts".into());
        }
        let kind = if matches!(self.place, Place::Host(_)) { "host" } else { "docker" };
        let Ok(got) = self.sh("exec php -d display_errors=0 -r \"$1\" -- \"$2\" \"$3\"", &[ASK, self.url.as_deref().unwrap_or(""), kind], &[], true) else {
            return Web::Unknown("no answer".into());
        };
        let text = got.text();
        let mut numbers = text.split_whitespace().filter_map(|n| n.parse::<u64>().ok());
        match (numbers.next(), numbers.next()) {
            (Some(200..=499), Some(1..)) => Web::Fine,
            (Some(200..=399), Some(0)) => Web::Broken("the page is empty".into()),
            (Some(code @ 500..), _) => Web::Broken(format!("the page answers with error {code}")),
            _ => Web::Unknown("the page could not be opened from here".into()),
        }
    }

    /// How everything begins that a change hands over. Named after the panel, for several on one machine share /tmp.
    fn handed(&self) -> String {
        format!("/tmp/byteprint.{}.", &package::hex(&sha2::Sha256::digest(self.key().as_bytes()))[..10])
    }

    /// Hands bytes to the panel's user as a temporary file or unpacked folder, and returns its path.
    fn stage(&self, bytes: &[u8], unpack: bool) -> Result<String, String> {
        self.stage_as(&self.handed(), bytes, unpack)
    }

    fn stage_as(&self, begins: &str, bytes: &[u8], unpack: bool) -> Result<String, String> {
        let script = if unpack {
            "umask 077; d=$(mktemp -d \"$1XXXXXX\") && tar -xpzf - -C \"$d\" && echo \"$d\""
        } else {
            "umask 077; f=$(mktemp \"$1XXXXXX\") && cat > \"$f\" && echo \"$f\""
        };
        let staged = self.sh(script, &[begins], bytes, true)?;
        let path = staged.text().trim().to_string();
        if staged.ok && path.starts_with("/tmp/byteprint.") { Ok(path) } else { Err(format!("The package could not be handed to the panel: {}", staged.reason())) }
    }

    /// Several packages into one folder of the panel's machine, each under its name.
    pub fn stage_all(&self, packages: &[(&str, &[u8])]) -> Result<String, String> {
        let broken = |e: std::io::Error| format!("The packages could not be handed over: {e}.");
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (id, bytes) in packages {
            let mut header = tar::Header::new_gnu();
            header.set_size(bytes.len() as u64);
            header.set_mode(0o600);
            tar.append_data(&mut header, format!("{id}.byp"), *bytes).map_err(broken)?;
        }
        let all = tar.into_inner().and_then(flate2::write::GzEncoder::finish).map_err(broken)?;
        self.stage(&all, true)
    }

    /// The panel goes on with what it was told when the byp that said it is gone. Whoever holds the lock waits for that, or both change the panel at once.
    /// Whatever works with something handed over has the path in its command line until it ends. What gets all of it through its input says `byteprint-load`.
    pub fn let_finish(&self) -> Result<(), String> {
        const AT_WORK: &str = r#"for p in /proc/[0-9]*/cmdline; do tr '\0' ' ' <"$p" 2>/dev/null | grep -qE '[b]yteprint-(many|load)|artisan ([p]:extension:(install|remove|enable|disable)|[m]igrate)|'"$1"'[A-Za-z0-9]' && { echo yes; exit 0; }; done; echo no"#;
        for _ in 0..300 {
            if self.sh(AT_WORK, &[&self.handed()], &[], true).map_or(true, |o| o.text().trim() != "yes") {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
        Err("The panel is still busy with the last change after five minutes, so nothing was changed. Try again when that is done. If it never ends, restart the panel first.".into())
    }

    /// Several of the panel's own commands, one after the other in one start of PHP: starting it is most of the time each of them takes.
    /// One that ends the process is told, and the next ones get a new start.
    pub fn many(&self, commands: &[Vec<String>]) -> Vec<Result<(), String>> {
        const RUN: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $kernel = $app->make(Illuminate\Contracts\Console\Kernel::class);
foreach (json_decode(stream_get_contents(STDIN), true) as $n => $words) {
    $out = new Symfony\Component\Console\Output\BufferedOutput();
    try { $code = $kernel->handle(new Symfony\Component\Console\Input\ArgvInput(['artisan', ...$words, '--no-ansi', '--no-interaction']), $out); } catch (Throwable $e) { $code = 1; $out->write($e->getMessage()); }
    fwrite(STDOUT, "\nbyp ".json_encode([$n, $code, substr($out->fetch(), 0, 4000)], JSON_INVALID_UTF8_SUBSTITUTE)."\n");
}"#;
        let mut answers: Vec<Result<(), String>> = Vec::new();
        while answers.len() < commands.len() {
            let rest = &commands[answers.len()..];
            let input = serde_json::to_vec(rest).unwrap_or_default();
            let done = self.sh("exec php -d mysqlnd.net_read_timeout=600 -r \"$1\" byteprint-many", &[RUN], &input, false);
            let text = done.as_ref().map(Output::text).unwrap_or_default();
            let before = answers.len();
            for line in text.lines().filter_map(|l| l.strip_prefix("byp ")) {
                let Ok((n, code, said)) = serde_json::from_str::<(usize, i64, String)>(line) else { continue };
                if before + n != answers.len() || answers.len() == commands.len() {
                    break;
                }
                let words = Output { ok: code == 0, out: said.into_bytes(), err: String::new() };
                answers.push(if code == 0 && !words.text().trim().is_empty() { Ok(()) } else { Err(words.reason()) });
            }
            if answers.len() < commands.len() {
                answers.push(Err(match &done {
                    Ok(o) if !o.err.trim().is_empty() => Output { ok: false, out: Vec::new(), err: o.err.clone() }.reason(),
                    Ok(_) => "it ended the panel's command line".into(),
                    Err(why) => why.clone(),
                }));
            }
        }
        answers
    }

    /// Those of these names under which something lies in the panel: a folder, settings or a note of the panel.
    pub fn lying(&self, ids: &[&str]) -> Result<Vec<String>, String> {
        const LOOK: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap(); try {
$db = $app->make('db'); foreach (array_slice($argv, 1) as $id) { if (file_exists("extensions/$id") || $db->table('extensions')->where('identifier', $id)->exists() || $db->table('extension_settings')->where('extension', $id)->exists()) echo "lies $id\n"; } echo "all\n"; } catch (Throwable $e) { echo 'why ', strtok($e->getMessage(), "\n"), "\n"; }"#;
        let mut args = vec![LOOK];
        args.extend(ids);
        let got = self.sh("c=$1; shift; exec php -r \"$c\" -- \"$@\"", &args, &[], true)?;
        let text = got.text();
        if !text.lines().any(|l| l == "all") {
            return Err(text.lines().find_map(|l| l.strip_prefix("why ")).map_or_else(|| got.reason(), |why| format!("The panel cannot look into its own tables: {}. byp doctor says more.", package::plain(why))));
        }
        Ok(text.lines().filter_map(|l| l.strip_prefix("lies ")).map(String::from).collect())
    }

    /// What is free where the extensions lie, and the memory the panel may still take, in MB. Nothing when it cannot be told.
    pub fn room(&self) -> Room {
        const LOOK: &str = r#"d=extensions; [ -d "$d" ] || d=.
echo "disk $(df -Pk "$d" 2>/dev/null | awk 'NR == 2 { print int($4 / 1024) }')"
free=$(awk '/^MemAvailable/ { print int($2 / 1024) }' /proc/meminfo 2>/dev/null)
most=$(cat /sys/fs/cgroup/memory.max 2>/dev/null)
case $most in ''|max|*[!0-9]*) ;; *)
    used=$(cat /sys/fs/cgroup/memory.current); cache=$(awk '$1 == "inactive_file" { print $2 }' /sys/fs/cgroup/memory.stat)
    own=$(( (most - used + ${cache:-0}) / 1048576 )); [ "$own" -lt "${free:-999999}" ] && free=$own;;
esac
echo "memory $free""#;
        let text = self.sh(LOOK, &[], &[], true).map(|o| o.text()).unwrap_or_default();
        let find = |what: &str| text.lines().find_map(|l| l.strip_prefix(what)?.trim().parse().ok());
        Room { disk: find("disk "), memory: find("memory ") }
    }

    pub fn unstage(&self, path: &str) {
        if path.starts_with("/tmp/byteprint.") {
            let _ = self.sh("rm -rf -- \"$1\"", &[path], &[], true);
        }
    }

    /// Clears what a byp that was killed had handed over. Only for whoever holds the lock. What a command in the panel still works with stays.
    pub fn sweep(&self) {
        const SWEEP: &str = r#"busy=$(cat /proc/[0-9]*/cmdline 2>/dev/null | tr '\0' ' ')
for p in "$1"*; do [ -e "$p" ] || continue; case "$busy" in *"$p"*) ;; *) rm -rf -- "$p";; esac; done"#;
        let _ = self.sh(SWEEP, &[&self.handed()], &[], true);
    }

    pub fn install(&self, archive: &[u8], enable: bool, off: bool) -> Result<(), String> {
        let path = self.stage(archive, false)?;
        let done = self.install_path(&path, enable, off);
        self.unstage(&path);
        done
    }

    /// Puts back a folder saved with [`Panel::save`].
    pub fn reinstall(&self, id: &str, saved: &[u8], enable: bool, off: bool) -> Result<(), String> {
        let path = self.stage(saved, true)?;
        let done = self.install_path(&format!("{path}/{id}"), enable, off);
        self.unstage(&path);
        done
    }

    fn install_path(&self, path: &str, enable: bool, off: bool) -> Result<(), String> {
        let mut args = vec!["p:extension:install", path, "--replace"];
        if enable {
            args.push("--enable");
        }
        self.expect(&args, off)
    }

    pub fn expect(&self, args: &[&str], off: bool) -> Result<(), String> {
        let done = self.artisan(args, off)?;
        // An extension that ends the process early leaves exit code 0 and no words.
        if done.ok && !done.text().trim().is_empty() {
            return Ok(());
        }
        let why = done.reason();
        if why.contains("Permission denied") || why.contains("cannot write to") {
            return Err("the panel may not write its own files. The fix: byp doctor --fix".into());
        }
        Err(why)
    }

    /// Changes the look for everybody. "classic" is always there.
    pub fn wear(&self, theme: &str, off: bool) -> Result<(), String> {
        if theme == "classic" { self.expect(&["p:theme:reset"], true) } else { self.expect(&["p:theme:activate", theme], off) }
    }

    /// The panel's worker sends mail and does everything that waits in the queue. When the panel is down for a moment
    /// its keeper (supervisor in Docker, systemd elsewhere) tries a few times and then gives up for good.
    fn worker(&self, then: &str) -> Option<Output> {
        // From /, because supervisorctl also reads settings from the folder it is started in.
        let look = match self.place {
            Place::Docker(_) => r#"cd /; KEEPER=supervisorctl; NAME=queue-worker
case "$(supervisorctl status queue-worker 2>/dev/null)" in *FATAL*|*BACKOFF*) ;; *) exit 0;; esac
"#,
            Place::Host(_) => r#"cd /; KEEPER=systemctl; NAME=pteroq
[ "$(systemctl is-failed pteroq 2>/dev/null)" = failed ] || exit 0
"#,
        };
        self.run(&format!("{look}{then}"), &[], &[], false, None).ok()
    }

    pub fn worker_gave_up(&self) -> bool {
        self.worker("echo stopped").is_some_and(|o| o.text().contains("stopped"))
    }

    /// Starts the worker again if it gave up. One that somebody stopped stays stopped.
    pub fn wake_worker(&self) -> bool {
        self.worker("[ $KEEPER = systemctl ] && systemctl reset-failed $NAME 2>/dev/null; $KEEPER restart $NAME >/dev/null 2>&1 && echo started").is_some_and(|o| o.text().contains("started"))
    }

    /// Gives the published files of the extensions an old date, as admin/src/Dates.php explains. Without it nothing is wrong, only slower.
    pub fn settle_dates(&self) {
        let _ = self.run(DATES, &[], &[], false, self.owner);
    }

    /// How many files the panel needs to write belong to somebody else.
    pub fn foreign_files(&self) -> usize {
        let Some((uid, _)) = self.owner else { return 0 };
        let found = self.run(&format!("find {WRITABLE} ! -user \"$1\" 2>/dev/null | wc -l"), &[&uid.to_string()], &[], true, None);
        found.ok().and_then(|o| o.text().trim().parse().ok()).unwrap_or(0)
    }

    /// Folders the panel's installer moved aside or was still filling, and could not delete. With `delete` they go, unless one
    /// may be the only copy of an extension. Holds the panel's own lock, so it never meets an installation that is running.
    pub fn leftovers(&self, delete: bool) -> Result<Vec<Leftover>, String> {
        const LOOK: &str = r#"$l = @fopen('extensions/.locks/packages', 'c'); if ($l ? !flock($l, LOCK_EX | LOCK_NB) : $argv[1] === 'delete') { echo "busy\n"; exit; }
function gone($p) { foreach (array_diff(@scandir($p) ?: [], ['.', '..']) as $n) { is_dir("$p/$n") && !is_link("$p/$n") ? gone("$p/$n") : @unlink("$p/$n"); } return @rmdir($p); }
foreach (array_merge(glob('extensions/.previous-*') ?: [], glob('extensions/.staging-*') ?: [], glob('public/assets/extensions/.previous-*') ?: [], glob('public/assets/extensions/*/.staging-*') ?: [], glob('storage/app/private/extension-files/.previous-*') ?: []) as $p) {
if (is_link($p) || !is_dir($p) || !preg_match('~/\.(previous|staging)-[A-Za-z0-9]{12}$~D', $p, $m)) { continue; }
$f = "$p/extension.json"; $id = is_file($f) ? (json_decode((string) @file_get_contents($f), true)['id'] ?? '') : '';
$id = is_string($id) && preg_match('/^[a-z][a-z0-9-]*$/D', $id) ? $id : '';
$only = $m[1] === 'previous' && is_file($f) && ($id === '' || !is_file("extensions/$id/extension.json"));
if ($only) { echo "only\t$p\t$id\n"; } elseif ($argv[1] === 'delete' && gone($p)) { echo "gone\t$p\t$id\n"; } else { echo "old\t$p\t$id\n"; } }"#;
        let seen = self.sh("exec php -d display_errors=0 -r \"$1\" -- \"$2\"", &[LOOK, if delete { "delete" } else { "look" }], &[], true)?;
        let text = seen.text();
        if text.starts_with("busy") {
            return Err("The panel is installing something right now. Try again when it is done.".into());
        }
        Ok(parse_leftovers(&text))
    }

    /// Gives the files of one extension back to the panel before it replaces or deletes them. It moves the old folder aside
    /// and could not delete what belongs to somebody else. Returns how many there were.
    pub fn own(&self, id: &str) -> usize {
        const GIVE: &str = r#"top=$(pwd -P); for d in "extensions/$2" "public/assets/extensions/$2"; do
[ -d "$d" ] && [ ! -L "$d" ] && (cd -P "$d" && [ "$(pwd -P)" = "$top/$d" ] && list=$(find . ! -user "$1") && [ -n "$list" ] && chown -Rh "$1:$3" . >/dev/null 2>&1 && echo "$list"); done | wc -l"#;
        let Some((uid, gid)) = self.owner else { return 0 };
        let root = if matches!(self.place, Place::Docker(_)) { Some((0, 0)) } else { None };
        let given = self.run(GIVE, &[&uid.to_string(), id, &gid.to_string()], &[], true, root);
        given.ok().and_then(|o| o.text().trim().parse().ok()).unwrap_or(0)
    }

    pub fn fix_files(&self) -> Result<(), String> {
        let (uid, gid) = self.owner.ok_or("The owner of the panel is not known.")?;
        let root = if matches!(self.place, Place::Docker(_)) { Some((0, 0)) } else { None };
        // Steps into each folder first and looks where it really is, so a link cannot lead root somewhere else.
        let done = self.run(&format!("top=$(pwd -P); for d in {WRITABLE}; do [ ! -e \"$d\" ] || (cd -P \"$d\" && [ \"$(pwd -P)\" = \"$top/$d\" ] && chown -Rh \"$1\" .) || exit 1; done"), &[&format!("{uid}:{gid}")], &[], true, root)?;
        if done.ok { Ok(()) } else { Err("The files could not be changed. Run byp with sudo.".into()) }
    }

    /// Asks the panel's own version rules. Returns whether `version` fits each rule.
    pub fn fits(&self, version: &str, rules: &[String]) -> Result<Vec<bool>, String> {
        const ASK: &str = "require 'vendor/autoload.php'; $v = $argv[1]; (new Composer\\Semver\\VersionParser)->normalize($v); foreach (array_slice($argv, 2) as $r) { try { echo Composer\\Semver\\Semver::satisfies($v, $r) ? '1' : '0'; } catch (Throwable) { echo '0'; } }";
        let mut args = vec![ASK, version];
        args.extend(rules.iter().map(String::as_str));
        let got = self.sh("c=$1; shift; exec php -d display_errors=stderr -r \"$c\" -- \"$@\"", &args, &[], true)?;
        let answers: Vec<bool> = got.text().chars().filter(|c| "01".contains(*c)).map(|c| c == '1').collect();
        if got.ok && answers.len() == rules.len() { Ok(answers) } else { Err(format!("{} is not a panel version.", package::plain(version))) }
    }

    pub fn save(&self, id: &str) -> Result<Vec<u8>, String> {
        let saved = self.sh("tar -czf - -C extensions -- \"$1\"", &[id], &[], true)?;
        if saved.ok { Ok(saved.out) } else { Err(format!("{id} could not be copied: {}", saved.reason())) }
    }

    /// Everything that lies in the panel under one name, readable or not: its folder, its page files and its uploads. Empty when there is nothing.
    pub fn save_all(&self, id: &str) -> Result<Vec<u8>, String> {
        let script = r#"id=$1; set --; for d in "extensions/$id" "public/assets/extensions/$id" "storage/app/private/extension-files/$id"; do
if [ -e "$d" ] || [ -L "$d" ]; then set -- "$@" "$d"; fi; done; [ $# = 0 ] || exec tar -czf - -- "$@""#;
        let saved = self.sh(script, &[id], &[], true)?;
        if saved.ok { Ok(saved.out) } else { Err(format!("What lies in the folder of {id} could not be copied: {}. If it says permission denied: byp doctor --fix", saved.reason())) }
    }

    /// What the database holds about one extension: its row and its settings, as JSON.
    pub fn rows(&self, id: &str) -> Result<Vec<u8>, String> {
        let code = format!("{BOOT} $db = Illuminate\\Support\\Facades\\DB::connection(); echo json_encode(['extension' => $db->table('extensions')->where('identifier', $argv[1])->first(), 'settings' => $db->table('extension_settings')->where('extension', $argv[1])->get()], JSON_THROW_ON_ERROR);");
        let got = self.sh("exec php -d display_errors=stderr -r \"$1\" -- \"$2\"", &[&code, id], &[], true)?;
        if got.ok && serde_json::from_slice::<Rows>(&got.out).is_ok() { Ok(got.out) } else { Err(format!("The settings of {id} could not be copied: {}.", package::plain(got.err.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no reason given").rsplit("SQLSTATE").next().unwrap_or_default()))) }
    }

    /// How many files people uploaded in the settings of an extension.
    pub fn uploads(&self, id: &str) -> usize {
        let found = self.sh("find \"storage/app/private/extension-files/$1\" -type f 2>/dev/null | wc -l", &[id], &[], true);
        found.ok().and_then(|o| o.text().trim().parse().ok()).unwrap_or(0)
    }

    /// Puts back what [`Panel::save_all`] and [`Panel::rows`] saved, and nothing else stays under that name. With nothing saved it is
    /// taken out: the panel's own command refuses what it cannot read. Both halves happen or none, under the panel's own lock.
    pub fn put_all(&self, id: &str, saved: &[u8], rows: &[u8]) -> Result<(), String> {
        const PUT: &str = r#"$id = $argv[1]; $from = $argv[2]; $rows = json_decode((string) stream_get_contents(STDIN), true) ?: [];
if (!preg_match('/^[a-z][a-z0-9-]{0,47}$/D', $id)) exit(1);
$db = Illuminate\Support\Facades\DB::connection();
@mkdir('extensions/.locks'); $l = fopen('extensions/.locks/packages', 'c');
for ($n = 0; !$l || !flock($l, LOCK_EX | LOCK_NB); $n++) { if (!$l || $n > 300) { fwrite(STDERR, 'the panel is installing something else'); exit(6); } usleep(100000); }
function gone($p) { if (is_link($p) || !is_dir($p)) { @unlink($p); return; } foreach (array_diff(scandir($p) ?: [], ['.', '..']) as $n) gone("$p/$n"); @rmdir($p); }
$there = fn ($p) => is_link($p) || file_exists($p);
$done = [];
$back = function () use (&$done, $there) { foreach (array_reverse($done) as [$p, $old]) { if ($there($p)) gone($p); if ($old !== null) rename($old, $p); } };
$db->beginTransaction();
try {
  $db->table('extension_settings')->where('extension', $id)->delete();
  $db->table('extensions')->where('identifier', $id)->delete();
  if (isset($rows['extension'])) $db->table('extensions')->insert($rows['extension']);
  foreach ($rows['settings'] ?? [] as $row) $db->table('extension_settings')->insertOrIgnore($row);
  foreach (["extensions/$id", "public/assets/extensions/$id", "storage/app/private/extension-files/$id"] as $p) {
    $old = null;
    if ($there($p)) { $old = dirname($p).'/.previous-'.bin2hex(random_bytes(6)); if (!rename($p, $old)) throw new RuntimeException("$p could not be moved"); }
    $done[] = [$p, $old];
    if ($from === '' || !$there("$from/$p")) continue;
    if (!is_dir(dirname($p))) mkdir(dirname($p), 0755, true);
    exec('cp -a -- '.escapeshellarg("$from/$p").' '.escapeshellarg($p).' 2>&1', $said, $code);
    if ($code !== 0) throw new RuntimeException("$p could not be written: ".implode(' ', $said));
  }
  $db->commit();
} catch (Throwable $e) { if ($db->transactionLevel()) $db->rollBack(); $back(); fwrite(STDERR, $e->getMessage()); exit(1); }
foreach ($done as [$p, $old]) if ($old !== null) gone($old);
if ($from === '' && $rows === []) {
  $start = "ext.$id.";
  foreach (Pterodactyl\Models\Subuser::query()->where('permissions', 'like', '%"'.$start.'%')->get() as $user) {
    $user->update(['permissions' => array_values(array_filter($user->permissions, fn ($p) => !str_starts_with($p, $start)))]);
  }
}
Illuminate\Support\Facades\Artisan::call('route:clear'); Illuminate\Support\Facades\Artisan::call('queue:restart');"#;
        let path = if saved.is_empty() { String::new() } else { self.stage(saved, true)? };
        let done = self.sh("exec php -d display_errors=stderr -r \"$1\" -- \"$2\" \"$3\"", &[&format!("{BOOT} {PUT}"), id, &path], rows, true);
        self.unstage(&path);
        let done = done?;
        if done.ok { Ok(()) } else { Err(format!("What lay in the panel as {id} could not be put back: {}", package::plain(done.err.trim().lines().next().unwrap_or("no reason given")))) }
    }

    /// Files uploaded in the settings of an extension. The panel deletes them when it is removed.
    pub fn save_uploads(&self, id: &str) -> Result<Option<Vec<u8>>, String> {
        let saved = self.sh("cd storage/app/private/extension-files 2>/dev/null && [ -d \"$1\" ] || exit 0; tar -czf - -- \"$1\"", &[id], &[], true)?;
        if !saved.ok {
            return Err(format!("The uploaded files of {id} could not be copied: {}", saved.reason()));
        }
        Ok(Some(saved.out).filter(|bytes| !bytes.is_empty()))
    }

    /// Adds saved uploads again. Newer ones stay.
    pub fn put_uploads(&self, saved: &[u8]) -> Result<(), String> {
        let done = self.sh(": byteprint-load; d=storage/app/private/extension-files; mkdir -p \"$d\" && tar -xzf - -C \"$d\"", &[], saved, true)?;
        if done.ok { Ok(()) } else { Err(format!("The uploaded files could not be put back: {}", done.reason())) }
    }

    /// The version written in the panel's own files; works when the panel itself does not.
    pub fn version(&self) -> Result<String, String> {
        let read = self.sh("sed -n \"s/^ *'version' => '\\([^']*\\)'.*/\\1/p\" config/app.php | head -n 1", &[], &[], true)?;
        let version = package::plain(read.text().trim());
        if version.is_empty() { Err("The panel's version cannot be read.".into()) } else { Ok(version) }
    }

    /// The keys the panel uses and where they come from.
    pub fn secrets(&self) -> Result<Secrets, String> {
        const ASK: &str = "$names = ['APP_KEY', 'HASHIDS_SALT']; $fixed = array_values(array_filter($names, fn ($n) => getenv($n) !== false));
require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $app->make(Illuminate\\Contracts\\Console\\Kernel::class)->bootstrap();
echo json_encode(['keys' => ['APP_KEY' => (string) config('app.key'), 'HASHIDS_SALT' => (string) config('hashids.salt')], 'fixed' => $fixed,
'environment_only' => (bool) config('pterodactyl.load_environment_only'), 'uploads' => (string) config('extensions.files_disk'), 'env' => (string) @file_get_contents('.env')]);";
        let got = self.sh("exec php -d display_errors=stderr -r \"$1\"", &[ASK], &[], true)?;
        // The answer holds secrets, so nothing of it goes into the message.
        serde_json::from_slice(&got.out).ok().filter(|s: &Secrets| got.ok && !s.keys.app_key.is_empty()).ok_or_else(|| "The panel's keys could not be read. Is there an APP_KEY in its .env?".into())
    }

    /// Writes the two keys into .env and leaves every other line alone.
    pub fn put_secrets(&self, keys: &Keys) -> Result<(), String> {
        const WRITE: &str = r#"$keys = json_decode(stream_get_contents(STDIN), true); $file = realpath('.env'); $text = $file ? file_get_contents($file) : false;
if ($text === false || !is_array($keys)) exit(1);
foreach ($keys as $name => $value) {
  $line = $name.'="'.addcslashes($value, "\\\"\$\r\n").'"';
  $text = preg_replace_callback('/^\h*(?:export\h+)?'.$name.'\h*=.*$/m', fn () => $line, $text, -1, $found);
  if (!$found) $text = rtrim($text, "\n")."\n".$line."\n";
}
if (file_put_contents($file, $text, LOCK_EX) !== strlen($text)) exit(1);
if (is_file('bootstrap/cache/config.php')) { passthru('php artisan config:cache --no-interaction >/dev/null 2>&1', $code); exit($code); }"#;
        let keys = serde_json::to_vec(keys).map_err(|e| e.to_string())?;
        let done = self.sh("exec php -d display_errors=0 -r \"$1\"", &[WRITE], &keys, true)?;
        if done.ok { Ok(()) } else { Err("The keys could not be written to the panel's .env.".into()) }
    }

    /// The extension folders, their published files and what people uploaded, as one tar.
    pub fn folders(&self) -> Result<Vec<u8>, String> {
        // GNU tar ends with 1 when a file changed while it was read. That is normal on a panel in use.
        let script = r#"set --; for d in extensions public/assets/extensions storage/app; do [ -d "$d" ] && set -- "$@" "$d/."; done
tar -cf - "$@"; code=$?; [ $code = 0 ] || { [ $code = 1 ] && tar --version 2>/dev/null | grep -q GNU; }"#;
        let got = self.sh(script, &[], &[], true)?;
        if got.ok { Ok(got.out) } else { Err(format!("The panel's files could not be copied: {}. If it says permission denied: byp doctor --fix", got.err.trim().lines().next().unwrap_or("no reason given"))) }
    }

    /// Replaces what is in the three folders. The folders themselves stay, they can be mounts.
    pub fn put_folders(&self, tar: &[u8]) -> Result<(), String> {
        let path = self.stage(tar, true)?;
        let script = r#"for d in extensions public/assets/extensions storage/app; do
  mkdir -p "$d" && find "$d/." ! -type d -delete || exit 1
  find "$d/." -mindepth 1 -depth -type d -exec rmdir {} \; 2>/dev/null
  [ ! -d "$1/$d" ] || find "$1/$d" -mindepth 1 -maxdepth 1 -exec cp -a {} "$d/" \; || exit 1
  [ "$( (cd "$d" && find . -type f) | wc -l)" = "$( (cd "$1/$d" && find . -type f) 2>/dev/null | wc -l)" ] || { echo "$d is not complete, is the disk full?" >&2; exit 1; }
done"#;
        let done = self.sh(script, &[&path], &[], true);
        self.unstage(&path);
        let done = done?;
        if done.ok { Ok(()) } else { Err(format!("The panel's files could not be written: {}", done.reason())) }
    }

    /// Enabled extensions whose built files are not where the browser asks for them.
    pub fn unpublished(&self, ids: &[&str]) -> Result<Vec<String>, String> {
        let script = r#"for id; do
  a="public/assets/extensions/$id"; v=$(head -c 64 "$a/_current" 2>/dev/null | tr -cd 'a-f0-9')
  if [ -z "$v" ] || [ ! -d "$a/$v" ] || ! (cd "extensions/$id/dist" && find . -type f) 2>/dev/null | while IFS= read -r f; do [ -f "$a/$v/$f" ] || exit 1; done; then echo "$id"; fi
done"#;
        let got = self.sh(script, ids, &[], true)?;
        if got.ok { Ok(got.text().lines().map(str::to_string).collect()) } else { Err(format!("The page files could not be checked: {}", got.reason())) }
    }

    /// Publishes them again. The panel copies nothing into a build folder that is already there, so a broken one goes first.
    pub fn publish(&self, id: &str, off: bool) -> Result<(), String> {
        let script = r#"a="public/assets/extensions/$1"; v=$(head -c 64 "$a/_current" 2>/dev/null | tr -cd 'a-f0-9'); [ ${#v} != 64 ] || rm -rf -- "${a:?}/${v:?}""#;
        let cleared = self.sh(script, &[id], &[], true)?;
        if !cleared.ok {
            return Err(cleared.reason());
        }
        self.expect(&["p:extension:enable", id], off)
    }

    /// The container's mounts and the name of its compose service. Nothing for a panel without Docker.
    pub fn mounts(&self) -> Option<(Vec<Mount>, Option<String>)> {
        let Place::Docker(name) = &self.place else { return None };
        let ask = r#"{"mounts": {{json .Mounts}}, "labels": {{json .Config.Labels}}}"#;
        let got = docker().args(["inspect", "--type", "container", "--format", ask, name]).output().ok()?;
        let all: serde_json::Value = serde_json::from_slice(&got.stdout).ok()?;
        let service = all["labels"]["com.docker.compose.service"].as_str().map(package::plain);
        Some((serde_json::from_value(all["mounts"].clone()).ok()?, service))
    }

    pub fn dump(&self) -> Result<Vec<u8>, String> {
        let code = format!("{BOOT} exit($run(['mariadb-dump', 'mysqldump'], ['--single-transaction', '--quick', '--skip-lock-tables', '--no-tablespaces'], STDIN, STDOUT));");
        let dump = self.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], &[], true)?;
        let end = String::from_utf8_lossy(&dump.out[dump.out.len().saturating_sub(200)..]).into_owned();
        if dump.ok && end.contains("Dump completed") { Ok(dump.out) } else { Err(format!("The database could not be copied: {}", dump.err.trim().lines().last().unwrap_or("it ended early"))) }
    }

    /// In which phase the panel noted the error of each extension, "boot" or "runtime" for example. Empty when it cannot say.
    pub fn phases(&self) -> BTreeMap<String, String> {
        let code = format!("{BOOT} foreach (Illuminate\\Support\\Facades\\DB::table('extensions')->whereNotNull('error_phase')->pluck('error_phase', 'identifier') as $id => $phase) echo $id, ' ', $phase, \"\\n\";");
        let got = self.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], &[], true);
        let text = got.ok().filter(|o| o.ok).map(|o| o.text()).unwrap_or_default();
        text.lines().filter_map(|l| l.split_once(' ')).map(|(id, phase)| (id.to_string(), phase.trim().to_string())).collect()
    }

    /// Which of these tables are in the panel's database.
    pub fn tables(&self, names: &[String]) -> Result<Vec<String>, String> {
        if names.is_empty() {
            return Ok(Vec::new());
        }
        let code = format!("{BOOT} foreach (array_slice($argv, 1) as $n) if (Illuminate\\Support\\Facades\\Schema::hasTable($n)) echo $n, \"\\n\";");
        let mut args = vec![code.as_str()];
        args.extend(names.iter().map(String::as_str));
        let seen = self.sh("c=$1; shift; exec php -d display_errors=stderr -r \"$c\" -- \"$@\"", &args, &[], true)?;
        if seen.ok { Ok(seen.text().lines().map(package::plain).filter(|t| names.contains(t)).collect()) } else { Err(seen.reason()) }
    }

    /// Whether the database takes what a copy would be loaded with. Asked before anything is changed for that.
    pub fn takes_database(&self) -> Result<(), String> {
        let code = format!("{BOOT} exit($run(['mariadb', 'mysql'], ['--default-character-set=utf8mb4'], STDIN, STDOUT));");
        let asked = self.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], b"select 1;\n", true)?;
        if asked.ok {
            return Ok(());
        }
        let why = asked.err.trim().lines().last().unwrap_or("no reason given").trim_end_matches('.').to_string();
        Err(format!("The panel's database does not answer: {}. Nothing was changed. Once it answers, run the same command again.", package::plain(&why)))
    }

    /// Loads a copy, then drops tables that did not exist when it was made.
    pub fn restore(&self, sql: &[u8]) -> Result<(), String> {
        let code = format!("/* byteprint-load */ {BOOT} exit($run(['mariadb', 'mysql'], ['--default-character-set=utf8mb4'], STDIN, STDOUT));");
        let loaded = self.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], sql, true)?;
        if !loaded.ok {
            return Err(format!("The database copy could not be loaded: {}", loaded.err.trim().lines().last().unwrap_or("no reason given")));
        }
        let tables = tables_in(sql);
        let code = format!("/* byteprint-load */ {BOOT} $keep = array_slice($argv, 1); if (count($keep) < 10) exit(5); $s = Illuminate\\Support\\Facades\\Schema::getFacadeRoot(); $s->disableForeignKeyConstraints(); foreach ($s->getTables($c['database']) as $t) if (!in_array($t['name'], $keep, true)) $s->drop($t['name']);");
        let mut args = vec![code.as_str()];
        args.extend(tables.iter().map(String::as_str));
        let cleaned = self.sh("c=$1; shift; exec php -d display_errors=stderr -r \"$c\" -- \"$@\"", &args, &[], true)?;
        if cleaned.ok { Ok(()) } else { Err(format!("Newer tables could not be cleared: {}", cleaned.reason())) }
    }

    /// Every file of the installed extensions, by extension id.
    pub fn files(&self) -> Result<BTreeMap<String, Files>, String> {
        let got = self.sh("tar -cf - --exclude=node_modules -C extensions .", &[], &[], true)?;
        if !got.ok {
            return Err(format!("The extension files could not be read: {}", got.reason()));
        }
        let mut all: BTreeMap<String, Files> = BTreeMap::new();
        let mut archive = tar::Archive::new(got.out.as_slice());
        for entry in archive.entries().map_err(|e| e.to_string())? {
            let mut entry = entry.map_err(|e| e.to_string())?;
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry.path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
            let Some((id, inner)) = path.trim_start_matches("./").split_once('/') else { continue };
            if !package::valid_id(id) {
                continue;
            }
            let (id, inner) = (id.to_string(), inner.to_string());
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            all.entry(id).or_default().insert(inner, bytes);
        }
        Ok(all)
    }
}

#[cfg(not(unix))]
pub fn is_root() -> bool {
    false
}

#[cfg(unix)]
pub fn is_root() -> bool {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").is_ok_and(|m| m.uid() == 0)
}

/// What an installation left in the folder of the extensions.
#[derive(Debug, PartialEq)]
pub struct Leftover {
    pub place: String,
    /// It may be the only copy of an extension that is missing: this one, when its name could be read.
    pub only: Option<String>,
    pub gone: bool,
}

fn parse_leftovers(text: &str) -> Vec<Leftover> {
    let read = |line: &str| {
        let mut parts = line.split('\t');
        let (kind, place, id) = (parts.next()?, package::plain(parts.next()?), package::plain(parts.next()?));
        matches!(kind, "only" | "gone" | "old").then(|| Leftover { place, only: (kind == "only").then_some(id), gone: kind == "gone" })
    };
    text.lines().filter_map(read).collect()
}

fn in_pieces(from: &mut dyn Read, to: &mut dyn Write) -> std::io::Result<()> {
    let mut piece = vec![0; 1 << 16];
    loop {
        let n = match from.read(&mut piece) {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            n => n?,
        };
        to.write_all(&(n as u32).to_be_bytes())?;
        to.write_all(&piece[..n])?;
        if n == 0 {
            return to.flush();
        }
    }
}

/// Docker, or Podman on a machine that only has that.
pub fn docker() -> Command {
    static NAME: std::sync::OnceLock<&str> = std::sync::OnceLock::new();
    let there = |name: &str| Command::new(name).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok();
    Command::new(NAME.get_or_init(|| if !there("docker") && there("podman") { "podman" } else { "docker" }))
}

/// The same folder always gets the same name, however it was written.
pub fn whole(folder: &str) -> String {
    let full = std::path::absolute(folder).unwrap_or_else(|_| folder.into());
    full.components().collect::<std::path::PathBuf>().to_string_lossy().into_owned()
}

/// The folder a panel without Docker is in: where its worker runs, or one of the usual places.
fn on_this_machine() -> Option<String> {
    let there = |folder: &str| std::path::Path::new(folder).join("artisan").exists();
    USUAL.iter().find(|f| there(f)).map(|f| (*f).to_string()).or_else(|| {
        let service = std::fs::read_to_string("/etc/systemd/system/pteroq.service").ok()?;
        worker_folder(&service).filter(|f| there(f))
    })
}

/// `ExecStart=/usr/bin/php /srv/www/panel/artisan queue:work …`
fn worker_folder(service: &str) -> Option<String> {
    let line = service.lines().find(|l| l.trim_start().starts_with("ExecStart"))?;
    line.split_whitespace().find_map(|word| word.strip_suffix("/artisan")).filter(|f| f.starts_with('/')).map(str::to_string)
}

fn strange(version: &str) -> String {
    let version = package::plain(version);
    let old = version.split(['-', '+']).next() == Some("2.0.0") && version.contains('-');
    if old {
        return format!("This panel ({version}) is a test version from before 2.0.0, and its extension commands answer differently. Nothing was changed. Bring the panel to 2.0.0 or newer first.");
    }
    format!("This byp does not understand the extension commands of panel {version}. It was made for {TRIED}. Nothing was changed. Get the newest byp: byp self-update")
}

/// Whether the panel is newer than anything byp was tried with.
pub fn untried(version: &str) -> bool {
    let number = |v: &str| -> Option<(u32, u32)> { let mut n = v.split(['.', '-', '+']); Some((n.next()?.parse().ok()?, n.next()?.parse().ok()?)) };
    number(version).zip(number(TRIED)).is_some_and(|(now, tried)| now > tried)
}

/// A running container whose image is made for v1.
fn v1_container(running: &str) -> Option<String> {
    running.lines().filter_map(|l| l.split_once('\t')).find(|(_, image)| image.contains("blueprintframework/")).map(|(name, _)| name.to_string())
}

/// `found` is the version and, with Blueprint, the word for it.
fn v1_words(place: &str, found: &str) -> String {
    let found = package::plain(found.trim());
    let (version, with) = found.strip_suffix("blueprint").map_or((found.as_str(), ""), |v| (v.trim(), " with Blueprint"));
    let version = if version.is_empty() { String::new() } else { format!(" ({version})") };
    format!("This is a Pterodactyl v1 panel{version}{with}: {place}. Byteprint is for v2, so nothing was changed. \
        Keep using Blueprint there, or bring the panel to v2 first: byp move --look says what would happen and changes nothing. \
        Extensions can come along: byp convert <file>. If you have a v2 panel somewhere else, say where with --panel.")
}

/// The panel's own folders that have to survive a new container.
const KEPT: &[(&str, &str)] = &[("/app/var", "var"), ("/app/extensions", "extensions"), ("/app/public/assets/extensions", "extension-assets"), ("/app/storage/app", "storage-app")];

/// Folders that are only inside the container, each with a place for it on the machine.
pub fn unmounted(mounts: &[Mount]) -> Vec<(&'static str, String)> {
    // Beside the folders that are already kept, or where the panel's own example puts them.
    let beside = KEPT.iter().find_map(|(target, _)| {
        let mount = mounts.iter().find(|m| m.kind == "bind" && m.target == *target)?;
        mount.source.trim_end_matches('/').rsplit_once('/').map(|(folder, _)| folder).filter(|f| !f.is_empty())
    });
    let base = beside.unwrap_or("/srv/pterodactyl");
    let kept = |target: &str| mounts.iter().any(|m| m.kind != "tmpfs" && target.strip_prefix(m.target.trim_end_matches('/')).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')));
    KEPT.iter().filter(|(target, _)| !kept(target)).map(|(target, name)| (*target, format!("{base}/{name}"))).collect()
}

pub fn tables_in(sql: &[u8]) -> Vec<String> {
    sql.split(|b| *b == b'\n')
        .filter_map(|line| line.strip_prefix(b"CREATE TABLE `"))
        .filter_map(|rest| rest.split(|b| *b == b'`').next())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// Reads the panel's extension table: id → (state, error).
fn active_theme(table: &str) -> (String, Option<String>) {
    for line in table.lines().filter(|l| l.starts_with('|')) {
        let mut cells = line.trim_matches('|').split('|').map(str::trim);
        let (id, state) = (cells.next().unwrap_or_default(), cells.next_back().unwrap_or_default());
        if state == "active" || state.starts_with("active,") {
            return (id.into(), state.split_once("unusable: ").map(|(_, why)| package::plain(why)));
        }
    }
    ("classic".into(), None)
}

/// `docker-panel-1` stays as it is. Where a character had to be replaced, or the name is long, a short sum of the real one keeps it apart.
pub fn key_for(name: &str) -> String {
    let short: String = name.chars().take(80).map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '-' }).collect();
    if short == name { short } else { format!("{}-{}", short.trim_end_matches('-'), &package::hex(&sha2::Sha256::digest(name.as_bytes()))[..10]) }
}

#[derive(Debug, PartialEq)]
struct Line {
    state: String,
    version: String,
    error: String,
}

fn parse_table(text: &str) -> BTreeMap<String, Line> {
    let mut rows: BTreeMap<String, Line> = BTreeMap::new();
    let mut last = String::new();
    for line in text.lines().filter(|l| l.starts_with('|')) {
        // The name can hold any character, so read the fixed columns from both ends.
        let Some((id, rest)) = line[1..].split_once('|') else { continue };
        let id = id.trim().to_string();
        if id == "ID" {
            continue;
        }
        if id.is_empty() {
            // A long error continues on the next line.
            if let Some(row) = rows.get_mut(&last) {
                let more = rest.trim_end().trim_end_matches('|').rsplit('|').next().unwrap_or_default().trim();
                row.error = package::plain(format!("{} {more}", row.error).trim());
            }
            continue;
        }
        let state = [" enabled ", " disabled ", " not registered ", " error "]
            .iter()
            .filter_map(|s| {
                let at = rest.match_indices('|').find(|(n, _)| rest[n + 1..].starts_with(s))?;
                Some((at.0, s.trim(), at.0 + 1 + s.len()))
            })
            .min_by_key(|(at, ..)| *at);
        if let Some((at, state, end)) = state {
            let error = rest[end..].trim_start().trim_start_matches('|').trim_end().trim_end_matches('|').trim();
            let version = rest[..at].rsplit('|').nth(1).unwrap_or_default().trim();
            rows.insert(id.clone(), Line { state: state.to_string(), version: package::plain(version), error: package::plain(error) });
            last = id;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_call_that_only_looks_ends_when_nothing_comes() {
        let panel = Panel::at(Place::Host("/tmp".into()), None, None);
        let begun = std::time::Instant::now();
        let most = Some(Duration::from_millis(600));
        assert!(panel.run_for("echo a; exec sleep 20", &[], b"", false, None, most).err().is_some_and(|why| why.contains("no answer")));
        assert!(begun.elapsed() < Duration::from_secs(10));
        // One that goes on giving signs may take longer.
        assert_eq!(panel.run_for("for n in 1 2 3 4 5; do echo $n; sleep 0.3; done; cat", &[], b"in", false, None, most).unwrap().text(), "1\n2\n3\n4\n5\nin");
        assert!(!panel.run("exit 3", &[], &[], false, None).unwrap().ok);
    }

    #[test]
    fn a_stream_ends_with_an_empty_piece() {
        let mut out = Vec::new();
        in_pieces(&mut &b"abc"[..], &mut out).unwrap();
        assert_eq!(out, b"\0\0\0\x03abc\0\0\0\0");
    }

    #[cfg(unix)]
    #[test]
    fn only_files_named_after_their_content_get_the_old_date() {
        let top = std::env::temp_dir().join(format!("byp-dates-{}", std::process::id()));
        let at = |name: &str| top.join("public/assets/extensions/a").join(name);
        let good = "0a".repeat(32);
        let files = [format!("{good}/client.js"), format!("{good}/deep/two words.css"), "_development".into(), "old.js".into(), format!("{}/x.js", "0g".repeat(32)), "0a0a/y.js".into()];
        for file in &files {
            std::fs::create_dir_all(at(file).parent().unwrap()).unwrap();
            std::fs::write(at(file), "x").unwrap();
        }
        assert!(Command::new("sh").arg("-c").arg(DATES).current_dir(&top).status().unwrap().success());
        let old = |file: &str| std::fs::metadata(at(file)).unwrap().modified().unwrap() == std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_451_606_400);
        assert_eq!(files.iter().map(|f| old(f)).collect::<Vec<_>>(), [true, true, false, false, false, false]);
        std::fs::remove_dir_all(&top).unwrap();
    }

    #[test]
    fn reads_the_panel_table() {
        let table = "+--+\n| ID   | Name  | Version | UI  | State    | Error        |\n+--+\n\
                     | good | A | B | 1.0.0   | no  | enabled  |              |\n\
                     | bad  | Bad   | 1.0.0   | no  | enabled  | first | half |\n\
                     |      |       |         |     |          | second       |\n\
                     | off  | Off   | 1.0.0   | yes | disabled |              |\n+--+";
        let rows = parse_table(table);
        let line = |state: &str, error: &str| Line { state: state.into(), version: "1.0.0".into(), error: error.into() };
        assert_eq!(rows["good"], line("enabled", ""));
        assert_eq!(rows["bad"], line("enabled", "first | half second"));
        assert_eq!(rows["off"].state, "disabled");
    }

    #[test]
    fn every_panel_has_a_key_of_its_own() {
        assert_eq!(key_for("docker-byteprint-live1-panel-1"), "docker-byteprint-live1-panel-1");
        let mut all: Vec<String> = ["host/srv/a-b", "host/srv/a.b", "host/srv/a/b", "host/srv/a_b", "docker-a_b", "docker-a.b", "docker-a-b"].iter().map(|n| key_for(n)).collect();
        assert!(all.iter().all(|k| k.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')));
        all.sort();
        all.dedup();
        assert_eq!(all.len(), 7, "{all:?}");
    }

    #[test]
    fn reads_what_was_left_behind() {
        let seen = parse_leftovers("old\textensions/.previous-abcdefghijkl\t\nonly\textensions/.previous-bbcdefghijkl\tgood\ngone\textensions/.staging-cbcdefghijkl\tgood\nnoise\n");
        assert_eq!(seen.iter().map(|l| (l.only.as_deref(), l.gone)).collect::<Vec<_>>(), [(None, false), (Some("good"), false), (None, true)]);
    }

    #[test]
    fn one_folder_has_one_name() {
        let plain = whole("/srv/panel");
        assert_eq!((whole("/srv/panel/"), whole("/srv/./panel//")), (plain.clone(), plain));
        assert!(whole("panel").len() > "panel".len());
    }

    #[test]
    fn finds_the_panel_of_the_worker() {
        assert_eq!(worker_folder("[Service]\nExecStart=/usr/bin/php /srv/www/panel/artisan queue:work --queue=high\n").as_deref(), Some("/srv/www/panel"));
        assert_eq!(worker_folder("[Service]\nExecStart=/usr/bin/php artisan queue:work\n"), None);
    }

    #[test]
    fn says_what_a_panel_is_too_old_or_new_for() {
        assert!(untried("2.1.0") && untried("3.0.0-beta.1") && !untried("2.0.9") && !untried("canary"));
        assert!(strange("2.0.0-beta.1").contains("test version") && strange("2.2.0").contains("self-update"));
    }

    #[test]
    fn finds_folders_that_vanish_with_the_container() {
        let mount = |kind: &str, source: &str, target: &str| Mount { kind: kind.into(), source: source.into(), target: target.into() };
        // The panel's own example has no line for uploads.
        let example = [mount("bind", "/data/panel/var", "/app/var"), mount("bind", "/data/panel/extensions", "/app/extensions"),
            mount("bind", "/data/panel/extension-assets", "/app/public/assets/extensions"), mount("bind", "/data/panel/logs", "/app/storage/logs")];
        assert_eq!(unmounted(&example), [("/app/storage/app", "/data/panel/storage-app".to_string())]);
        let wide = [mount("volume", "", "/app/var"), mount("volume", "", "/app/storage/"), mount("volume", "", "/app/public"), mount("tmpfs", "", "/app/extensions")];
        assert_eq!(unmounted(&wide), [("/app/extensions", "/srv/pterodactyl/extensions".to_string())]);
        assert_eq!(unmounted(&[mount("volume", "", "/app/va")]).len(), 4);
    }

    #[test]
    fn knows_a_v1_panel() {
        assert_eq!(v1_container("db\tmariadb:11\nold\tghcr.io/blueprintframework/blueprint:v1.11.11\n").as_deref(), Some("old"));
        assert_eq!(v1_container("db\tmariadb:11\n"), None);
        assert!(v1_words("/x", "1.11.11 blueprint\n").starts_with("This is a Pterodactyl v1 panel (1.11.11) with Blueprint: /x."));
        assert!(v1_words("/x", " \n").starts_with("This is a Pterodactyl v1 panel: /x."));
    }

    #[test]
    fn finds_tables_in_a_dump() {
        assert_eq!(tables_in(b"x\nCREATE TABLE `users` (\n  `id`\nCREATE TABLE `nodes` (\n"), ["users", "nodes"]);
    }
}
