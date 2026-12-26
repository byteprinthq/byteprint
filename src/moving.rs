//! `byp move`: a panel 1.x becomes a panel 2.x on the same machine. Everything is prepared and tried beside the running panel.
//! Each step is written down before it is taken, so `byp move back` can put things right from wherever it stopped.

use crate::compose::{Compose, IMAGE, with_image, with_volumes};
use crate::menu;
use crate::ops::Done;
use crate::package::{hex, plain};
use crate::panel::{Hold, Mount, Panel, Place, docker, is_root, key_for, unmounted};
use crate::site::{self, Found, Kind};
use crate::still;
use crate::store::{self, BUSY, ended, now, when};
use crate::ui::{Dot, Ui};
use crate::v1::{self, DB, Facts, Seen, Word, many};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

/// In the environment of everything byp move starts, so that what goes on after byp was killed can be found.
const MARK: &str = "BYP_MOVE";
/// The value of it: which panel. Another one may be on its way at the same time.
static WHO: std::sync::OnceLock<String> = std::sync::OnceLock::new();

#[derive(Debug, Default)]
pub struct Wish {
    pub look: bool,
    pub yes: bool,
    /// The version to go to.
    pub to: Option<String>,
}

/// How far it got. Written before the step is taken.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Step {
    /// The new folder is being filled. Up to `Ready` the old panel has not noticed anything.
    Preparing,
    Rehearsing,
    Ready,
    /// The files of the web server.
    Web,
    /// Maintenance mode, and the worker stops.
    Closing,
    /// The safety copy.
    Copying,
    /// The database of the panel itself. From here on it has to come back from the copy.
    Migrating,
    Swapping,
    Checking,
    Opening,
    Done,
    Returning,
    Returned,
}

/// A database that is only there for the rehearsal.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Copy {
    name: String,
    /// Who made it: "panel", "root", or "given" when somebody made it by hand.
    by: String,
    user: String,
}

/// A file of the machine that byp changed.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Edited {
    file: String,
    /// The name of the copy of it as it was, beside the journal.
    kept: String,
    /// The checksum of what byp wrote.
    sum: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Dump {
    file: String,
    sum: String,
    time: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Journal {
    format: u32,
    /// The folder of the panel, or docker:NAME.
    panel: String,
    from: String,
    to: String,
    time: u64,
    step: Step,
    /// The database of the panel is not what it was.
    touched: bool,
    /// People could use the new panel.
    live: bool,
    was_closed: bool,
    owner: Option<(u32, u32)>,
    old: String,
    new: String,
    /// The new folder is complete, for this version.
    prepared: Option<String>,
    /// Where a new panel lies that people had used already. It is never used again and never written over.
    #[serde(default)]
    parked: Vec<String>,
    copy: Option<Copy>,
    #[serde(default)]
    edited: Vec<Edited>,
    #[serde(default)]
    units: Vec<String>,
    dump: Option<Dump>,
    facts: Option<Facts>,
    /// The copies of what lay in the old container or on its volumes.
    #[serde(default)]
    files: Vec<Dump>,
    /// Those are not back yet, whatever else is. Only what was read again in the old panel's new container clears this.
    #[serde(default)]
    files_pending: bool,
    /// The copy of the database of 2.x, made before it went back.
    later: Option<Dump>,
    /// Where the move was when the way back began.
    #[serde(default)]
    came_from: Option<Step>,
    /// On the way back byp closed 2.x itself, and not its owner.
    #[serde(default)]
    shut: bool,
    /// The old database is going in, or is in. What is there now is no longer that of 2.x.
    #[serde(default)]
    loading: bool,
    /// The way in which the page of the panel could be opened from here.
    page: Option<String>,
    compose: Option<Compose>,
    helper: Option<String>,
}

struct Work {
    dir: PathBuf,
    j: Journal,
    /// Nobody else changes this panel through byp as long as this is held.
    _lock: File,
    /// Set when the notes could not be written on a way that does not need them.
    unnoted: Option<bool>,
}

fn journal(dir: &Path) -> Option<Journal> {
    serde_json::from_slice(&fs::read(dir.join("journal.json")).ok()?).ok()
}

/// Every move byp has notes about.
fn all() -> Vec<(PathBuf, Journal)> {
    let homes = fs::read_dir(store::home()).into_iter().flatten().flatten();
    homes.map(|e| e.path().join("move")).filter_map(|dir| Some((dir.clone(), journal(&dir)?))).collect()
}

/// The move somebody means: the one of this panel, or else the only one that is there or was cut off.
fn meant(place: Option<&str>) -> Result<(PathBuf, Journal), String> {
    let mut found = all();
    if let Some(place) = place {
        let place = real(place);
        found.retain(|(_, j)| j.panel == place);
    } else if found.len() > 1 && found.iter().filter(|(_, j)| j.cut_off()).count() == 1 {
        found.retain(|(_, j)| j.cut_off());
    }
    match found.len() {
        0 => Err("byp has not moved a panel here, so there is nothing to go back from.".into()),
        1 => Ok(found.remove(0)),
        _ => Err(format!("byp has moved several panels: {}. Say which one with --panel.", found.iter().map(|(_, j)| j.panel.clone()).collect::<Vec<_>>().join(", "))),
    }
}

/// A folder behind all links; the way to it stays when the folder itself is away for a moment.
fn real(place: &str) -> String {
    if place.starts_with("docker:") {
        return place.to_string();
    }
    let full = PathBuf::from(crate::panel::whole(place));
    let real = fs::canonicalize(&full).or_else(|_| {
        let parent = fs::canonicalize(full.parent().unwrap_or(&full))?;
        Ok::<_, std::io::Error>(parent.join(full.file_name().unwrap_or_default()))
    });
    real.unwrap_or(full).to_string_lossy().into_owned()
}

impl Journal {
    /// Something of the panel people use was begun and not ended.
    fn cut_off(&self) -> bool {
        matches!(self.step, Step::Web | Step::Closing | Step::Copying | Step::Migrating | Step::Swapping | Step::Checking | Step::Opening | Step::Returning)
    }

    /// Why nothing else may be done with this panel now.
    fn words(&self, dir: &Path) -> String {
        // Whoever holds the lock is still at it.
        if File::open(dir.with_file_name("lock")).is_ok_and(|f| f.try_lock().is_err()) {
            return format!("{BUSY} It is being moved to 2.x or back. Try again when that is ready.");
        }
        if self.step == Step::Opening {
            return "Moving this panel to 2.x was cut off at the very end, when all had been checked. To finish it: byp move. To have the old panel again: byp move back".into();
        }
        let what = if self.step == Step::Returning { "The way back to the old panel" } else { "Moving this panel to 2.x" };
        format!("{what} was cut off, so the panel may be closed or half moved. This brings the old panel back, as it was: byp move back")
    }
}

/// What every other command has to know first: a move of this panel that was cut off.
pub fn unfinished(place: Option<&str>) -> Option<String> {
    let place = place.map(real);
    all().into_iter().find(|(_, j)| j.cut_off() && place.as_ref().is_none_or(|p| *p == j.panel)).map(|(dir, j)| j.words(&dir))
}

fn lock(dir: &Path) -> Result<File, String> {
    let above = dir.parent().unwrap_or(dir);
    store::private_dir(&store::home()).and_then(|()| store::private_dir(above)).and_then(|()| store::private_dir(dir)).map_err(|e| format!("{} cannot be written: {e}. Run byp with sudo.", dir.display()))?;
    let file = File::create(above.join("lock")).map_err(|e| format!("{} cannot be written: {e}.", above.display()))?;
    store::wait_for(|| Ok(file.try_lock().is_ok().then_some(())))?;
    let _ = WHO.set(above.file_name().unwrap_or_default().to_string_lossy().into_owned());
    Ok(file)
}

fn sum(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// Writes a file of the machine in one go; owner and rights stay. The new one is hidden until then, so no web server reads it.
fn put_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let part = path.with_file_name(format!(".{}.byp", path.file_name().unwrap_or_default().to_string_lossy()));
    let done = (|| {
        let about = fs::metadata(path)?;
        let mut file = File::create(&part)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::set_permissions(&part, about.permissions())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            // Somebody who is not root owns the file himself.
            let _ = std::os::unix::fs::chown(&part, Some(about.uid()), Some(about.gid()));
        }
        fs::rename(&part, path)
    })();
    done.map_err(|e: std::io::Error| {
        let _ = fs::remove_file(&part);
        format!("{} cannot be written: {e}.", path.display())
    })
}

/// A folder is only there after a power cut when the one around it was written too.
fn settle_folder(path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = File::open(parent).and_then(|f| f.sync_all());
    }
}

impl Work {
    fn step(&mut self, step: Step) -> Result<(), String> {
        #[cfg(feature = "stops")]
        stop_here(self.j.step, "!");
        self.j.step = step;
        self.j.touched |= matches!(step, Step::Migrating);
        still::closed(matches!(step, Step::Closing | Step::Copying | Step::Migrating | Step::Swapping | Step::Checking | Step::Opening | Step::Returning).then_some("byp move back"));
        self.save()?;
        #[cfg(feature = "stops")]
        stop_here(step, "");
        Ok(())
    }

    fn save(&mut self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(&self.j).map_err(|e| e.to_string())?;
        let file = self.dir.join("journal.json");
        if let Err(e) = store::write(&file, &bytes) {
            let Some(unnoted) = &mut self.unnoted else { return Err(format!("The journal of the move cannot be written: {e}.")) };
            *unnoted = true;
            return Ok(());
        }
        settle_folder(&file);
        Ok(())
    }

    fn panel(&self, folder: &str) -> Panel {
        Panel::at(Place::Host(folder.into()), self.j.owner, None).with(mark())
    }

    /// The panel of 2.x before it is in its place.
    fn new_panel(&self) -> Panel {
        match &self.j.helper {
            Some(helper) => Panel::at(Place::Docker(helper.clone()), self.j.owner, None).with(mark()),
            None => self.panel(&self.j.new),
        }
    }

    /// The panel at the place people know.
    fn here(&self) -> Panel {
        match self.j.panel.strip_prefix("docker:") {
            Some(name) => Panel::at(Place::Docker(name.into()), self.j.owner, None).with(mark()),
            None => self.panel(&self.j.panel),
        }
    }

    /// Changes a file of the machine, with a copy of it noted first.
    fn edit(&mut self, file: &Path, old: &str, new: &str) -> Result<(), String> {
        let name = file.display().to_string();
        let kept = format!("file-{}-{}", self.j.edited.len(), file.file_name().unwrap_or_default().to_string_lossy());
        store::write(&self.dir.join(&kept), old.as_bytes()).map_err(|e| format!("A copy of {name} could not be kept: {e}. Nothing was changed in it."))?;
        self.j.edited.push(Edited { file: name, kept, sum: sum(new.as_bytes()) });
        self.save()?;
        put_file(file, new.as_bytes())
    }

    /// Puts the files back that byp changed. One that somebody changed since stays, and is named.
    fn unedit(&mut self) -> Result<Vec<String>, String> {
        let mut left = Vec::new();
        for one in self.j.edited.clone().iter().rev() {
            let (path, old) = (Path::new(&one.file), fs::read(self.dir.join(&one.kept)).map_err(|e| format!("The copy of {} cannot be read: {e}.", one.file))?);
            match fs::read(path) {
                Ok(now) if now == old => {}
                Ok(now) if sum(&now) == one.sum => put_file(path, &old)?,
                _ => left.push(one.file.clone()),
            }
        }
        self.j.edited.retain(|e| left.contains(&e.file));
        self.save()?;
        Ok(left)
    }
}

/// For the tests: ends byp like a power cut, right after a step was written down, or with ! after it was taken.
#[cfg(feature = "stops")]
fn stop_here(step: Step, when: &str) {
    let name = serde_json::to_value(step).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    cut(&format!("{name}{when}"));
}

fn cut(_name: &str) {
    #[cfg(feature = "stops")]
    if std::env::var("BYP_STOP").is_ok_and(|s| s == _name) {
        eprintln!("stopped at {_name}");
        std::process::abort();
    }
}

fn mark() -> Vec<(String, String)> {
    vec![(MARK.into(), WHO.get().map_or("look", String::as_str).into())]
}

pub fn run(ui: &mut Ui, word: Option<&str>, place: Option<&str>, url: Option<String>, wish: &Wish) -> Done {
    match word {
        None => {
            if !wish.look {
                stay();
            }
            go(ui, place, url, wish)
        }
        Some("back") => {
            stay();
            back(ui, place, wish)
        }
        _ => away(ui, place, wish),
    }
}

/// A connection that breaks ends every program that was started over it. This one starts itself again deaf to that.
fn stay() {
    #[cfg(unix)]
    if std::env::var_os("BYP_STAYS").is_none() && let Ok(me) = std::env::current_exe() {
        use std::os::unix::process::CommandExt;
        // It only comes back when it did not work, and then it goes on as it is.
        let _ = std::process::Command::new("sh").args(["-c", "trap '' HUP; exec \"$@\"", "sh"]).arg(me).args(std::env::args_os().skip(1)).env("BYP_STAYS", "1").exec();
    }
}

/// What was found out about the old panel and the machine it is on.
struct Plan {
    old: Panel,
    /// The folder behind all links, or docker:NAME.
    place: String,
    /// Every way to write that folder.
    names: Vec<String>,
    from: String,
    to: String,
    tried: bool,
    seen: Seen,
    web: Vec<(Kind, PathBuf, String, Found)>,
    units: Vec<String>,
    page: Option<String>,
    compose: Option<Compose>,
    stops: usize,
    data: Value,
}

/// Opens the sign-in page and one file it asks for, on this machine first. `is` says whether that file is one of this panel's.
const PAGE: &str = r#"$secret = trim((string) stream_get_contents(STDIN)); $last = ['way' => null, 'code' => 0, 'ok' => false];
foreach (array_slice($argv, 1) as $way) {
  [$from, $url] = explode(' ', $way, 2); $u = parse_url($url); if (empty($u['host'])) continue;
  $port = $u['port'] ?? (($u['scheme'] ?? '') === 'https' ? 443 : 80); $base = rtrim($url, '/');
  $get = function ($path, $cookie = '') use ($from, $u, $port, $base) {
    $h = curl_init($base.$path); curl_setopt_array($h, [CURLOPT_RETURNTRANSFER => true, CURLOPT_HEADER => true, CURLOPT_TIMEOUT => 25, CURLOPT_CONNECTTIMEOUT => 5, CURLOPT_SSL_VERIFYPEER => false, CURLOPT_SSL_VERIFYHOST => 0, CURLOPT_ENCODING => '', CURLOPT_PROXY => '']);
    if ($from === 'here') curl_setopt($h, CURLOPT_RESOLVE, [$u['host'].":$port:127.0.0.1"]);
    if ($cookie !== '') curl_setopt($h, CURLOPT_COOKIE, $cookie);
    $all = (string) curl_exec($h); $n = curl_getinfo($h, CURLINFO_HEADER_SIZE); return [curl_getinfo($h, CURLINFO_RESPONSE_CODE), substr($all, 0, $n), substr($all, $n)];
  };
  $cookie = ''; if ($secret !== '' && preg_match('/^set-cookie:\s*laravel_maintenance=([^;\s]+)/mi', $get("/$secret")[1], $m)) $cookie = 'laravel_maintenance='.$m[1];
  [$code, , $body] = $get('/auth/login', $cookie); $file = ''; $ok = false;
  if ($code === 200 && preg_match('~(?:src|href)=["\'](?:https?://[^/"\']+)?(/[^"\'?]*?assets/[^"\'?]+\.(?:js|css))~', $body, $m)) { $file = $m[1]; $ok = is_file("public$file") && $get($file, $cookie)[0] === 200; }
  $now = ['way' => $way, 'code' => $code, 'ok' => $ok, 'file' => $file]; if ($ok) { echo json_encode($now); exit; } if ($code > $last['code'] || !$last['way']) $last = $now;
}
echo json_encode($last);"#;

#[derive(Debug, Default, Deserialize)]
struct Page {
    way: Option<String>,
    code: u32,
    ok: bool,
}

fn page(panel: &Panel, ways: &[String], secret: &str) -> Page {
    let mut args = vec![PAGE];
    args.extend(ways.iter().map(String::as_str));
    let got = panel.sh("c=$1; shift; exec php -d display_errors=0 -r \"$c\" -- \"$@\"", &args, secret.as_bytes(), true);
    got.ok().and_then(|o| serde_json::from_slice(&o.out).ok()).unwrap_or_default()
}

fn ways(url: &str, inside: bool) -> Vec<String> {
    let mut all = vec![format!("here {url}")];
    if inside {
        all.push("here http://127.0.0.1".into());
    } else if let Some(host) = url.split_once("://").and_then(|(_, r)| r.split(['/', ':']).next()).filter(|h| !h.is_empty()) {
        // Something in front of this machine can do the https or have another port.
        all.push(format!("here http://{host}"));
    }
    all.push(format!("out {url}"));
    all
}

/// Free room for whoever writes at this place: the disk and its bytes.
fn free(path: &Path) -> Option<(String, u64)> {
    let at = path.ancestors().find(|p| p.exists())?;
    let text = site::say("df", &["-Pk", &at.display().to_string()]).ok()?;
    let line = text.lines().last()?;
    let mut n = line.split_whitespace();
    Some((n.next()?.to_string(), n.nth(2)?.parse::<u64>().ok()? * 1024))
}

fn size(bytes: u64) -> String {
    if bytes >= 1 << 30 { format!("{:.1} GB", bytes as f64 / f64::from(1 << 30)) } else { format!("{} MB", bytes.div_ceil(1 << 20)) }
}

fn list(names: &[String], most: usize) -> String {
    let shown = names.iter().take(most).cloned().collect::<Vec<_>>().join(", ");
    if names.len() > most { format!("{shown} and {} more", names.len() - most) } else { shown }
}

/// Everything byp can know without changing anything.
fn look(ui: &mut Ui, place: Option<&str>, url: Option<String>, wish: &Wish) -> Result<Plan, String> {
    ui.busy("Looking at your panel");
    let (mut old, kind, from, blueprint) = Panel::any(place, url.clone())?;
    // Some releases write a v before it themselves.
    let from = from.trim_start_matches('v').to_string();
    let given = match &old.place {
        Place::Host(dir) => dir.clone(),
        Place::Docker(name) => format!("docker:{name}"),
    };
    let place = real(&given);
    if kind == 2 {
        let there = all().into_iter().find(|(_, j)| j.panel == place && j.step == Step::Done);
        return Err(match there {
            Some((_, j)) => format!("This panel was moved from {} to {} on {}. The old one again: byp move back. Without it: byp move away", j.from, j.to, when(j.time)),
            None => format!("This panel is {from} already, so there is nothing to move."),
        });
    }
    if matches!(old.place, Place::Host(_)) {
        if !is_root() {
            return Err("byp move works with folders, services and the web server of this machine. Run it with sudo.".into());
        }
        if old.owner().is_none_or(|(uid, _)| uid == 0) {
            return Err(format!("The folder storage in {place} belongs to root, so byp cannot see which user the panel runs as. Give it to the user of your web server first, for example: chown -R www-data:www-data {place}/storage"));
        }
        // Behind a link the folder itself is moved, and the link stays.
        old = Panel::at(Place::Host(place.clone()), old.owner(), url.clone());
    }
    let old = old.with(mark());
    let (to, tried) = v1::target(wish.to.as_deref())?;
    ui.step(Dot::Good, "Panel", &format!("{from}{}, {}", if blueprint { " with Blueprint" } else { "" }, old.place_text()));
    let mut words: Vec<Word> = Vec::new();
    if crate::directory::newer("1.12.0", &from) {
        words.push(Word::Stop("Panel", format!("{from} is too old for the way to 2.x, which starts at 1.12. Bring it to the newest 1.x first: https://pterodactyl.io/panel/1.0/updating.html")));
    }
    if !tried {
        words.push(Word::Care("Version", format!("{to} is newer than this byp. The rehearsal shows whether it works. Newer byp: byp self-update")));
    }
    let seen = v1::seen(&old).map_err(|why| if why.contains("the panel uses") { format!("byp move is made for MySQL and MariaDB only, and {why}. 2.x cannot use another one.") } else { format!("The panel could not be looked at: {}", ended(&why)) })?;
    ui.step(Dot::Good, "In it", &format!("{}, {}, {}", many(seen.users, "user"), many(seen.servers, "server"), many(seen.nodes, "node")));
    ui.step(Dot::Good, "Database", &format!("{}, {}, {}", seen.database.name, plain(&seen.database.version), size(seen.database.bytes)));
    words.extend(seen.words());
    let host = matches!(old.place, Place::Host(_));
    let address = url.unwrap_or_else(|| seen.url.clone());
    let opened = page(&old, &ways(&address, !host), "");
    let shut = old.closed();
    if !opened.ok && !shut {
        words.push(Word::Care("Page", format!("the sign-in page could not be opened from here at {}. byp then only sees whether the panel itself answers. If it opens at another address: --url https://panel.example.com", plain(&address))));
    }
    let mut plan = Plan {
        names: if given == place { vec![place.clone()] } else { vec![place.clone(), given] },
        old, place, from, to, tried, seen, web: Vec::new(), units: Vec::new(), page: opened.way.filter(|_| opened.ok), compose: None, stops: 0, data: Value::Null,
    };
    if host { machine(&plan.place.clone(), &mut plan, &mut words, ui) } else { container(&mut plan, &mut words, ui) }
    addons(ui, &plan, &mut words, blueprint);
    ui.busy("Asking the nodes");
    let nodes = v1::nodes(&plan.old).unwrap_or_default();
    let good = nodes.iter().filter(|n| n.version.is_some()).count();
    if good > 0 {
        ui.step(Dot::Good, "Nodes", &format!("{} of {} answer. They and their servers go on running while the panel moves", good, nodes.len()));
    }
    words.extend(v1::wings(&nodes));
    for word in &words {
        match word {
            Word::Stop(label, text) => ui.step(Dot::Bad, label, text),
            Word::Care(label, text) => ui.step(Dot::Care, label, text),
        }
    }
    plan.stops = words.iter().filter(|w| matches!(w, Word::Stop(..))).count();
    plan.data = json!({"panel": plan.place, "from": plan.from, "to": plan.to, "blueprint": blueprint, "users": plan.seen.users, "servers": plan.seen.servers, "nodes": plan.seen.nodes,
        "database_bytes": plan.seen.database.bytes, "first": plan.stops, "ready": plan.stops == 0});
    Ok(plan)
}

/// A panel in a folder: PHP, Composer, the web server, the worker, room for everything.
fn machine(place: &str, plan: &mut Plan, words: &mut Vec<Word>, ui: &mut Ui) {
    let roots: Vec<String> = plan.names.iter().map(|n| format!("{n}/public")).collect();
    let mut php = None;
    for kind in [Kind::Nginx, Kind::Apache, Kind::Caddy] {
        for file in kind.files() {
            let Ok(text) = fs::read_to_string(&file) else { continue };
            let found = kind.look(&text, &roots);
            if found != Found::Nothing {
                php = php.or_else(|| text.lines().filter(|l| l.contains(".sock") || l.contains("fcgi")).find_map(site::php_in));
                plan.web.push((kind, file, text, found));
            }
        }
    }
    let apache = plan.web.iter().any(|(k, ..)| *k == Kind::Apache);
    if apache && php.is_none() {
        php = fs::read_dir("/etc/apache2/mods-enabled").into_iter().flatten().flatten().find_map(|e| site::php_in(&e.file_name().to_string_lossy()).filter(|_| e.file_name().to_string_lossy().ends_with(".load")));
    }
    if plan.web.is_empty() {
        words.push(Word::Care("Web server", format!("no file of nginx, Apache or Caddy names {place}/public. The panel works without the part for /assets/, but put it in by hand, for nginx:\n{}", Kind::Nginx.part(&roots[0]))));
    } else {
        let mut names: Vec<&str> = plan.web.iter().map(|(k, ..)| k.name()).collect();
        names.dedup();
        ui.step(Dot::Good, "Web server", &format!("{}, {}", names.join(" and "), list(&plan.web.iter().map(|(_, f, ..)| f.display().to_string()).collect::<Vec<_>>(), 3)));
    }
    for (kind, file, ..) in plan.web.iter().filter(|(.., found)| *found == Found::Unclear) {
        words.push(Word::Care("Web server", format!("{} is written in a way byp does not change. The panel works without it, but put this in by hand:\n{}", file.display(), kind.part(&roots[0]))));
    }
    let release = fs::read_to_string("/etc/os-release").unwrap_or_default();
    let first = |lines: &[String]| format!("Run {}, then byp move again:\n    {}", if lines.len() == 1 { "this" } else { "these" }, lines.join("\n    "));
    let missing = plan.seen.missing_parts();
    if !v1::php_fits(&plan.seen.php) {
        words.push(Word::Stop("PHP", format!("this machine has {}, and 2.x needs 8.3 or 8.4. Your panel goes on with the new one until it moves. {}", plan.seen.php, first(&v1::php_lines(&release, &plan.seen.php, &[], apache)))));
    } else if !missing.is_empty() {
        words.push(Word::Stop("PHP", format!("{} is there without {}, which 2.x needs. {}", plan.seen.php, missing.join(", "), first(&v1::php_lines(&release, &plan.seen.php, &missing, apache)))));
    } else if let Some(web) = php.as_ref().filter(|v| !plan.seen.php.starts_with(&format!("{v}."))) {
        // The command and the website can use different ones.
        if v1::php_fits(web) {
            words.push(Word::Care("PHP", format!("the web server uses {web} and the command php is {}. Both fit.", plan.seen.php)));
        } else {
            words.push(Word::Stop("PHP", format!("the web server uses {web}, and 2.x needs 8.3 or 8.4. Point it to the one the command php has ({}): change php{web}-fpm.sock in the file of your site and load it again.", plan.seen.php)));
        }
    } else {
        ui.step(Dot::Good, "PHP", &plan.seen.php);
    }
    if let Some(version) = php.filter(|_| !apache && missing.is_empty()) && let Some(gone) = fpm_without(&version) {
        words.push(Word::Stop("PHP", format!("the PHP of the web server ({version}) runs without {gone}, which 2.x needs. {}", first(&v1::php_lines(&release, &format!("{version}.0"), std::slice::from_ref(&gone), false)))));
    }
    match site::say("sh", &["-c", "COMPOSER_ALLOW_SUPERUSER=1 composer --version --no-ansi 2>/dev/null </dev/null"]) {
        Ok(text) if text.contains("version 1.") => words.push(Word::Stop("Composer", "it is version 1, and 2.x needs 2. Bring it up to date: composer self-update --2".into())),
        Ok(_) => {}
        Err(_) => words.push(Word::Stop("Composer", "it is not here, and it gets the parts of 2.x. Run this, then byp move again:\n    curl -sS https://getcomposer.org/installer | php -- --install-dir=/usr/local/bin --filename=composer".into())),
    }
    plan.units = site::workers(&plan.names);
    if plan.units.is_empty() && plan.seen.queue != "sync" {
        words.push(Word::Care("Queue", "no service keeps the worker of this panel (usually pteroq). If something else starts it, it gets the new panel after the switch.".into()));
    }
    let path = Path::new(place);
    let above = path.parent().unwrap_or(path);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if fs::metadata(path).ok().zip(fs::metadata(above).ok()).is_some_and(|(a, b)| a.dev() != b.dev()) {
            words.push(Word::Stop("Folder", format!("{place} is a disk or a mount of its own, so it cannot be given another name. Put the panel into a plain folder first.")));
        }
    }
    let mine = journal(&home_of(place));
    if Path::new(&format!("{place}-1.x")).exists() {
        words.push(Word::Stop("Folder", format!("{place}-1.x is there already, and byp keeps the old panel under that name. Give it another name first.")));
    }
    let new = new_folder(place, mine.as_ref());
    if Path::new(&new).exists() && mine.as_ref().is_none_or(|j| j.new != new) {
        words.push(Word::Stop("Folder", format!("{new} is there already, and byp did not make it. Give it another name first.")));
    }
    // Two copies of the database and one new folder, each where it will lie.
    let mut need: BTreeMap<String, (u64, u64, Vec<&str>)> = BTreeMap::new();
    let data = plan.seen.database.bytes;
    let spots = [(above.to_path_buf(), 400 << 20, "the new panel"), (store::home(), data, "the safety copy"), (PathBuf::from(&plan.seen.database.folder), data + data / 5, "the copy for the rehearsal")];
    for (at, bytes, what) in spots.iter().filter(|(_, _, what)| plan.seen.database.local || *what != "the copy for the rehearsal") {
        if let Some((disk, there)) = free(at) {
            let one = need.entry(disk).or_insert((there, 0, Vec::new()));
            one.1 += bytes;
            one.2.push(what);
        }
    }
    let tight: Vec<_> = need.iter().filter(|(_, (there, bytes, _))| there < bytes).collect();
    for (disk, (there, bytes, what)) in &tight {
        words.push(Word::Stop("Room", format!("{disk} has {} free, and {} needs {}. Make room there first.", size(*there), what.join(" and "), size(*bytes))));
    }
    if tight.is_empty() && let Some(least) = need.values().map(|v| v.0).min() {
        ui.step(Dot::Good, "Room", &format!("{} free", size(least)));
    }
}

/// The first part that PHP-FPM does not have, when it can be asked.
fn fpm_without(version: &str) -> Option<String> {
    let text = site::say(&format!("php-fpm{version}"), &["-m"]).ok()?.to_lowercase();
    v1::PARTS.iter().find(|p| !text.lines().any(|l| l.trim() == **p)).map(|p| (*p).to_string())
}

/// The folder for the new panel: beside the old one, and never one that people used already.
fn new_folder(place: &str, journal: Option<&Journal>) -> String {
    let parked = journal.map(|j| j.parked.clone()).unwrap_or_default();
    let first = format!("{place}-2.x");
    std::iter::once(first.clone()).chain((2..).map(|n| format!("{first}-{n}"))).find(|f| !parked.contains(f)).unwrap_or(first)
}

/// A panel in Docker: its compose file, and what has to stay when the container is made anew.
fn container(plan: &mut Plan, words: &mut Vec<Word>, ui: &mut Ui) {
    let name = plan.place.trim_start_matches("docker:").to_string();
    let compose = match Compose::of(&name) {
        Ok(compose) => compose,
        Err(why) => return words.push(Word::Stop("Docker", why)),
    };
    match compose.place() {
        Ok((file, _)) => ui.step(Dot::Good, "Docker", &format!("the service {} in {}", plain(&compose.service), plain(&file))),
        Err(why) => words.push(Word::Stop("Docker", why)),
    }
    let mounts = plan.old.mounts().map(|(m, _)| m).unwrap_or_default();
    if !mounts.iter().any(|m| m.kind != "tmpfs" && m.target.trim_end_matches('/') == "/app/var") {
        words.push(Word::Stop("Docker", "/app/var is only inside the container, and with it the key of the panel. A new container would lose it. Put it on a volume first, as the panel's own compose file does.".into()));
    }
    let hash = |text: Result<String, String>| text.ok().and_then(|t| t.split_whitespace().last().map(str::to_string));
    let label = docker().args(["inspect", "--type", "container", "--format", "{{index .Config.Labels \"com.docker.compose.config-hash\"}}", &name]).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if hash(compose.run(None, &["config", "--hash", &compose.service])).zip(label).is_some_and(|(a, b)| a != b) {
        words.push(Word::Care("Docker", "the compose file was changed since the panel was started. Those changes come into force with the switch too.".into()));
    }
    if let Some((disk, there)) = free(&store::home()).filter(|(_, there)| *there < plan.seen.database.bytes) {
        words.push(Word::Stop("Room", format!("{disk} has {} free, and the safety copy can need {}. Make room there first.", size(there), size(plan.seen.database.bytes))));
    }
    plan.compose = Some(compose);
}

/// What the old folder has that did not come with the panel. None of it can come along.
fn addons(ui: &mut Ui, plan: &Plan, words: &mut Vec<Word>, blueprint: bool) {
    ui.busy("Comparing the files with the original panel");
    if blueprint {
        let names = v1::blueprints(&plan.old);
        let what = if names.is_empty() { "Blueprint is in this panel, without extensions".to_string() } else { format!("Blueprint with {}", list(&names, 12)) };
        words.push(Word::Care("Add-ons", format!("{what}. They are made for 1.x and stay in the old folder. Look for them for 2.x: byp search <name>. Or bring one over yourself: byp convert <file>")));
    }
    match v1::changed(&plan.old, &plan.from) {
        Ok(found) if found.changed.is_empty() && found.added.is_empty() => ui.step(Dot::Good, "Files", "as they came with the panel"),
        Ok(found) => {
            // Blueprint changes hundreds itself; those say nothing about what somebody did.
            let say = |what: &str, files: &[String]| if files.is_empty() { String::new() } else { format!(" {} {what}: {}.", files.len(), list(files, 4)) };
            words.push(Word::Care("Files", format!("not all are as they came with the panel.{}{} These changes stay in the old folder, 2.x has other files.", say("changed", &found.changed), say("added", &found.added))));
        }
        Err(why) => words.push(Word::Care("Files", format!("byp could not compare them with the original panel: {}", ended(&why)))),
    }
}

fn home_of(place: &str) -> PathBuf {
    let name = match place.strip_prefix("docker:") {
        Some(name) => format!("docker-{name}"),
        None => format!("host{place}"),
    };
    store::home().join(key_for(&name)).join("move")
}

fn go(ui: &mut Ui, place: Option<&str>, url: Option<String>, wish: &Wish) -> Done {
    if let Some(why) = unfinished(place) {
        let there = place.map(real);
        let last = all().into_iter().find(|(_, j)| j.step == Step::Opening && there.as_ref().is_none_or(|p| *p == j.panel));
        return match last {
            Some((dir, j)) if !wish.look && !why.starts_with(BUSY) => finish(ui, dir, j),
            _ => Err(why),
        };
    }
    let plan = look(ui, place, url, wish)?;
    ui.quiet();
    ui.line("");
    if plan.stops > 0 {
        let first = if plan.stops == 1 { "One thing has to go first, it is named above.".to_string() } else { format!("{} things have to go first, they are named above.", plan.stops) };
        if wish.look {
            ui.line(&format!("{first} Nothing was changed."));
            return Ok(plan.data);
        }
        return Err(format!("{first} Nothing was changed."));
    }
    if wish.look {
        ui.line(&format!("This panel can go to {}. byp move prepares and rehearses that beside the running panel, and asks before it switches. Nothing was changed.", plan.to));
        return Ok(plan.data);
    }
    let dir = home_of(&plan.place);
    let lock = lock(&dir)?;
    let mut work = begin(&plan, dir, lock)?;
    strays();
    let plan = Plan { old: plan.old.with(mark()), ..plan };
    clean(&mut work, &plan.old)?;
    let rehearsed = prepare(&mut work, &plan, ui).and_then(|()| rehearse(&mut work, &plan, ui));
    let took = match rehearsed {
        Ok(took) => took,
        Err(why) => {
            let tidy = clean(&mut work, &plan.old).err().map(|e| format!(" {e}")).unwrap_or_default();
            return Err(format!("{} Your panel was not touched.{tidy}", ended(&why)));
        }
    };
    work.step(Step::Ready)?;
    ui.line("");
    ui.line(&format!("Everything is ready. For the switch the panel is off for about {}. Game servers go on running.", off_for(took, work.j.compose.is_some())));
    if !wish.yes && !ui.ask(&format!("Switch to {} now?", plan.to)) {
        clean(&mut work, &plan.old)?;
        ui.line(&format!("Your panel was not touched. When it suits you: {}", ui.cmd("byp move")));
        return if ui.can_ask() { Ok(json!({"moved": false, "ready": true})) } else { Err("Nobody was there to agree to the switch. To agree without a question, add --yes.".into()) };
    }
    switch(&mut work, &plan, ui)
}

/// From the rehearsal: at best about its own time, at worst twice that, on a machine that is busy just then.
fn off_for(took: Duration, docker: bool) -> String {
    let (least, more) = if docker { (6, 16) } else { (3, 8) };
    let (from, to) = (took.as_secs() + least, took.as_secs() * 2 + more);
    if to < 90 { format!("{from} to {to} seconds") } else if from.div_ceil(60) == to.div_ceil(60) { format!("{} minutes", to.div_ceil(60)) } else { format!("{} to {} minutes", from.div_ceil(60), to.div_ceil(60)) }
}

fn span(time: Duration) -> String {
    let s = time.as_secs();
    if s < 90 { format!("{} seconds", s.max(1)) } else { format!("{} minutes", s.div_ceil(60)) }
}

/// The last bit of a move that was cut off when everything was checked already.
fn finish(ui: &mut Ui, dir: PathBuf, j: Journal) -> Done {
    let mut work = Work { _lock: lock(&dir)?, dir, j, unnoted: None };
    strays();
    ui.busy("Finishing the move");
    open(&work)?;
    let here = work.here();
    if !work.j.was_closed {
        answers(&here, &work, "", 15).map_err(|why| format!("{why}. The old panel again: byp move back"))?;
    }
    clean(&mut work, &here)?;
    work.step(Step::Done)?;
    ui.step(Dot::Good, "Panel", &format!("{} is now {}. The end of the move was still open", work.j.from, work.j.to));
    Ok(json!({"moved": true, "from": work.j.from, "to": work.j.to}))
}

/// Notes for a new try. What an earlier one prepared is used again.
fn begin(plan: &Plan, dir: PathBuf, lock: File) -> Result<Work, String> {
    let before = journal(&dir);
    let new = new_folder(&plan.place, before.as_ref());
    let same = before.as_ref().filter(|j| j.new == new);
    let j = Journal {
        format: 1, panel: plan.place.clone(), from: plan.from.clone(), to: plan.to.clone(), time: now(), step: Step::Preparing, touched: false, live: false, was_closed: false, owner: plan.old.owner(),
        old: format!("{}-1.x", plan.place), prepared: same.and_then(|j| j.prepared.clone()), new, parked: before.as_ref().map(|j| j.parked.clone()).unwrap_or_default(),
        copy: before.as_ref().and_then(|j| j.copy.clone()), edited: before.as_ref().map(|j| j.edited.clone()).unwrap_or_default(), units: Vec::new(), dump: None, facts: None, files: Vec::new(), files_pending: false, later: None, came_from: None, shut: false, loading: false,
        page: plan.page.clone(), compose: plan.compose.clone(), helper: before.and_then(|j| j.helper),
    };
    let mut work = Work { dir, j, _lock: lock, unnoted: None };
    work.save()?;
    #[cfg(feature = "stops")]
    stop_here(Step::Preparing, "");
    Ok(work)
}

/// Ends what a byp that was killed had started and what still goes on without it.
fn strays() {
    let Some(who) = WHO.get().map(|w| format!("{MARK}={w}")) else { return };
    let marked = |p: &site::Process| fs::read(format!("/proc/{}/environ", p.id)).is_ok_and(|b| b.split(|c| *c == 0).any(|v| v == who.as_bytes()));
    for (n, signal) in ["-TERM", "-TERM", "-KILL"].iter().enumerate() {
        let left: Vec<_> = site::processes().into_iter().filter(marked).collect();
        if left.is_empty() {
            return;
        }
        left.iter().for_each(|p| { p.signal(signal); });
        for _ in 0..if n == 2 { 5 } else { 25 } {
            std::thread::sleep(Duration::from_millis(200));
            if !site::processes().iter().any(marked) {
                return;
            }
        }
    }
}

/// Takes away what is only there for the rehearsal.
fn clean(work: &mut Work, old: &Panel) -> Result<(), String> {
    if let Some(copy) = work.j.copy.clone() {
        drop_copy(old, &copy, work.j.compose.as_ref()).map_err(|why| format!("The copy of the database for the rehearsal, {}, could not be deleted: {} Delete it by hand: DROP DATABASE {};", copy.name, ended(&why), copy.name))?;
        work.j.copy = None;
        work.save()?;
    }
    if let Some(helper) = work.j.helper.clone() {
        let gone = docker().args(["rm", "-f", &helper]).output().map_err(|e| e.to_string())?;
        if !gone.status.success() && !String::from_utf8_lossy(&gone.stderr).contains("No such container") {
            return Err(format!("The container {helper}, which byp only needs for the move, could not be deleted. Delete it by hand: docker rm -f {helper}"));
        }
        work.j.helper = None;
        work.save()?;
    }
    Ok(())
}

/// Fills the new folder: the release, its parts, the panel's own .env and files.
fn prepare(work: &mut Work, plan: &Plan, ui: &mut Ui) -> Result<(), String> {
    if plan.compose.is_some() {
        return prepare_docker(work, plan, ui);
    }
    let new = work.j.new.clone();
    let panel = work.new_panel();
    if work.j.prepared.as_ref() != Some(&plan.to) || !Path::new(&new).join("vendor/autoload.php").exists() {
        ui.busy(&format!("Downloading panel {}", plan.to));
        let archive = v1::archive(&plan.to)?;
        work.j.prepared = None;
        work.save()?;
        let (uid, gid) = plan.old.owner().ok_or("The owner of the panel is not known.")?;
        make_folder(Path::new(&new), Path::new(&plan.place), uid, gid).map_err(|e| format!("{new} could not be made: {e}"))?;
        let unpacked = panel.read("umask 022; exec tar -xzf - -C .", &[], &archive, true)?;
        if !unpacked.ok {
            return Err(format!("Panel {} could not be unpacked: {}", plan.to, unpacked.reason()));
        }
        ui.step(Dot::Good, "Download", &format!("panel {} in {new}", plan.to));
        ui.busy("Getting the parts it needs with Composer. This can take a few minutes");
        const COMPOSER: &str = r#"umask 022; h=$(mktemp -d /tmp/byteprint.XXXXXX) || exit 1; export HOME="$h" COMPOSER_HOME="$h" COMPOSER_CACHE_DIR="$h/cache" COMPOSER_MEMORY_LIMIT=-1
composer install --no-dev --prefer-dist --optimize-autoloader --no-interaction --no-progress --no-scripts --no-plugins --no-ansi </dev/null 2>&1; code=$?; rm -rf "$h"; exit $code"#;
        let done = panel.sh(COMPOSER, &[], &[], true)?;
        if !done.ok || !Path::new(&new).join("vendor/autoload.php").exists() {
            let text = done.text();
            let line = text.lines().map(str::trim).rfind(|l| l.contains("rror") || l.contains("requires") || l.contains("could not") || l.contains("Could not")).or_else(|| text.lines().last()).unwrap_or("it gave no reason");
            return Err(format!("Composer could not get the parts of 2.x: {}. Try again with: byp move", plain(line).trim_end_matches('.')));
        }
        work.j.prepared = Some(plan.to.clone());
        work.save()?;
    } else {
        ui.step(Dot::Good, "Download", &format!("panel {} is in {new} already", plan.to));
    }
    movable(&plan.place, &new)?;
    carry(work, plan)?;
    let found = panel.with(safe(None)).artisan(&["package:discover"], true)?;
    if !found.ok {
        return Err(format!("The new panel does not start: {}", found.reason()));
    }
    ui.step(Dot::Good, "Settings", ".env as it is, with the same keys, and your own files");
    Ok(())
}

/// Whether the folder can get another name, asked in a way that never does it: nothing takes the place of a folder with files in it.
/// Some disks only say no when it is tried, and then the panel would be off already.
fn movable(from: &str, full: &str) -> Result<(), String> {
    use std::io::ErrorKind::{AlreadyExists, DirectoryNotEmpty};
    match fs::rename(from, full) {
        Err(e) if matches!(e.kind(), DirectoryNotEmpty | AlreadyExists) => Ok(()),
        Err(e) => Err(format!("{from} cannot get another name on this disk: {e}. Copy the panel into a new folder of the same name first, then byp move again.")),
        Ok(()) => Err(format!("{full} was empty. Try again with: byp move")),
    }
}

fn make_folder(new: &Path, like: &Path, _uid: u32, _gid: u32) -> std::io::Result<()> {
    if !new.is_dir() {
        fs::create_dir(new)?;
    }
    fs::set_permissions(new, fs::metadata(like)?.permissions())?;
    #[cfg(unix)]
    std::os::unix::fs::chown(new, Some(_uid), Some(_gid))?;
    Ok(())
}

/// Copies what belongs to this panel and not to a version: .env, uploads, and files the .env names. Done once more right before the switch.
/// An earlier try that was cut off can have left the new panel closed.
fn carry(work: &Work, plan: &Plan) -> Result<(), String> {
    let new = &work.j.new;
    const KEYS: &str = r#"rm -f "$1/.env" "$1/storage/framework/down" && cp -a .env "$1/.env" && cmp -s .env "$1/.env""#;
    let done = plan.old.run(KEYS, &[new], &[], true, None)?;
    if !done.ok {
        return Err(format!(".env could not be copied: {}", done.reason()));
    }
    const OWN: &str = r#"n=$1; shift; for d in storage/app public/.well-known; do [ ! -d "$d" ] || { mkdir -p "$n/$d" && cp -a "$d/." "$n/$d/"; } || exit 1; done
for f; do [ -e "$n/$f" ] || { mkdir -p "$n/$(dirname "$f")" && cp -a "$f" "$n/$f"; } || exit 1; done"#;
    let mut args = vec![new.as_str()];
    args.extend(plan.seen.inside.iter().map(String::as_str));
    let done = plan.old.sh(OWN, &args, &[], true)?;
    if done.ok { Ok(()) } else { Err(format!("The panel's own files could not be copied: {}", done.reason())) }
}

/// The surroundings of a rehearsal. Nothing in it leads to the mail, the queue, the cache, the nodes or the web.
fn safe(database: Option<&Access>) -> Vec<(String, String)> {
    let nowhere = Access { host: "127.0.0.1".into(), port: "1".into(), ..Access::default() };
    let at = database.unwrap_or(&nowhere);
    let fixed = [
        ("CACHE_DRIVER", "array"), ("CACHE_STORE", "array"), ("SESSION_DRIVER", "array"), ("QUEUE_CONNECTION", "sync"), ("QUEUE_DRIVER", "sync"), ("MAIL_MAILER", "array"), ("MAIL_DRIVER", "array"),
        ("BROADCAST_DRIVER", "null"), ("BROADCAST_CONNECTION", "null"), ("REDIS_HOST", "127.0.0.1"), ("REDIS_PORT", "1"), ("REDIS_SCHEME", "tcp"), ("REDIS_URL", ""), ("APP_ENVIRONMENT_ONLY", "true"), ("APP_MAINTENANCE_DRIVER", "file"),
        ("PTERODACTYL_TELEMETRY_ENABLED", "false"), ("PTERODACTYL_EXTENSIONS_ENABLED", "false"), ("LOG_CHANNEL", "stderr"), ("LOG_STACK", "stderr"), ("DB_URL", ""), ("DATABASE_URL", ""),
        // Guzzle and curl both ask these first, and nobody listens there.
        ("HTTP_PROXY", "http://127.0.0.1:1"), ("HTTPS_PROXY", "http://127.0.0.1:1"), ("http_proxy", "http://127.0.0.1:1"), ("https_proxy", "http://127.0.0.1:1"), ("NO_PROXY", ""), ("no_proxy", ""),
    ];
    let mut all: Vec<(String, String)> = fixed.iter().map(|(n, v)| ((*n).to_string(), (*v).to_string())).collect();
    all.extend(mark());
    all.extend([("DB_HOST", &at.host), ("DB_PORT", &at.port), ("DB_SOCKET", &at.socket), ("DB_DATABASE", &at.database), ("DB_USERNAME", &at.user), ("DB_PASSWORD", &at.password)].map(|(n, v)| (n.to_string(), v.clone())));
    all
}

/// How the panel gets into its database. Kept in memory only.
#[derive(Clone, Default, Deserialize)]
struct Access {
    host: String,
    port: String,
    socket: String,
    database: String,
    user: String,
    password: String,
}

fn access(panel: &Panel) -> Result<Access, String> {
    let code = format!("{DB} echo json_encode(array_map('strval', ['host' => $c['host'] ?? '', 'port' => $c['port'] ?? '', 'socket' => $c['unix_socket'] ?? '', 'database' => $c['database'], 'user' => $c['username'], 'password' => $c['password'] ?? '']));");
    let got = panel.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], &[], true)?;
    serde_json::from_slice(&got.out).map_err(|_| "The way to the panel's database could not be read from its settings.".into())
}

/// Runs statements as the administrator of the database, the way anybody with root on this machine can.
fn as_root(compose: Option<&Compose>, database: &str, sql: &str) -> Result<String, String> {
    const ASK: &str = r#"for b in mariadb mysql; do command -v $b >/dev/null 2>&1 && break; done; [ -z "${MARIADB_ROOT_PASSWORD:-$MYSQL_ROOT_PASSWORD}" ] || export MYSQL_PWD="${MARIADB_ROOT_PASSWORD:-$MYSQL_ROOT_PASSWORD}"; exec $b -u root -N -B"#;
    let mut command = match compose {
        // The service the panel calls its database; the password stays inside that container.
        Some(c) => {
            let id = c.run(None, &["ps", "-q", database])?;
            let id = id.trim().to_string();
            if id.is_empty() || id.contains('\n') {
                return Err("the database is not a service of the same compose file".into());
            }
            let mut d = docker();
            // Counted, for Docker can lose the end of the input.
            d.args(["exec", "-i", &id, "sh", "-c", &format!("head -c {} | {{ {ASK}; }}", sql.len())]);
            d
        }
        None if is_root() => {
            let mut c = std::process::Command::new("sh");
            c.args(["-c", ASK]).env("HOME", "/root").env_remove("MARIADB_ROOT_PASSWORD").env_remove("MYSQL_ROOT_PASSWORD").current_dir("/");
            c
        }
        None => return Err("byp does not run as root".into()),
    };
    let mut child = command.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    child.stdin.take().ok_or("no input")?.write_all(sql.as_bytes()).map_err(|e| e.to_string())?;
    let done = child.wait_with_output().map_err(|e| e.to_string())?;
    if done.status.success() { Ok(String::from_utf8_lossy(&done.stdout).trim().to_string()) } else { Err(v1::why(&String::from_utf8_lossy(&done.stderr))) }
}

/// Statements as the user of the panel. The answer is the first value, if there is one.
fn as_panel(panel: &Panel, sql: &str) -> Result<String, String> {
    let code = format!("{DB} $r = $db()->query(stream_get_contents(STDIN)); echo $r->columnCount() ? $r->fetchColumn() : '';");
    let got = panel.sh("exec php -d display_errors=stderr -r \"$1\"", &[&code], sql.as_bytes(), true)?;
    if got.ok { Ok(got.text().trim().to_string()) } else { Err(v1::why(&got.err)) }
}

/// `pterodactyl@127.0.0.1` as the database wants it in a statement.
fn quoted(user: &str) -> Option<String> {
    let (name, host) = user.rsplit_once('@')?;
    (!user.contains(['\'', '\\', '`']) && !user.chars().any(char::is_control)).then(|| format!("'{name}'@'{host}'"))
}

const SAME: &str = "SELECT CONCAT_WS('|', @@hostname, @@port, @@datadir, VERSION())";

fn copy_name(place: &str) -> String {
    format!("bypcopy{}", &sum(place.as_bytes())[..8])
}

/// An empty database for the rehearsal, made by whoever may: the panel's own user, or the administrator of the database on this machine.
fn make_copy(work: &mut Work, plan: &Plan, at: &Access) -> Result<Copy, String> {
    let name = copy_name(&plan.place);
    let (old, compose) = (&plan.old, work.j.compose.clone());
    let user = plan.seen.database.user.clone();
    let mut copy = Copy { name: name.clone(), by: "given".into(), user: user.clone() };
    let there = |sql: &str| as_panel(old, &format!("{sql} = '{name}'")).map_err(|why| format!("The database could not be asked: {why}"));
    if there("SELECT COUNT(*) FROM information_schema.schemata WHERE schema_name")? != "0" {
        if there("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema")? != "0" {
            return Err(format!("There is a database {name} with something in it that byp has no notes about. If nobody needs it, delete it: DROP DATABASE {name};"));
        }
        work.j.copy = Some(copy.clone());
        work.save()?;
        return Ok(copy);
    }
    let make = as_panel(old, "SELECT CONCAT('CHARACTER SET ', default_character_set_name, ' COLLATE ', default_collation_name) FROM information_schema.schemata WHERE schema_name = DATABASE()").map_err(|why| format!("The database could not be asked: {why}"))?;
    let make = format!("CREATE DATABASE {name} {make}");
    copy.by = "panel".into();
    work.j.copy = Some(copy.clone());
    work.save()?;
    if as_panel(old, &make).is_ok() {
        return Ok(copy);
    }
    let user = quoted(&user).unwrap_or_else(|| "'pterodactyl'@'127.0.0.1'".into());
    let lines = format!("{make};\nGRANT ALL PRIVILEGES ON {name}.* TO {user};");
    // The administrator on this machine is only the right one if it is the same database.
    let same = as_panel(old, SAME).ok();
    if same.is_some() && as_root(compose.as_ref(), &at.host, SAME).ok() == same {
        copy.by = "root".into();
        work.j.copy = Some(copy.clone());
        work.save()?;
        if as_root(compose.as_ref(), &at.host, &lines).is_ok() {
            return Ok(copy);
        }
    }
    work.j.copy = None;
    work.save()?;
    Err(format!("The rehearsal needs a second, empty database, and the panel's user may not make one. Run this as the administrator of the database, then byp move again:\n    {}\nIt is deleted when the move is done", lines.replace('\n', "\n    ")))
}

fn drop_copy(old: &Panel, copy: &Copy, compose: Option<&Compose>) -> Result<(), String> {
    // Whatever stands in the journal, nothing with another name is ever dropped.
    let Some(rest) = copy.name.strip_prefix("bypcopy") else { return Err("that is not a copy byp made".into()) };
    if rest.len() != 8 || !rest.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("that is not a copy byp made".into());
    }
    let sql = format!("DROP DATABASE IF EXISTS {}", copy.name);
    if copy.by == "root" {
        let host = access(old).map(|a| a.host).unwrap_or_default();
        as_root(compose, &host, &sql)?;
        if let Some(user) = quoted(&copy.user) {
            // Gone already when it was cut off between the two.
            let _ = as_root(compose, &host, &format!("REVOKE ALL PRIVILEGES ON {}.* FROM {user}", copy.name));
        }
        return Ok(());
    }
    // Noted before it was made: a user who may not make one may not delete it either.
    if as_panel(old, &format!("SELECT COUNT(*) FROM information_schema.schemata WHERE schema_name = '{}'", copy.name))? == "0" {
        return Ok(());
    }
    as_panel(old, &sql).map(|_| ())
}

/// Writes the panel's database into `to`.
fn dump(panel: &Panel, more: bool, to: &mut dyn Write) -> Result<(), String> {
    let code = format!("{DB} exit($run(['mariadb-dump', 'mysqldump'], ['--single-transaction', '--quick', '--skip-lock-tables', '--no-tablespaces', '--hex-blob', '--default-character-set=utf8mb4'{}]));", if more { ", '--routines'" } else { "" });
    let (ok, err) = panel.pipe("exec php -d display_errors=stderr -r \"$1\"", &[&code], (&mut std::io::empty(), Some(0)), to, (true, panel.owner()), None)?;
    if ok { Ok(()) } else { Err(format!("The database could not be copied: {}", v1::why(&err))) }
}

/// Reads statements into the database `name`, or into the panel's own.
fn load(panel: &Panel, name: Option<&str>, from: &mut (dyn Read + Send)) -> Result<(), String> {
    let code = format!("{DB} exit($run(['mariadb', 'mysql'], ['--default-character-set=utf8mb4'], $argv[1] ?: null));");
    let (ok, err) = panel.pipe("exec php -d display_errors=stderr -r \"$1\" -- \"$2\"", &[&code, name.unwrap_or("")], (from, None), &mut std::io::sink(), (true, panel.owner()), None)?;
    if ok { Ok(()) } else { Err(format!("The copy of the database could not be loaded: {}", v1::why(&err))) }
}

/// Before anything starts on the copy: the addresses in it lead nowhere, and nothing waits to be done.
const TAME: &str = r#"$p = $db(); if ($p->query('SELECT DATABASE()')->fetchColumn() !== $argv[1] || !preg_match('/^bypcopy[0-9a-f]{8}$/D', $argv[1])) { fwrite(STDERR, 'this is not the copy'); exit(7); }
foreach (["UPDATE nodes SET fqdn = '127.0.0.1', scheme = 'http', daemonListen = 1, daemonSFTP = 1", "UPDATE database_hosts SET host = '127.0.0.1', port = 1", 'UPDATE schedules SET is_active = 0', 'DELETE FROM jobs', "DELETE FROM settings WHERE `key` LIKE 'settings::mail:%'"] as $q) $p->exec($q);"#;

/// What the started panel really uses. Asked of the panel itself before it may touch the copy.
const GUARD: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$is = [Illuminate\Support\Facades\DB::select('select database() as d')[0]->d, config('cache.default'), config('queue.default'), config('mail.default'), config('session.driver'), (string) config('database.redis.default.port')];
if ($is !== [$argv[1], 'array', 'sync', 'array', 'array', '1']) { fwrite(STDERR, 'the rehearsal would not be on its own: '.implode(', ', $is)); exit(8); }"#;

/// Asks the new panel for its sign-in page without a web server, and lets it read servers, nodes and users its own way.
const INSIDE: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $kernel = $app->make(Illuminate\Contracts\Http\Kernel::class); $kernel->bootstrap();
$secret = trim((string) stream_get_contents(STDIN)); $with = $secret === '' ? [] : ['laravel_maintenance' => Illuminate\Foundation\Http\MaintenanceModeBypassCookie::create($secret)->getValue()];
$r = $kernel->handle(Illuminate\Http\Request::create(rtrim((string) config('app.url'), '/').'/auth/login', 'GET', [], $with));
$n = strlen(trim((string) $r->getContent())); if ($r->getStatusCode() !== 200 || $n < 200) { fwrite(STDERR, 'the sign-in page answers with '.$r->getStatusCode().(isset($r->exception) ? ': '.$r->exception->getMessage() : '')); exit(1); }
Pterodactyl\Models\Server::query()->with(['node', 'egg', 'user', 'allocation'])->limit(100)->get()->each(fn ($s) => $s->toArray());
Pterodactyl\Models\Node::query()->limit(100)->get()->each(fn ($s) => $s->toArray()); Pterodactyl\Models\User::query()->limit(100)->get()->each(fn ($s) => $s->toArray());
echo 'fine';"#;

fn inside(panel: &Panel, secret: &str) -> Result<(), String> {
    let got = panel.read("exec php -d display_errors=stderr -r \"$1\"", &[INSIDE], secret.as_bytes(), true)?;
    if got.ok && got.text().ends_with("fine") { Ok(()) } else { Err(format!("The new panel does not work: {}", v1::why(&got.err))) }
}

fn migrate(panel: &Panel) -> Result<Duration, String> {
    let begun = Instant::now();
    let done = panel.artisan(&["migrate", "--force"], true)?;
    if !done.ok {
        return Err(format!("The database could not be brought to 2.x: {}", done.reason()));
    }
    // What it says is not enough: every step of the new panel has to be noted in the database.
    let left = panel.sh("exec php -d display_errors=stderr -r \"$1\"", &[&format!("{DB} {LEFT}")], &[], true)?;
    if !left.ok {
        return Err(format!("Whether the database is at 2.x could not be seen: {}", v1::why(&left.err)));
    }
    let left: Vec<String> = left.text().lines().map(plain).filter(|l| !l.is_empty()).collect();
    if left.is_empty() { Ok(begun.elapsed()) } else { Err(format!("The database is not all the way at 2.x, {} left: {}", many(left.len() as u64, "step"), list(&left, 3))) }
}

const LEFT: &str = r#"$files = array_map(fn ($f) => basename($f, '.php'), glob('database/migrations/*.php')); if (!$files) { fwrite(STDERR, 'the new panel has no migrations'); exit(6); }
echo implode("\n", array_diff($files, $db()->query('SELECT migration FROM migrations')->fetchAll(PDO::FETCH_COLUMN)));"#;

/// Moves a copy of the database and starts the new panel on it. Returns how long the parts take that the panel will be off for.
fn rehearse(work: &mut Work, plan: &Plan, ui: &mut Ui) -> Result<Duration, String> {
    work.step(Step::Rehearsing)?;
    let mut at = access(&plan.old)?;
    ui.busy("Copying the database for the rehearsal");
    let copy = make_copy(work, plan, &at)?;
    at.database.clone_from(&copy.name);
    let begun = Instant::now();
    let (mut out, mut into) = std::io::pipe().map_err(|e| e.to_string())?;
    let (dumped, loaded) = std::thread::scope(|scope| {
        let from = scope.spawn(move || dump(&plan.old, false, &mut into));
        let loaded = load(&plan.old, Some(&copy.name), &mut out);
        // With this end closed the copying ends too.
        drop(out);
        (from.join().unwrap_or(Err("The database could not be copied.".into())), loaded)
    });
    loaded.and(dumped)?;
    let copied = begun.elapsed();
    let old = plan.old.with(safe(Some(&at)));
    let new = work.new_panel().with(safe(Some(&at)));
    let tame = old.sh("exec php -d display_errors=stderr -r \"$1\" -- \"$2\"", &[&format!("{DB} {TAME}"), &copy.name], &[], true)?;
    if !tame.ok {
        return Err(format!("The copy could not be made safe for the rehearsal: {}", v1::why(&tame.err)));
    }
    let salt = random();
    let (facts, secrets) = (v1::facts(&old, None)?, v1::secrets(&old, &salt)?);
    ui.busy("Rehearsing on the copy");
    let guard = new.sh("exec php -d display_errors=stderr -r \"$1\" -- \"$2\"", &[GUARD, &copy.name], &[], true)?;
    if !guard.ok {
        return Err(format!("The rehearsal did not begin: {}", v1::why(&guard.err)));
    }
    let moved = migrate(&new)?;
    let unlike = facts.unlike(&v1::facts(&new, Some(&facts))?);
    if !unlike.is_empty() {
        return Err(format!("After the rehearsal not everything was as before: {}", list(&unlike, 5)));
    }
    let unlike = v1::unlike(&secrets, &v1::secrets(&new, &salt)?);
    if !unlike.is_empty() {
        return Err(format!("In the rehearsal the new panel read something differently: {}", unlike.join(", ")));
    }
    inside(&new, "")?;
    clean_copy(work, plan)?;
    ui.step(Dot::Good, "Rehearsal", &format!("went well on a copy: {} tables with {} rows as before, secrets readable, the page opens", facts.tables.len(), facts.rows()));
    // Only the reading of the copy comes again in the switch. Loading it was the larger half.
    Ok(copied / 2 + moved)
}

fn clean_copy(work: &mut Work, plan: &Plan) -> Result<(), String> {
    let helper = work.j.helper.take();
    let done = clean(work, &plan.old);
    work.j.helper = helper;
    work.save()?;
    done
}

fn random() -> String {
    let mut bytes = [0; 24];
    let _ = getrandom::fill(&mut bytes);
    hex(&bytes)
}

/// Maintenance mode without asking the panel, which may not be able to answer. With a secret, whoever has it still gets in.
fn shut(panel: &Panel, secret: Option<&str>) -> Result<(), String> {
    let note = json!({"except": [], "redirect": null, "retry": 30, "refresh": 15, "secret": secret, "status": 503, "template": null}).to_string();
    close_with(panel, note.as_bytes())
}

const DOWN: &str = "storage/framework/down";

fn close_with(panel: &Panel, note: &[u8]) -> Result<(), String> {
    let done = panel.read("mkdir -p storage/framework && umask 027 && cat > \"$1\"", &[DOWN], note, true)?;
    if done.ok { Ok(()) } else { Err(format!("The panel could not be closed: {}", done.reason())) }
}

fn kind(folder: &str) -> u8 {
    let there = |f: &str| Path::new(folder).join(f).is_file();
    if !there("artisan") { 0 } else if there("config/extensions.php") { 2 } else { u8::from(there("config/pterodactyl.php")) }
}

/// The part in which the panel is off. When anything goes wrong, the old panel comes back by itself.
fn switch(work: &mut Work, plan: &Plan, ui: &mut Ui) -> Done {
    let mut off = None;
    match switching(work, plan, ui, &mut off) {
        Ok(gone) => {
            work.step(Step::Done)?;
            if let Err(why) = clean(work, &work.here()) {
                ui.step(Dot::Care, "Left over", &why);
            }
            settled(work, plan, ui, gone)
        }
        Err(why) => {
            ui.step(Dot::Bad, "Switch", "it did not work, so the old panel comes back");
            ui.busy("Bringing the old panel back");
            match bring_back(work, ui) {
                Ok(_) => Err(format!("{} The old panel runs again, as it was.{}", ended(&why), off.map(|t: Instant| format!(" It was off for {}.", span(t.elapsed()))).unwrap_or_default())),
                Err(back) => Err(format!("{} Going back did not work either: {} Try it again: byp move back", ended(&why), ended(&back))),
            }
        }
    }
}

fn settled(work: &Work, plan: &Plan, ui: &mut Ui, gone: Duration) -> Done {
    ui.step(Dot::Good, "Panel", &format!("{} is now {}. It was off for {}", plan.from, plan.to, span(gone)));
    if !plan.tried {
        ui.step(Dot::Care, "Version", &format!("this byp was not tried with {}. Get the newest: byp self-update", plan.to));
    }
    ui.line("");
    let kept = work.dir.join(work.j.dump.as_ref().map_or("", |d| &d.file));
    if work.j.compose.is_none() {
        ui.line(&format!("The old panel is in {}, its database in {}.", work.j.old, kept.display()));
    } else {
        ui.line(&format!("The database as it was is in {}.", kept.display()));
    }
    ui.line(&format!("Byteprint's page, all extensions and the theme Roost come in one step: {}", ui.cmd("byp admin")));
    ui.line("Nests are tags now: look through Admin, Eggs once. Billing systems that ask for nests need their newest version.");
    ui.line(&format!("If something is not right: {}. When all is well: {}", ui.cmd("byp move back"), ui.cmd("byp move away")));
    Ok(json!({"moved": true, "from": plan.from, "to": plan.to, "off_seconds": gone.as_secs(), "old": work.j.old, "copy": kept}))
}

fn switching(work: &mut Work, plan: &Plan, ui: &mut Ui, off: &mut Option<Instant>) -> Result<Duration, String> {
    let docker = work.j.compose.is_some();
    work.j.was_closed = plan.old.closed();
    work.j.units = plan.units.iter().filter(|u| site::told("systemctl", &["is-active", u]).is_ok()).cloned().collect();
    if !docker {
        work.step(Step::Web)?;
        web(work, plan, ui)?;
    }
    work.step(Step::Closing)?;
    ui.busy("Closing the panel");
    let begun = Instant::now();
    *off = Some(begun);
    close(work, plan)?;
    if !docker {
        carry(work, plan)?;
    }
    work.step(Step::Copying)?;
    ui.busy("Making the safety copy");
    let facts = v1::facts(&plan.old, None)?;
    let salt = random();
    let secrets = v1::secrets(&plan.old, &salt)?;
    work.j.dump = Some(keep(work, &plan.old, "1.x")?);
    work.j.facts = Some(facts.clone());
    if docker {
        keep_folders(work, &plan.old)?;
    }
    let secret = random();
    let new = work.new_panel();
    if docker {
        stop_container(work)?;
    } else {
        shut(&new, Some(&secret))?;
    }
    work.step(Step::Migrating)?;
    ui.busy("Moving the database");
    // With the real database, and still without mail, queue and nodes.
    let real = access(&new)?;
    migrate(&new.with(safe(Some(&real))))?;
    let unlike = facts.unlike(&v1::facts(&new, Some(&facts))?);
    if !unlike.is_empty() {
        return Err(format!("Not everything is as before: {}", list(&unlike, 5)));
    }
    let unlike = v1::unlike(&secrets, &v1::secrets(&new, &salt)?);
    if !unlike.is_empty() {
        return Err(format!("The new panel reads something differently: {}", unlike.join(", ")));
    }
    inside(&new.with(safe(Some(&real))), if docker { "" } else { &secret })?;
    // Another byp that finds the new panel must not begin with it before all is settled.
    let _hold: Option<Hold> = if docker { None } else { new.hold()? };
    work.step(Step::Swapping)?;
    ui.busy("Switching");
    swap(work, plan)?;
    work.step(Step::Checking)?;
    ui.busy("Looking whether the new panel answers");
    let here = work.here();
    let _ = here.sh("exec php -d display_errors=0 -r \"$1\"", &[FORGET], &[], true);
    if docker {
        answers(&here, work, "", 90)?;
    } else {
        answers(&here, work, &secret, 6)?;
    }
    work.j.live = true;
    work.step(Step::Opening)?;
    open(work)?;
    if !docker && !work.j.was_closed {
        answers(&here, work, "", 6)?;
    }
    let gone = begun.elapsed();
    ui.step(Dot::Good, "Checked", &format!("{} tables with {} rows as before, secrets readable{}", facts.tables.len(), facts.rows(), if work.j.page.is_some() { ", the page opens" } else { "" }));
    let silent: Vec<String> = v1::nodes(&here).unwrap_or_default().into_iter().filter(|n| n.version.is_none()).map(|n| format!("{} ({})", plain(&n.name), plain(&n.why))).collect();
    if !silent.is_empty() {
        ui.step(Dot::Care, "Nodes", &format!("no answer from {}. Look at Wings on that machine", list(&silent, 5)));
    }
    Ok(gone)
}

/// Both versions keep this under one name, and it is not the same in both.
const FORGET: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php'; $app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap(); try { Illuminate\Support\Facades\Cache::forget('pterodactyl:versioning_data'); } catch (Throwable) {}"#;

/// Waits until the page opens, the way it did before the switch.
fn answers(panel: &Panel, work: &Work, secret: &str, tries: u32) -> Result<(), String> {
    let Some(way) = &work.j.page else { return Ok(()) };
    let mut last = Page::default();
    for n in 0..tries {
        last = page(panel, std::slice::from_ref(way), secret);
        if last.ok {
            return Ok(());
        }
        if n + 1 < tries {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    Err(match last.code {
        0 => "The page does not answer any more".into(),
        200 => "The page opens, but its files do not".into(),
        code => format!("The page answers with error {code}"),
    })
}

/// Puts the part for /assets/ into the files of the web server. It does the old panel no harm, so this happens before anything is off.
fn web(work: &mut Work, plan: &Plan, ui: &mut Ui) -> Result<(), String> {
    let mut kinds: Vec<Kind> = Vec::new();
    for (kind, file, text, found) in &plan.web {
        if let Found::New(new) = found {
            work.edit(file, text, new)?;
            kinds.push(*kind);
        }
    }
    kinds.dedup();
    for kind in kinds {
        if let Err(why) = kind.test().and_then(|()| kind.reload()) {
            work.unedit()?;
            let _ = kind.reload();
            ui.step(Dot::Care, "Web server", &format!("{} does not take the part for /assets/ ({why}), so its files are as before. The panel works without it. To put it in by hand:\n{}", kind.name(), kind.part(&format!("{}/public", plan.place))));
            return Ok(());
        }
        ui.step(Dot::Good, "Web server", &format!("{} has the part for /assets/", kind.name()));
    }
    Ok(())
}

fn close(work: &Work, plan: &Plan) -> Result<(), String> {
    if !work.j.was_closed {
        plan.old.expect(&["down"], true).map_err(|why| format!("The panel could not be closed: {why}"))?;
        if !plan.old.closed() {
            shut(&plan.old, None)?;
        }
    }
    if work.j.compose.is_some() {
        let _ = plan.old.run("cd /; supervisorctl stop queue-worker >/dev/null 2>&1", &[], &[], true, Some((0, 0)));
        return Ok(());
    }
    for unit in &work.j.units {
        site::told("systemctl", &["stop", unit]).map_err(|why| format!("The service {unit} could not be stopped: {why}"))?;
    }
    // A schedule that is just running may end first.
    for _ in 0..60 {
        if !site::processes().iter().any(|p| p.of(&plan.names, "schedule")) {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(())
}

/// Counts and hashes what goes through it, and remembers how it ended.
struct Kept<W: Write> {
    to: W,
    tail: Vec<u8>,
}

impl<W: Write> Write for Kept<W> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let n = self.to.write(bytes)?;
        self.tail.extend_from_slice(&bytes[..n]);
        let far = self.tail.len().saturating_sub(400);
        self.tail.drain(..far);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.to.flush()
    }
}

/// A copy of the database in byp's own folder, readable for nobody else, and checked by reading it once more.
fn keep(work: &Work, panel: &Panel, name: &str) -> Result<Dump, String> {
    let time = now();
    let file = copy_file(name, time);
    let part = work.dir.join(format!("{file}.part"));
    let _ = fs::remove_file(&part);
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let wrong = |e: std::io::Error| format!("The safety copy could not be written: {e}");
    let to = options.open(&part).map_err(wrong)?;
    let done = keep_in(panel, to);
    if done.is_err() {
        // Half a copy is worth nothing, and it may be what filled the disk.
        let _ = fs::remove_file(&part);
    }
    done?;
    let sum = file_sum(&part)?;
    fs::rename(&part, work.dir.join(&file)).map_err(wrong)?;
    settle_folder(&part);
    Ok(Dump { file, sum, time })
}

fn keep_in(panel: &Panel, to: File) -> Result<(), String> {
    let wrong = |e: std::io::Error| format!("The safety copy could not be written: {e}");
    let mut gz = Kept { to: flate2::write::GzEncoder::new(std::io::BufWriter::with_capacity(1 << 20, to), flate2::Compression::fast()), tail: Vec::new() };
    let more = as_panel(panel, "SELECT COUNT(*) FROM information_schema.routines WHERE routine_schema = DATABASE()").map_err(|why| format!("The database does not say what is in it: {why}"))? != "0";
    dump(panel, more, &mut gz).map_err(|why| if why.contains("os error") { format!("The safety copy could not be written: {why}") } else { why })?;
    if !String::from_utf8_lossy(&gz.tail).contains("Dump completed") {
        return Err("The safety copy is not whole: it ended early".into());
    }
    let file_out = gz.to.finish().map_err(wrong)?.into_inner().map_err(|e| wrong(e.into_error()))?;
    file_out.sync_all().map_err(wrong)
}

fn file_sum(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut file, &mut hash).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    Ok(hex(&hash.finalize()))
}

/// The new panel takes the place of the old one.
fn swap(work: &mut Work, plan: &Plan) -> Result<(), String> {
    if work.j.compose.is_some() {
        return swap_docker(work, plan);
    }
    let j = &work.j;
    for (from, to) in [(&j.panel, &j.old), (&j.new, &j.panel)] {
        fs::rename(from, to).map_err(|e| format!("{from} could not get the name {to}: {e}"))?;
    }
    settle_folder(Path::new(&j.panel));
    fresh(work, &plan.names);
    Ok(())
}

/// PHP, the web server and workers that nobody stopped have the old files in memory.
fn fresh(work: &Work, names: &[String]) {
    if site::there("restorecon") {
        let _ = site::told("restorecon", &["-R", &work.j.panel]);
    }
    site::refresh_php();
    let running = site::processes();
    if running.iter().any(|p| matches!(p.name.as_str(), "apache2" | "httpd")) {
        let _ = Kind::Apache.reload();
    }
    let mut names = names.to_vec();
    names.extend([work.j.old.clone(), work.j.new.clone()]);
    running.iter().filter(|p| p.of(&names, "queue:")).for_each(|p| { p.signal("-TERM"); });
}

fn open(work: &Work) -> Result<(), String> {
    let here = work.here();
    if work.j.was_closed {
        // The note of whoever closed it can hold a secret of his own way in.
        let note = fs::read(Path::new(&work.j.old).join(DOWN)).ok().filter(|_| kind(&work.j.panel) == 2);
        match note {
            Some(note) => close_with(&here, &note)?,
            None if !here.closed() || kind(&work.j.panel) == 2 => shut(&here, None)?,
            None => {}
        }
    } else {
        here.expect(&["up"], true).or_else(|_| here.sh("rm -f storage/framework/down", &[], &[], true).map(|_| ()))?;
        if here.closed() {
            return Err("The panel could not be opened again".into());
        }
    }
    // Not start: a worker that was just told to end can still count as running, and then nobody would start it again.
    for unit in &work.j.units {
        site::told("systemctl", &["restart", unit]).map_err(|why| format!("The service {unit} does not start: {why}"))?;
    }
    Ok(())
}

/// The old panel again, from wherever it stopped. Looks at what is really there, so it can be run as often as needed.
fn bring_back(work: &mut Work, ui: &mut Ui) -> Result<Value, String> {
    // Before anything is moved: is there something to go back to?
    if work.j.touched {
        let dump = work.j.dump.as_ref().ok_or("The notes name no safety copy of the database.")?;
        if file_sum(&work.dir.join(&dump.file))? != dump.sum {
            return Err(format!("The safety copy {} is not as byp wrote it, so nothing was changed.", work.dir.join(&dump.file).display()));
        }
    }
    let docker = work.j.compose.is_some();
    if docker && work.j.touched && work.j.files.is_empty() {
        return Err("The notes name no copy of the panel's own files, so nothing was changed.".into());
    }
    if work.j.files_pending {
        for one in &work.j.files {
            kept(work, &one.file).map_err(|why| format!("{why}, so nothing was changed."))?;
        }
    }
    if !docker && kind(&work.j.panel) != 1 && kind(&work.j.old) != 1 {
        return Err(format!("The old panel is neither in {} nor in {}. Nothing was changed.", work.j.panel, work.j.old));
    }
    // With the database as it was, what is written down so far is enough to go back as often as needed. A full disk must not keep the panel closed.
    work.unnoted = (!work.j.touched && !work.j.live && !work.j.files_pending).then_some(false);
    // Until the old database goes in, 2.x is whole, and a copy from an earlier try may miss what people did since: also when 2.x is closed or
    // stopped by now, for it may have been open in between. So it is never believed, and a new one is made.
    let past = if work.j.loading { None } else { work.j.later.take() };
    let used = work.j.live && !work.j.loading && work.j.later.is_none();
    if used {
        // The copy of an earlier try goes first and leaves its room.
        room_for_later(work, past.as_ref().and_then(|d| fs::metadata(work.dir.join(&d.file)).ok()).map_or(0, |m| m.len()))?;
    }
    if work.j.step != Step::Returning {
        work.j.came_from = Some(work.j.step);
    }
    let before = work.j.clone();
    work.step(Step::Returning)?;
    if let Some(past) = past {
        let _ = fs::remove_file(work.dir.join(past.file));
    }
    let old = match if docker { back_docker(work, ui) } else { back_folder(work, ui) } {
        Err(why) if used && (docker || kind(&work.j.panel) == 2) => return Err(stay_new(work, before, &why)),
        done => done?,
    };
    if work.j.touched {
        // Whatever kept the new panel from answering: what people did in it is copied before the old database goes over it.
        keep_later(work, &old, ui)?;
        ui.busy("Putting the database back");
        work.j.loading = true;
        work.save()?;
        let dump = work.j.dump.clone().ok_or("The notes name no safety copy of the database.")?;
        let file = File::open(work.dir.join(&dump.file)).map_err(|e| e.to_string())?;
        load(&old, None, &mut flate2::read::GzDecoder::new(std::io::BufReader::new(file)))?;
        let facts = work.j.facts.clone().ok_or("The notes do not say what was in the database.")?;
        drop_newer(&old, &facts.names)?;
        let unlike = facts.unlike(&v1::facts(&old, Some(&facts))?);
        if !unlike.is_empty() {
            return Err(format!("The database is back, but not as it was: {}", list(&unlike, 5)));
        }
        cut("back-database");
        // A container of 2.x that is still there would move the database again when Docker starts it, so up_docker notes this.
        if !docker {
            work.j.touched = false;
            work.save()?;
        }
        ui.step(Dot::Good, "Database", &format!("as it was on {}: {} tables with {} rows", when(dump.time), facts.tables.len(), facts.rows()));
    }
    let left = if docker { up_docker(work)? } else {
        let left = work.unedit()?;
        for (_, kind) in [("nginx", Kind::Nginx), ("apache2", Kind::Apache), ("httpd", Kind::Apache), ("caddy", Kind::Caddy)].iter().filter(|(n, _)| site::processes().iter().any(|p| p.name == *n)) {
            if let Err(why) = kind.test().and_then(|()| kind.reload()) {
                ui.step(Dot::Care, "Web server", &format!("{} did not read its files again: {why}", kind.name()));
            }
        }
        fresh(work, std::slice::from_ref(&work.j.panel));
        open(work)?;
        left
    };
    for file in &left {
        ui.step(Dot::Care, "File", &format!("{file} was changed since, so byp left it alone. It works with both panels"));
    }
    let here = work.here();
    let _ = here.sh("exec php -d display_errors=0 -r \"$1\"", &[FORGET], &[], true);
    if !work.j.was_closed {
        answers(&here, work, "", if docker { 90 } else { 8 })?;
    }
    clean(work, &here)?;
    work.j.live = false;
    work.step(Step::Returned)?;
    if work.unnoted == Some(true) {
        ui.step(Dot::Care, "Room", &format!("byp could not write down that the old panel is back. Make room for {}, then once more: byp move back", work.dir.display()));
    }
    Ok(json!({"back": true, "version": work.j.from}))
}

/// What the copy of 2.x can need: what the one of 1.x took and half as much again, or more when the database has grown since.
fn copy_needs(first: u64, now: u64) -> u64 {
    (first + first / 2).max(now / 8) + (16 << 20)
}

/// Looked at while people still use 2.x, so that it is not closed for a way back that cannot be gone.
fn room_for_later(work: &Work, freed: u64) -> Result<(), String> {
    let first = work.j.dump.as_ref().and_then(|d| fs::metadata(work.dir.join(&d.file)).ok()).map_or(0, |m| m.len());
    let now = as_panel(&work.here(), "SELECT COALESCE(SUM(data_length + index_length), 0) FROM information_schema.tables WHERE table_schema = DATABASE()").ok().and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let need = copy_needs(first, now);
    match free(&work.dir) {
        Some((disk, there)) if there + freed < need => Err(format!("The copy of what is in the new panel now can need {}, and {disk} has {} free. {} Make room for {} first.", size(need), size(there), if work.j.cut_off() { "Nothing was changed." } else { "The new panel was not closed and nothing was changed." }, work.dir.display())),
        _ => Ok(()),
    }
}

/// Closes 2.x for the way back. One that its owner has closed stays as he left it.
fn shut_new(work: &mut Work, now: &Panel) -> Result<(), String> {
    if work.j.shut || !now.closed() {
        work.j.shut = true;
        work.save()?;
        shut(now, None)?;
    }
    Ok(())
}

/// The way back stopped before the old database went in, so 2.x is whole: people go on with it instead of looking at a closed panel.
fn stay_new(work: &mut Work, before: Journal, why: &str) -> String {
    let now = std::mem::replace(&mut work.j, before);
    let shut = now.shut;
    if let Some(helper) = now.helper.as_ref().filter(|h| work.j.helper.as_ref() != Some(*h)) {
        let _ = docker().args(["rm", "-f", helper]).output();
    }
    (work.j.units, work.j.shut, work.j.step) = (now.units, false, work.j.came_from.take().unwrap_or(Step::Done));
    // What people do from now on is not in the copy that was just made. So it goes first, which makes room too, then the notes about it, and only
    // then the panel opens. The next way back makes a copy of its own.
    let copy = now.later.map(|d| work.dir.join(d.file)).filter(|c| fs::symlink_metadata(c).is_ok());
    let left = copy.filter(|c| fs::remove_file(c).is_err());
    settle_folder(&work.dir.join("journal.json"));
    let saved = work.save().is_ok();
    if let Some(copy) = left.filter(|_| !saved) {
        return format!("{} The new panel is whole and stays closed, because byp can write nothing in {} any more, and the copy {} would then look newer than it is.", ended(why), work.dir.display(), copy.display());
    }
    let open = open_new(work, shut);
    still::closed(None);
    let noted = if saved { "" } else { " byp could not write that down, so until the next way back it still says that a move was cut off." };
    match open {
        Ok(()) => format!("{} The old database was not put back, so the new panel {} and has everything it had.{noted}", ended(why), if shut { "is open again" } else { "stays closed, as you had left it," }),
        Err(also) => format!("{} The new panel is whole, and could not be opened again: {}{noted}", ended(why), ended(&also)),
    }
}

fn open_new(work: &Work, shut: bool) -> Result<(), String> {
    let here = work.here();
    if let Some(compose) = &work.j.compose && !here.sh("exec test -f artisan", &[], &[], true).is_ok_and(|o| o.ok) {
        start(compose)?;
        until_there(&here);
    }
    if shut {
        let _ = here.expect(&["up"], true);
        if here.closed() {
            here.sh("rm -f \"$1\"", &[DOWN], &[], true)?;
        }
    }
    for unit in &work.j.units {
        site::told("systemctl", &["restart", unit]).map_err(|why| format!("The service {unit} does not start: {why}"))?;
    }
    if here.closed() { if shut { Err("its note of maintenance does not go away".into()) } else { Ok(()) } } else { answers(&here, work, "", if work.j.compose.is_some() { 90 } else { 8 }) }
}

/// Names first, database later: the old panel does that itself, and it lies closed at its place by then.
fn back_folder(work: &mut Work, ui: &mut Ui) -> Result<Panel, String> {
    let j = work.j.clone();
    if kind(&j.panel) == 2 {
        let now = work.here();
        shut_new(work, &now)?;
        for unit in site::workers(std::slice::from_ref(&j.panel)) {
            if site::told("systemctl", &["is-active", &unit]).is_ok() {
                let _ = site::told("systemctl", &["stop", &unit]);
                if !work.j.units.contains(&unit) {
                    work.j.units.push(unit);
                }
            }
        }
        work.save()?;
        keep_later(work, &now, ui)?;
        // One that people used keeps its name for good; one that never opened is used again for the next try.
        let to = if j.live { (1..).map(|n| format!("{}-2.x{}", j.panel, if n == 1 { String::new() } else { format!("-{n}") })).find(|f| !Path::new(f).exists()).unwrap_or_default() } else { j.new.clone() };
        if j.live {
            work.j.parked.push(to.clone());
            work.j.new = to.clone();
            work.save()?;
        }
        fs::rename(&j.panel, &to).map_err(|e| format!("{} could not get the name {to}: {e}.", j.panel))?;
        ui.step(Dot::Good, "Folder", &format!("the new panel is in {to}"));
    }
    if kind(&j.panel) == 0 {
        fs::rename(&j.old, &j.panel).map_err(|e| format!("{} could not get the name {}: {e}.", j.old, j.panel))?;
        settle_folder(Path::new(&j.panel));
        fresh(work, std::slice::from_ref(&j.panel));
    }
    Ok(work.here())
}

/// What people did in 2.x is not in the old copy. It is kept once, before the first half of a way back could spoil it.
fn keep_later(work: &mut Work, now: &Panel, ui: &mut Ui) -> Result<(), String> {
    if !work.j.live || work.j.loading || whole(work) {
        return Ok(());
    }
    ui.busy("Keeping a copy of what is there now");
    let later = keep(work, now, "2.x")?;
    ui.step(Dot::Good, "Copy", &format!("the database of 2.x is in {}", work.dir.join(&later.file).display()));
    work.j.later = Some(later);
    work.save()?;
    cut("back-copied");
    Ok(())
}

/// Whether the copy of 2.x is there, and is the one the notes speak of: its time is in its name.
fn whole(work: &Work) -> bool {
    work.j.later.as_ref().is_some_and(|d| d.file == copy_file("2.x", d.time) && file_sum(&work.dir.join(&d.file)).is_ok_and(|s| s == d.sum))
}

fn copy_file(name: &str, time: u64) -> String {
    format!("database-{name}-{time}.sql.gz")
}

/// Whether people can use 2.x at its place.
fn in_use(here: &Panel) -> bool {
    here.sh("[ -f config/extensions.php ] && [ ! -e \"$1\" ]", &[DOWN], &[], true).is_ok_and(|o| o.ok)
}

/// Takes out what 2.x added to the database: everything the safety copy does not know.
fn drop_newer(panel: &Panel, names: &[String]) -> Result<(), String> {
    const DROP: &str = r#"$keep = json_decode((string) stream_get_contents(STDIN), true); if (!is_array($keep) || count($keep) < 10) { fwrite(STDERR, 'the list of tables is not whole'); exit(5); }
$p = $db(); $p->exec('SET FOREIGN_KEY_CHECKS = 0'); foreach ($p->query('SELECT table_name, table_type FROM information_schema.tables WHERE table_schema = DATABASE()')->fetchAll(PDO::FETCH_NUM) as [$t, $type]) if (!in_array($t, $keep, true)) $p->exec(($type === 'VIEW' ? 'DROP VIEW ' : 'DROP TABLE ').'`'.str_replace('`', '``', $t).'`');"#;
    let done = panel.sh("exec php -d display_errors=stderr -r \"$1\"", &[&format!("{DB} {DROP}")], &serde_json::to_vec(names).map_err(|e| e.to_string())?, true)?;
    if done.ok { Ok(()) } else { Err(format!("Newer tables could not be cleared: {}", v1::why(&done.err))) }
}

fn back(ui: &mut Ui, place: Option<&str>, wish: &Wish) -> Done {
    let (dir, j) = meant(place)?;
    match j.step {
        Step::Returned => return Err(format!("The old panel is back already. The new one that was tried: {}", if j.compose.is_some() { "only its database copy is left" } else { &j.new })),
        Step::Preparing | Step::Rehearsing | Step::Ready => {
            let mut work = Work { _lock: lock(&dir)?, dir, j, unnoted: None };
            strays();
            let here = work.here();
            clean(&mut work, &here)?;
            ui.step(Dot::Good, "Panel", "the old one was never touched. What was made for the rehearsal is gone");
            return Ok(json!({"back": false, "touched": false}));
        }
        _ => {}
    }
    if wish.look {
        ui.line(&format!("Would bring back panel {} as it was on {}. Nothing was changed.", j.from, when(j.dump.as_ref().map_or(j.time, |d| d.time))));
        return Ok(json!({"changed": false}));
    }
    let lock = lock(&dir)?;
    let mut work = Work { dir, j: j.clone(), _lock: lock, unnoted: None };
    // On the way back already means that somebody agreed, unless people went on with the new one since.
    if j.live && (j.step != Step::Returning || in_use(&work.here())) {
        ui.line(&format!("This brings back panel {} as it was on {}. What people did since then is not in it: new servers, users, passwords and settings.", j.from, when(j.dump.as_ref().map_or(j.time, |d| d.time))));
        ui.line("The new panel and a copy of its database are kept. Files of game servers are not touched. A server made since then stays on its node, without a panel that knows it.");
        if !wish.yes && !ui.ask("Go back to the old panel?") {
            return Err("Nothing was changed. To agree without a question, add --yes.".into());
        }
    }
    strays();
    // Another byp may be busy in the new panel.
    let here = work.here();
    let hold = if work.j.compose.is_none() && kind(&work.j.panel) == 2 { Some(here.hold()?.ok_or(format!("{BUSY} Nothing was done. Try again when it is ready."))?) } else { None };
    let begun = Instant::now();
    let done = bring_back(&mut work, ui).map_err(|why| {
        let whole = work.j.dump.as_ref().filter(|d| file_sum(&work.dir.join(&d.file)).is_ok_and(|s| s == d.sum));
        let kept = whole.map(|d| format!(" The database as it was is still in {}.", work.dir.join(&d.file).display())).unwrap_or_default();
        format!("{}{kept} Run it again when that is solved: byp move back", ended(&why))
    })?;
    drop(hold);
    set_aside(&work.dir);
    ui.step(Dot::Good, "Panel", &format!("{} runs again{}. That took {}", work.j.from, if work.j.was_closed { ", closed as you had left it" } else { "" }, span(begun.elapsed())));
    if work.j.later.is_some() || work.j.compose.is_none() {
        ui.line(&format!("To delete what is left of the new one: {}", ui.cmd("byp move away")));
    }
    Ok(done)
}

/// byp's notes about the extensions of 2.x do not fit the next one.
fn set_aside(dir: &Path) {
    let above = dir.parent().unwrap_or(dir);
    for name in ["points", "memory.json", "fits.json"] {
        if above.join(name).exists() {
            let _ = fs::rename(above.join(name), dir.join(format!("{name}-{}", now())));
        }
    }
}

fn away(ui: &mut Ui, place: Option<&str>, wish: &Wish) -> Done {
    let (dir, j) = meant(place).map_err(|why| if why.contains("nothing to go back") { "byp has not moved a panel here, so there is nothing to delete.".to_string() } else { why })?;
    if j.cut_off() {
        return Err(j.words(&dir));
    }
    let done = j.step == Step::Done;
    let mut folders = j.parked.clone();
    if j.compose.is_none() {
        folders.push(if done { j.old.clone() } else { j.new.clone() });
    }
    folders.sort();
    folders.dedup();
    folders.retain(|f| Path::new(f).is_dir());
    // Only a panel of the kind it has to be, beside the one people use, and nothing that has another disk in it.
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    for folder in &folders {
        // The new one may be there only in part.
        let right = if *folder == j.old { kind(folder) == 1 } else { kind(folder) != 1 };
        if !folder.starts_with(&format!("{}-", j.panel)) || !right {
            return Err(format!("{folder} is not the panel byp put there, so nothing was deleted. Look at it yourself."));
        }
        if mounts.lines().filter_map(|l| l.split_whitespace().nth(1)).any(|m| m == folder || m.starts_with(&format!("{folder}/"))) {
            return Err(format!("Another disk is mounted in {folder}, so nothing was deleted. Take it out first."));
        }
    }
    let copies: Vec<PathBuf> = fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n != "journal.json")).collect();
    for folder in &folders {
        ui.step(Dot::Care, "Folder", folder);
    }
    for copy in copies.iter().filter(|c| c.extension().is_some_and(|e| e == "gz")) {
        ui.step(Dot::Care, "Copy", &copy.display().to_string());
    }
    let points: usize = copies.iter().filter(|c| c.file_name().is_some_and(|n| n.to_string_lossy().starts_with("points-"))).filter_map(|c| fs::read_dir(c).ok()).map(Iterator::count).sum();
    if points > 0 {
        ui.step(Dot::Care, "Points", &format!("{} of byp from the 2.x that was tried, with the extensions in them", crate::ops::count(points, "restore point")));
    }
    if wish.look {
        ui.line("byp move away would delete these. Nothing was deleted.");
        return Ok(json!({"deleted": false}));
    }
    if !ui.can_ask() {
        return Err("Nothing was deleted. This asks for a whole sentence in a terminal, and --yes does not answer it.".into());
    }
    ui.line(if done { "After this there is no way back to the old panel." } else { "After this the new panel that was tried is gone, with its database copy and the safety copies." });
    let words = if done { "delete the old panel" } else { "delete the new panel" };
    if menu::ask(ui, &format!("To delete these for good, type: {words}")).is_none_or(|said| said.to_lowercase() != words) {
        return Err("Nothing was deleted.".into());
    }
    let lock = lock(&dir)?;
    let mut work = Work { dir: dir.clone(), j, _lock: lock, unnoted: None };
    strays();
    let here = work.here();
    clean(&mut work, &here)?;
    for folder in &folders {
        fs::remove_dir_all(folder).map_err(|e| format!("{folder} could not be deleted: {e}."))?;
    }
    fs::remove_dir_all(&dir).map_err(|e| format!("{} could not be deleted: {e}.", dir.display()))?;
    ui.step(Dot::Good, "Deleted", "what the move had left over. Your panel was not touched");
    Ok(json!({"deleted": true}))
}

/// Gets the image and a container from it that does nothing but wait for byp's commands. It has the volumes and settings of the panel.
fn prepare_docker(work: &mut Work, plan: &Plan, ui: &mut Ui) -> Result<(), String> {
    let image = format!("{IMAGE}:v{}", plan.to);
    ui.busy(&format!("Getting {image}"));
    let there = docker().args(["image", "inspect", &image]).output().is_ok_and(|o| o.status.success());
    if !there {
        site::say("docker", &["pull", "-q", &image]).map_err(|why| format!("{image} could not be downloaded: {why}"))?;
    }
    ui.step(Dot::Good, "Download", &image);
    helper(work, &image)
}

fn helper(work: &mut Work, image: &str) -> Result<(), String> {
    let compose = work.j.compose.clone().ok_or("This panel is not in Docker.")?;
    let more = work.dir.join("helper.yml");
    let text = json!({"services": {&compose.service: {"image": image, "restart": "no"}}}).to_string();
    store::write(&more, text.as_bytes()).map_err(|e| format!("{} cannot be written: {e}", more.display()))?;
    let name = format!("byteprint-move-{}", &sum(work.j.panel.as_bytes())[..8]);
    let _ = docker().args(["rm", "-f", &name]).output();
    work.j.helper = Some(name.clone());
    work.save()?;
    compose.run(Some(&more.display().to_string()), &["run", "-d", "--no-deps", "-T", "--name", &name, "--entrypoint", "sleep", &compose.service, "86400"]).map_err(|why| format!("A container for the rehearsal does not start: {why}"))?;
    let panel = Panel::at(Place::Docker(name), None, None);
    let ready = panel.run("ln -sfn /app/var/.env /app/.env && [ -s /app/.env ] && stat -Lc '%u %g' storage", &[], &[], true, Some((0, 0)))?;
    let mut ids = ready.text().split_whitespace().filter_map(|n| n.parse().ok()).collect::<Vec<u32>>().into_iter();
    work.j.owner = ids.next().zip(ids.next());
    if !ready.ok || work.j.owner.is_none() {
        return Err("The key of the panel is not in /app/var/.env, so the new container would not have it.".into());
    }
    work.save()
}

const SETTINGS: &str = "settings-1.x.tar.gz";
const UPLOADS: &str = "uploads-1.x.tar.gz";

/// What 2.x changes on the volumes when it starts, and the uploads that lie only in the container and would be gone with it.
fn keep_folders(work: &mut Work, old: &Panel) -> Result<(), String> {
    let mounts = old.mounts().ok_or("Docker does not say which folders the panel has.")?.0;
    let mut sets = vec![(SETTINGS, "app/var etc/nginx/http.d".to_string())];
    if only_inside(&mounts) {
        // A folder of its own in there stays where it is, and what is in it by then is newer.
        let apart = mounts.iter().map(|m| m.target.trim_matches('/')).filter(|m| m.starts_with("app/storage/app/")).map(|m| format!("--exclude='{}' ", m.replace('\'', ""))).collect::<String>();
        sets.push((UPLOADS, format!("{apart}app/storage/app")));
    }
    let mut files = Vec::new();
    for (file, what) in sets {
        let got = old.run(&format!("exec tar -czf - -C / {what}"), &[], &[], true, Some((0, 0)))?;
        if !got.ok {
            return Err(format!("The panel's own files could not be copied: {}", got.reason()));
        }
        if listed(flate2::read::GzDecoder::new(got.out.as_slice()))?.is_empty() {
            return Err("The panel's own files could not be copied: the copy is empty".into());
        }
        let path = work.dir.join(file);
        store::write(&path, &got.out).map_err(|e| format!("The panel's own files could not be copied: {e}"))?;
        settle_folder(&path);
        files.push(Dump { file: file.into(), sum: sum(&got.out), time: now() });
    }
    (work.j.files, work.j.files_pending) = (files, true);
    Ok(())
}

fn only_inside(mounts: &[Mount]) -> bool {
    unmounted(mounts).iter().any(|(target, _)| *target == "/app/storage/app")
}

/// One of those copies, if it is as byp wrote it.
fn kept(work: &Work, name: &str) -> Result<Vec<u8>, String> {
    let path = work.dir.join(name);
    let one = work.j.files.iter().find(|f| f.file == name).ok_or_else(|| format!("The notes do not name the copy {}", path.display()))?;
    let bytes = fs::read(&path).map_err(|e| format!("The copy of the panel's own files, {}, cannot be read: {e}", path.display()))?;
    if sum(&bytes) == one.sum { Ok(bytes) } else { Err(format!("The copy of the panel's own files, {}, is not as byp wrote it", path.display())) }
}

/// What makes a file the same: kind, owner, group, rights, where a link leads, and what is in it.
type Item = (u8, u64, u64, u32, String, String);

fn listed(tar: impl Read) -> Result<BTreeMap<String, Item>, String> {
    let broken = |e: std::io::Error| format!("The panel's own files cannot be read: {e}");
    let mut all = BTreeMap::new();
    for entry in tar::Archive::new(tar).entries().map_err(broken)? {
        let mut entry = entry.map_err(broken)?;
        let path = String::from_utf8_lossy(&entry.path_bytes()).trim_start_matches("./").trim_matches('/').to_string();
        let link = entry.link_name_bytes().map(|l| String::from_utf8_lossy(&l).into_owned()).unwrap_or_default();
        let head = entry.header();
        let about = (head.entry_type().as_byte(), head.uid().map_err(broken)?, head.gid().map_err(broken)?, head.mode().map_err(broken)? & 0o7777);
        let mut hash = Sha256::new();
        std::io::copy(&mut entry, &mut hash).map_err(broken)?;
        all.insert(path, (about.0, about.1, about.2, about.3, link, hex(&hash.finalize())));
    }
    Ok(all)
}

/// The first file of a copy that is not there as it was. The names in the copy begin with `above`, the others do not.
fn missing(copy: &BTreeMap<String, Item>, there: &BTreeMap<String, Item>, above: &str) -> Option<String> {
    copy.iter().filter_map(|(path, item)| Some((path.strip_prefix(above)?, item))).find(|(path, item)| there.get(*path) != Some(*item)).map(|(path, _)| plain(path))
}

/// Puts the uploads into a container, which need not run, and reads them there again.
fn put_uploads(work: &Work, container: &str) -> Result<(), String> {
    let bytes = kept(work, UPLOADS)?;
    let wrong = |why: String| format!("The panel's own files could not be put into its container: {why}");
    let mut child = docker().args(["cp", "-", &format!("{container}:/")]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| wrong(e.to_string()))?;
    // When Docker stops reading, its own words say why.
    let _ = child.stdin.take().map(|mut to| to.write_all(&bytes));
    let done = child.wait_with_output().map_err(|e| wrong(e.to_string()))?;
    if !done.status.success() {
        return Err(wrong(plain(String::from_utf8_lossy(&done.stderr).trim())));
    }
    let got = docker().args(["cp", &format!("{container}:/app/storage/app"), "-"]).output().map_err(|e| wrong(e.to_string()))?;
    if !got.status.success() {
        return Err(wrong(plain(String::from_utf8_lossy(&got.stderr).trim())));
    }
    match missing(&listed(flate2::read::GzDecoder::new(bytes.as_slice()))?, &listed(got.stdout.as_slice())?, "app/storage/") {
        Some(file) => Err(wrong(format!("{file} is not there as it was"))),
        None => Ok(()),
    }
}

fn stop_container(work: &Work) -> Result<(), String> {
    let compose = work.j.compose.as_ref().ok_or("This panel is not in Docker.")?;
    compose.run(None, &["stop", &compose.service]).map(|_| ()).map_err(|why| format!("The container of the panel could not be stopped: {why}"))
}

/// nginx keeps its settings from 1.x on their volume, and 2.x only adds a part to them that sends every file uncompressed: three times
/// as much for a first visit. So they get the part 2.x brings for a new panel. The old ones are in the copy that the way back puts back.
fn compress(work: &Work) -> Result<(), String> {
    const CONF: &str = "/etc/nginx/http.d/panel.conf";
    let panel = work.new_panel();
    let read = |file: &str| panel.run("[ ! -f \"$1\" ] || exec cat \"$1\"", &[file], &[], true, Some((0, 0))).map(|o| o.text());
    let Some(part) = site::assets_part(&read("/app/.github/docker/default.conf")?) else { return Ok(()) };
    let Found::New(new) = site::nginx(&read(CONF)?, &["/app/public".into()], &part) else { return Ok(()) };
    // Tried first, with the old ones beside it: with settings nginx does not read, the container would not start.
    let done = panel.run("cat > \"$1.new\" && cp -p \"$1\" \"$1.was\" && cat \"$1.new\" > \"$1\" || exit 1; rm -f \"$1.new\"
if said=$(nginx -t 2>&1); then rm -f \"$1.was\"; else cat \"$1.was\" > \"$1\"; rm -f \"$1.was\"; echo \"$said\" | grep -m1 emerg >&2; exit 1; fi", &[CONF], new.as_bytes(), true, Some((0, 0)))?;
    if done.ok { Ok(()) } else { Err(done.reason()) }
}

/// Writes the new image into the compose file, and folders for what 2.x keeps beside the database.
fn swap_docker(work: &mut Work, plan: &Plan) -> Result<(), String> {
    let compose = work.j.compose.clone().ok_or("This panel is not in Docker.")?;
    let (file, text) = compose.place()?;
    let new = with_image(&text, &compose.service, &format!("{IMAGE}:v{}", plan.to)).ok_or("The image could not be changed in the compose file.")?;
    let mounts = Panel::at(Place::Docker(compose.container.clone()), None, None).mounts().ok_or("Docker does not say which folders the panel has.")?.0;
    // Only beside folders that are there already. Named volumes are somebody's own order.
    let more: Vec<(String, String)> = if mounts.iter().any(|m| m.kind == "bind" && m.target.trim_end_matches('/') == "/app/var") { unmounted(&mounts).into_iter().map(|(to, from)| (from.replace('\\', "/"), to.to_string())).collect() } else { Vec::new() };
    // The panel works without it, and byp doctor says so then.
    let _ = compress(work);
    let both = if more.is_empty() { None } else { with_volumes(&new, &compose.service, &more) };
    work.edit(Path::new(&file), &text, both.as_ref().unwrap_or(&new))?;
    if both.is_some() && compose.run(None, &["config", "-q"]).is_err() {
        work.unedit()?;
        work.edit(Path::new(&file), &text, &new)?;
    }
    compose.run(None, &["config", "-q"]).map_err(|why| format!("The compose file is not right any more: {why}"))?;
    start(&compose)?;
    if work.j.files.iter().any(|f| f.file == UPLOADS) { put_uploads(work, &compose.container) } else { Ok(()) }
}

fn start(compose: &Compose) -> Result<(), String> {
    compose.run(None, &["up", "-d", "--no-deps", &compose.service]).map(|_| ()).map_err(|why| format!("The container of the panel does not start: {why}"))
}

/// Stops whatever runs as the panel and gives back a container that can reach the database.
fn back_docker(work: &mut Work, ui: &mut Ui) -> Result<Panel, String> {
    if work.j.live {
        let now = work.here();
        if now.sh("[ -f config/extensions.php ]", &[], &[], true).is_ok_and(|o| o.ok) {
            shut_new(work, &now)?;
            keep_later(work, &now, ui)?;
        }
    }
    if work.j.touched || work.j.files_pending {
        stop_container(work)?;
        // A load that a killed byp left behind ends with its container.
        helper(work, &format!("{IMAGE}:v{}", work.j.to))?;
        return Ok(work.new_panel());
    }
    Ok(work.here())
}

/// The compose file and the settings of nginx as they were, and the old image under the name it had.
fn up_docker(work: &mut Work) -> Result<Vec<String>, String> {
    let compose = work.j.compose.clone().ok_or("This panel is not in Docker.")?;
    if work.j.files_pending {
        let bytes = kept(work, SETTINGS)?;
        let panel = work.new_panel();
        let done = panel.run("d=/etc/nginx/http.d; find \"$d\" -mindepth 1 -maxdepth 1 -type f -exec rm -f {} + && exec tar -xzf - -C / etc/nginx/http.d", &[], &bytes, true, Some((0, 0)))?;
        if !done.ok {
            return Err(format!("The settings of nginx could not be put back: {}", done.reason()));
        }
        let there = panel.run("exec tar -cf - -C / etc/nginx/http.d", &[], &[], true, Some((0, 0)))?;
        if let Some(file) = missing(&listed(flate2::read::GzDecoder::new(bytes.as_slice()))?, &listed(there.out.as_slice())?.into_iter().filter_map(|(p, i)| Some((p.strip_prefix("etc/nginx/")?.to_string(), i))).collect(), "etc/nginx/") {
            return Err(format!("The settings of nginx could not be put back: {file} is not there as it was"));
        }
        cut("back-settings");
    }
    let left = work.unedit()?;
    let (file, text) = compose.place()?;
    // The name can stand for a newer image by now, or somebody changed the file since. Then the old version is written out.
    let same = docker().args(["image", "inspect", "--format", "{{.Id}}", &compose.image]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == compose.id);
    if (!same || !left.is_empty()) && let Some(new) = with_image(&text, &compose.service, &format!("{IMAGE}:v{}", work.j.from)) && new != text {
        put_file(Path::new(&file), new.as_bytes())?;
    }
    // Its worker was stopped on its own, and only a new start brings that back.
    stop_container(work)?;
    cut("back-stopped");
    if work.j.files_pending {
        // Made, but not started: nobody can use it before the uploads of the first one are in it.
        compose.run(None, &["up", "--no-start", "--no-deps", &compose.service]).map_err(|why| format!("The container of the old panel cannot be made: {why}"))?;
        cut("back-made");
        let mounts = work.here().mounts().ok_or("Docker does not say which folders the old panel has.")?.0;
        // In a folder of the machine they were never away, and may be newer.
        if work.j.files.iter().any(|f| f.file == UPLOADS) && only_inside(&mounts) {
            put_uploads(work, &compose.container)?;
        }
        cut("back-files");
        (work.j.touched, work.j.files_pending) = (false, false);
        work.save()?;
        cut("back-noted");
    }
    start(&compose)?;
    cut("back-started");
    until_there(&work.here());
    open(work)?;
    Ok(left)
}

/// A container that was just started has its files a moment later.
fn until_there(panel: &Panel) {
    for _ in 0..60 {
        if panel.sh("exec test -f artisan", &[], &[], true).is_ok_and(|o| o.ok) {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(step: Step) -> Journal {
        Journal {
            format: 1, panel: "/srv/panel".into(), from: "1.15.3".into(), to: "2.0.0".into(), time: 0, step, touched: false, live: false, was_closed: false, owner: Some((33, 33)), old: "/srv/panel-1.x".into(), new: "/srv/panel-2.x".into(),
            prepared: None, parked: Vec::new(), copy: None, edited: Vec::new(), units: Vec::new(), dump: None, facts: None, files: Vec::new(), files_pending: false, later: None, came_from: None, shut: false, loading: false, page: None, compose: None, helper: None,
        }
    }

    fn work(name: &str) -> Work {
        let dir = std::env::temp_dir().join(format!("byp-move-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Work { _lock: File::create(dir.join("lock")).unwrap(), dir, j: note(Step::Ready), unnoted: None }
    }

    #[test]
    fn only_what_was_begun_with_the_panel_counts_as_cut_off() {
        for (step, cut) in [(Step::Preparing, false), (Step::Rehearsing, false), (Step::Ready, false), (Step::Web, true), (Step::Closing, true), (Step::Migrating, true), (Step::Opening, true), (Step::Done, false), (Step::Returning, true), (Step::Returned, false)] {
            assert_eq!(note(step).cut_off(), cut, "{step:?}");
        }
    }

    #[test]
    fn a_way_back_without_room_leaves_the_new_panel_as_it_is() {
        assert_eq!(copy_needs(100 << 20, 0), 166 << 20);
        assert_eq!(copy_needs(1 << 20, 8 << 30), (1 << 30) + (16 << 20));
        let mut work = work("room");
        work.j.compose = None;
        work.j.panel = work.dir.join("panel").display().to_string();
        (work.j.live, work.j.step, work.j.came_from) = (true, Step::Done, Some(Step::Done));
        let before = work.j.clone();
        // The names are changed and the copy is made, and then something does not go on.
        (work.j.step, work.j.new, work.j.shut) = (Step::Returning, "/srv/panel-2.x-2".into(), true);
        work.j.parked.push("/srv/panel-2.x-2".into());
        fs::write(work.dir.join(copy_file("2.x", 1)), "all").unwrap();
        work.j.later = Some(Dump { file: copy_file("2.x", 1), sum: sum(b"all"), time: 1 });
        work.save().unwrap();
        assert!(whole(&work));
        let mut again = Work { dir: work.dir.clone(), j: work.j.clone(), _lock: File::create(work.dir.join("lock2")).unwrap(), unnoted: None };
        let first = before.clone();
        let said = stay_new(&mut work, before, "The safety copy could not be written: No space left on device");
        assert!(said.starts_with("The safety copy could not be written: No space left on device. The "), "{said}");
        let read = journal(&work.dir).unwrap();
        assert!(read.step == Step::Done && read.live && !read.cut_off() && !read.shut, "nothing was cut off: 2.x goes on");
        assert!(read.later.is_none(), "the next way back needs a copy of its own");
        assert!(read.parked.is_empty() && read.new == "/srv/panel-2.x");
        // The notes cannot be written: the panel opens, and the copy they still speak of is gone, so nobody can believe in it.
        fs::write(work.dir.join(copy_file("2.x", 1)), "all").unwrap();
        again.save().unwrap();
        fs::create_dir(work.dir.join("journal.part")).unwrap();
        assert!(stay_new(&mut again, first.clone(), "No room").contains("could not write that down"));
        let stale = journal(&work.dir).unwrap();
        assert!(stale.step == Step::Returning && stale.later.is_some());
        again.j = stale;
        assert!(!whole(&again));
        // Neither the notes nor the copy can be changed: then it stays closed.
        fs::create_dir_all(work.dir.join(copy_file("2.x", 1)).join("x")).unwrap();
        assert!(stay_new(&mut again, first, "No room").contains("stays closed"));
        fs::remove_dir_all(&work.dir).unwrap();
    }

    #[test]
    fn a_copy_of_2_is_believed_only_as_the_notes_have_it() {
        let mut work = work("whole");
        fs::write(work.dir.join(copy_file("2.x", 5)), "all").unwrap();
        for (time, sum, right) in [(5, sum(b"all"), true), (6, sum(b"all"), false), (5, sum(b"other"), false)] {
            work.j.later = Some(Dump { file: copy_file("2.x", 5), sum, time });
            assert_eq!(whole(&work), right);
        }
        fs::remove_dir_all(&work.dir).unwrap();
    }

    #[test]
    fn notes_a_step_before_it_is_taken() {
        let mut work = work("step");
        work.step(Step::Closing).unwrap();
        assert!(!journal(&work.dir).unwrap().touched);
        work.step(Step::Migrating).unwrap();
        work.step(Step::Swapping).unwrap();
        let read = journal(&work.dir).unwrap();
        assert!(read.touched && read.step == Step::Swapping, "the database has to come back from any later step");
        fs::remove_dir_all(&work.dir).unwrap();
    }

    #[test]
    fn puts_changed_files_back_and_leaves_those_of_others() {
        let mut work = work("files");
        let (a, b) = (work.dir.join("a.conf"), work.dir.join("b.conf"));
        for file in [&a, &b] {
            fs::write(file, "old").unwrap();
            work.edit(file, "old", "new").unwrap();
        }
        assert_eq!(fs::read_to_string(&a).unwrap(), "new");
        fs::write(&b, "somebody else").unwrap();
        assert_eq!(work.unedit().unwrap(), [b.display().to_string()]);
        assert_eq!((fs::read_to_string(&a).unwrap().as_str(), fs::read_to_string(&b).unwrap().as_str()), ("old", "somebody else"));
        assert_eq!(work.unedit().unwrap().len(), 1, "again is no harm");
        fs::remove_dir_all(&work.dir).unwrap();
    }

    fn packed(files: &[(&str, u32, u64, &str)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast()));
        for (path, mode, owner, text) in files {
            let mut head = tar::Header::new_gnu();
            head.set_mode(*mode);
            head.set_uid(*owner);
            head.set_gid(*owner);
            head.set_size(text.len() as u64);
            tar.append_data(&mut head, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[test]
    fn uploads_are_back_only_when_all_of_them_are_the_same() {
        let read = |bytes: &[u8]| listed(flate2::read::GzDecoder::new(bytes)).unwrap();
        let copy = read(&packed(&[("app/storage/app/public/logo.txt", 0o640, 100, "logo"), ("app/storage/app/b", 0o644, 100, "")]));
        let there = |files: &[(&str, u32, u64, &str)]| missing(&copy, &read(&packed(files)), "app/storage/");
        let b = ("app/b", 0o644, 100, "");
        assert_eq!(there(&[("app/public/logo.txt", 0o640, 100, "logo"), b, ("app/more", 0o600, 1, "x")]), None);
        for wrong in [("app/public/logo.txt", 0o640, 100, "Logo"), ("app/public/logo.txt", 0o644, 100, "logo"), ("app/public/logo.txt", 0o640, 0, "logo"), ("app/logo.txt", 0o640, 100, "logo")] {
            assert_eq!(there(&[wrong, b]).as_deref(), Some("app/public/logo.txt"), "{wrong:?}");
        }
        let whole = packed(&[("app/storage/app/a", 0o644, 0, &"x".repeat(9000))]);
        assert!(listed(flate2::read::GzDecoder::new(&whole[..whole.len() - 20])).is_err(), "a cut copy is no copy");
    }

    #[test]
    fn a_copy_that_is_not_as_written_stops_the_way_back_before_it_begins() {
        let mut work = work("kept");
        work.j.compose = Some(serde_json::from_value(json!({"project": "p", "folder": "/x", "files": [], "values": [], "service": "panel", "container": "c", "image": "i", "id": "d"})).unwrap());
        let bytes = packed(&[("app/storage/app/a", 0o644, 0, "a")]);
        (work.j.files, work.j.files_pending, work.j.step) = (vec![Dump { file: UPLOADS.into(), sum: sum(&bytes), time: 1 }], true, Step::Done);
        work.save().unwrap();
        for wrong in [None, Some(&bytes[..bytes.len() - 5])] {
            wrong.inspect(|b| fs::write(work.dir.join(UPLOADS), b).unwrap());
            let why = bring_back(&mut work, &mut Ui::new(true, true)).unwrap_err();
            assert!(why.contains(UPLOADS) && why.contains("nothing was changed"), "{why}");
            let read = journal(&work.dir).unwrap();
            assert!(read.files_pending && read.step == Step::Done);
        }
        fs::write(work.dir.join(UPLOADS), &bytes).unwrap();
        assert_eq!(kept(&work, UPLOADS).unwrap(), bytes);
        work.j.files_pending = false;
        (work.j.touched, work.j.files, work.j.dump) = (true, Vec::new(), Some(Dump { file: UPLOADS.into(), sum: sum(&bytes), time: 1 }));
        assert!(bring_back(&mut work, &mut Ui::new(true, true)).unwrap_err().contains("name no copy"));
        fs::remove_dir_all(&work.dir).unwrap();
    }

    #[test]
    fn notes_of_an_older_byp_stay_readable() {
        let mut old = serde_json::to_value(note(Step::Done)).unwrap();
        for new in ["files", "files_pending"] {
            old.as_object_mut().unwrap().remove(new).unwrap();
        }
        let read: Journal = serde_json::from_value(old).unwrap();
        assert!(read.files.is_empty() && !read.files_pending);
    }

    #[test]
    fn a_panel_people_used_is_never_filled_again() {
        assert_eq!(new_folder("/srv/panel", None), "/srv/panel-2.x");
        let mut j = note(Step::Returned);
        j.parked = vec!["/srv/panel-2.x".into()];
        assert_eq!(new_folder("/srv/panel", Some(&j)), "/srv/panel-2.x-2");
    }

    #[test]
    fn a_rehearsal_leads_nowhere() {
        let at = Access { host: "db".into(), port: "3306".into(), database: "bypcopy00000000".into(), user: "p".into(), password: "x".into(), socket: String::new() };
        let all: BTreeMap<String, String> = safe(Some(&at)).into_iter().collect();
        let is = |name: &str, value: &str| assert_eq!(all[name], value, "{name}");
        is("DB_DATABASE", "bypcopy00000000");
        is("DB_URL", "");
        is("QUEUE_CONNECTION", "sync");
        is("MAIL_MAILER", "array");
        is("CACHE_STORE", "array");
        is("REDIS_PORT", "1");
        is("HTTPS_PROXY", "http://127.0.0.1:1");
        assert_eq!(safe(None).into_iter().find(|(n, _)| n == "DB_PORT").unwrap().1, "1");
    }

    #[test]
    fn drops_nothing_but_its_own_copy() {
        let panel = Panel::at(Place::Host("/nowhere".into()), None, None);
        for name in ["panel", "bypcopy", "bypcopy1234567", "bypcopy1234567x", "bypcopy12345678; DROP DATABASE panel"] {
            let copy = Copy { name: name.into(), by: "panel".into(), user: String::new() };
            assert_eq!(drop_copy(&panel, &copy, None).unwrap_err(), "that is not a copy byp made", "{name}");
        }
        assert!(copy_name("/var/www/pterodactyl").len() == 15);
        assert_eq!(quoted("pterodactyl@127.0.0.1").as_deref(), Some("'pterodactyl'@'127.0.0.1'"));
        assert_eq!(quoted("a'b@%"), None);
    }

    #[test]
    fn remembers_how_a_copy_ended() {
        let mut kept = Kept { to: Vec::new(), tail: Vec::new() };
        kept.write_all(&[b'x'; 5000]).unwrap();
        kept.write_all(b"-- Dump completed on 2026-12-24\n").unwrap();
        assert!(kept.to.len() == 5032 && kept.tail.len() <= 400 && String::from_utf8_lossy(&kept.tail).contains("Dump completed"));
    }

    #[test]
    fn says_times_and_sizes_plainly() {
        assert_eq!((span(Duration::from_millis(200)), span(Duration::from_secs(89)), span(Duration::from_secs(125))), ("1 seconds".into(), "89 seconds".into(), "3 minutes".into()));
        let secs = Duration::from_secs;
        assert_eq!((off_for(secs(3), false), off_for(secs(3), true)), ("6 to 14 seconds".into(), "9 to 22 seconds".into()));
        assert_eq!((off_for(secs(80), false), off_for(secs(130), false)), ("2 to 3 minutes".into(), "3 to 5 minutes".into()));
        assert_eq!((size(5 << 20), size(3 << 29)), ("5 MB".into(), "1.5 GB".into()));
    }
}
