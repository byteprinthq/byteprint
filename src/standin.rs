//! When the panel's container cannot stay up. After a new image an extension PHP cannot load ends the container at its start, so there is
//! nothing to run a command in. byp then starts a second one from the same image beside it, with the same folders, network and settings,
//! that does nothing but wait. It lives as long as byp holds its input open, so it goes with byp however that ends, also by kill -9.
use crate::panel::{docker, Panel, Web};
use crate::ui::{Dot, Ui};
use serde_json::Value;
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The panel's container and the one that stands in for it.
static NOW: Mutex<Option<(String, String, Child)>> = Mutex::new(None);

const LABEL: &str = "byteprint.standin";

/// What lies in the panel's container and in no volume. The one beside it has only a copy of that, or nothing.
static LOOSE: Mutex<Loose> = Mutex::new(Loose { folders: false, uploads: false, files: false });

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Loose {
    /// The extensions, what the browser gets of them, or the keys.
    folders: bool,
    /// Everything people uploaded. The panel's own example has no volume for it, and it can be many gigabytes, so it is never copied.
    uploads: bool,
    /// Extensions have files among the uploads.
    files: bool,
}

/// What byp needs to look at extensions and turn them off.
const FOLDERS: &[&str] = &["/app/var", "/app/extensions", "/app/public/assets/extensions"];
const UPLOADS: &str = "/app/storage/app";
/// Where the files of extensions are among the uploads.
const FILES: &[&str] = &["/app/storage/app/private/extension-files", "/app/storage/app/byteprint"];

/// Only what the image lacks before its first start. Nothing is migrated and no service is started.
const WAIT: &str = "cd /app || exit 9; [ ! -f var/.env ] || ln -sfn /app/var/.env .env
mkdir -p storage/framework/cache/data storage/framework/sessions storage/framework/views bootstrap/cache
if id nginx >/dev/null 2>&1; then chown nginx:nginx storage; chown -R nginx:nginx storage/framework bootstrap/cache; fi
touch /tmp/ready; exec cat >/dev/null";

/// Settings of the machine byp runs on, which must not be taken over by the ones of the container.
const NOT_OURS: &[&str] = &["PATH", "HOME", "HOSTNAME", "TMPDIR"];

/// Up for this many seconds, it stays.
const STAYS: u64 = 30;

#[derive(Debug, PartialEq)]
pub enum Kept {
    /// It runs, or there is no such container.
    Fine,
    /// Somebody stopped it.
    Stopped,
    /// It ends by itself, again and again.
    Falls,
    /// It was started again a moment ago. A machine that just came up looks like that too, while the panel waits for its database.
    Unsure,
}

/// What Docker says about a container: its status, how it ended, how often it was started again and since when it is up.
fn judge(status: &str, code: i64, again: i64, up: &str) -> Kept {
    match status {
        "restarting" => Kept::Unsure,
        // Between two falls it is up for some seconds.
        "running" if again >= 1 && up.contains("second") && up.split_whitespace().filter_map(|w| w.parse().ok()).next().unwrap_or(1) < STAYS => Kept::Unsure,
        // 137 and 143 are what `docker stop` leaves.
        "exited" | "dead" if !matches!(code, 0 | 130 | 137 | 143) => Kept::Falls,
        "exited" | "dead" | "created" => Kept::Stopped,
        _ => Kept::Fine,
    }
}

fn about(name: &str) -> Option<Value> {
    let got = docker().args(["inspect", "--type", "container", name]).output().ok().filter(|got| got.status.success())?;
    serde_json::from_slice::<Value>(&got.stdout).ok()?.get(0).cloned()
}

fn kept(name: &str, about: &Value) -> Kept {
    let up = docker().args(["ps", "--filter", &format!("name=^/?{name}$"), "--format", "{{.Status}}"]).output().map(|got| String::from_utf8_lossy(&got.stdout).into_owned());
    let state = &about["State"];
    judge(state["Status"].as_str().unwrap_or(""), state["ExitCode"].as_i64().unwrap_or(0), about["RestartCount"].as_i64().unwrap_or(0), &up.unwrap_or_default())
}

/// The container commands really go to.
pub fn name(of: &str) -> String {
    NOW.lock().ok().and_then(|now| now.as_ref().filter(|(panel, ..)| panel == of).map(|(_, stand_in, _)| stand_in.clone())).unwrap_or_else(|| of.to_string())
}

/// Looks whether the container can be worked in, and puts one beside it when it falls.
pub fn need(of: &str) -> Result<(), String> {
    if name(of) != of {
        return Ok(());
    }
    clear(of);
    let since = Instant::now();
    let mut first = None;
    loop {
        let Some(about) = about(of) else { return Ok(()) };
        let again = about["RestartCount"].as_i64().unwrap_or(0);
        match kept(of, &about) {
            Kept::Fine => return Ok(()),
            Kept::Stopped => return Err(format!("The container {of} is stopped. Start the panel first: docker start {of}")),
            Kept::Falls => return start(of, &about),
            // Seen to fall twice more, or Docker waits longer and longer before the next start.
            Kept::Unsure if again >= *first.get_or_insert(again) + 2 || since.elapsed().as_secs() > 2 * STAYS => return start(of, &about),
            Kept::Unsure => std::thread::sleep(Duration::from_secs(1)),
        }
    }
}

/// One that was made and never ran, because byp was killed in that moment. One that runs belongs to a byp that is still there.
fn clear(of: &str) {
    let list = docker().args(["ps", "-aq", "--filter", &format!("label={LABEL}={of}"), "--filter", "status=created", "--filter", "status=exited", "--filter", "status=dead"]).output();
    for id in list.iter().flat_map(|got| String::from_utf8_lossy(&got.stdout).split_whitespace().map(str::to_string).collect::<Vec<_>>()) {
        quiet(&["rm", "-f", &id]);
    }
}

fn start(of: &str, about: &Value) -> Result<(), String> {
    let beside = format!("byp-{}-for-{of}", std::process::id());
    let failed = |why: &str| format!("The container {of} stops as soon as it starts, and byp could not start one beside it to repair it: {}", why.trim());
    let mut command = docker();
    command.args(["run", "-i", "--rm", "--label", &format!("{LABEL}={of}"), "--name", &beside, "--volumes-from", of, "--entrypoint", "sh"]);
    let mode = about["HostConfig"]["NetworkMode"].as_str().unwrap_or("default");
    let networks: Vec<&str> = about["NetworkSettings"]["Networks"].as_object().map(|all| all.keys().map(String::as_str).collect()).unwrap_or_default();
    let first = if networks.is_empty() || networks.contains(&mode) || mode == "host" || mode == "none" || mode.starts_with("container:") { mode } else { networks[0] };
    command.args(["--network", first]);
    for host in about["HostConfig"]["ExtraHosts"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        command.args(["--add-host", host]);
    }
    // Only the names are on the command line, where others on the machine could read them.
    for (key, value) in about["Config"]["Env"].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(|line| line.split_once('=')) {
        if !NOT_OURS.contains(&key) && !key.starts_with("DOCKER_") && !key.starts_with("LD_") {
            command.args(["-e", key]).env(key, value);
        }
    }
    let image = about["Image"].as_str().ok_or_else(|| failed("its image is unknown"))?;
    let mut child = command.args([image, "-c", WAIT]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| failed(&e.to_string()))?;
    let mut said = child.stderr.take();
    if let Ok(mut now) = NOW.lock() {
        *now = Some((of.to_string(), beside.clone(), child));
    }
    for _ in 0..120 {
        if quiet(&["exec", &beside, "test", "-f", "/tmp/ready"]) {
            for other in networks.iter().filter(|other| **other != first) {
                quiet(&["network", "connect", other, &beside]);
            }
            let mut found = Loose { uploads: !mounted(about, UPLOADS), ..Loose::default() };
            for folder in FOLDERS.iter().filter(|folder| !mounted(about, folder)) {
                found.folders = true;
                if let Err(why) = copy(of, &beside, folder) {
                    close();
                    return Err(failed(&format!("{folder} could not be copied out of it: {}. Is the disk full? df -h", why.trim().trim_end_matches('.'))));
                }
            }
            found.files = found.uploads && FILES.iter().any(|folder| has_files(of, folder));
            if let Ok(mut loose) = LOOSE.lock() {
                *loose = found;
            }
            return Ok(());
        }
        if NOW.lock().is_ok_and(|mut now| now.as_mut().is_some_and(|(_, _, child)| matches!(child.try_wait(), Ok(Some(_))))) {
            let mut why = String::new();
            let _ = said.as_mut().map(|said| said.read_to_string(&mut why));
            close();
            return Err(failed(&why));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    close();
    Err(failed("it was not ready after a minute"))
}

/// Whether a folder, or one around it, is a volume or a folder of the machine.
fn mounted(about: &Value, folder: &str) -> bool {
    about["Mounts"].as_array().into_iter().flatten().filter_map(|m| m["Destination"].as_str()).any(|m| std::path::Path::new(folder).starts_with(m))
}

/// Whether what Docker said means that there is no such folder.
fn missing(why: &str) -> bool {
    ["could not find", "no such file", "does not exist"].iter().any(|word| why.to_lowercase().contains(word))
}

/// Takes a folder out of a container as a tar.
fn give(from: &str, folder: &str) -> std::io::Result<Child> {
    docker().args(["cp", &format!("{from}:{folder}"), "-"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
}

/// Copies a folder. One that is not there is left out.
fn copy(from: &str, to: &str, folder: &str) -> Result<(), String> {
    let parent = folder.rsplit_once('/').map_or("/", |(parent, _)| parent);
    let mut out = give(from, folder).map_err(|e| e.to_string())?;
    let pipe = out.stdout.take().ok_or("no output")?;
    let taken = docker().args(["cp", "-", &format!("{to}:{parent}")]).stdin(pipe).stdout(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| e.to_string())?;
    let given = out.wait_with_output().map_err(|e| e.to_string())?;
    let why = String::from_utf8_lossy(&given.stderr).into_owned();
    if !given.status.success() && missing(&why) {
        return Ok(());
    }
    if !taken.status.success() || !given.status.success() {
        let said = String::from_utf8_lossy(&taken.stderr).into_owned() + &why;
        return Err(if said.trim().is_empty() { "it ended early".into() } else { said });
    }
    let own = "[ ! -f /app/var/.env ] || ln -sfn /app/var/.env /app/.env; ! id nginx >/dev/null 2>&1 || chown -R nginx:nginx \"$1\"";
    if quiet(&["exec", to, "sh", "-c", own, "byp", folder]) { Ok(()) } else { Err("its files could not be given to the panel".into()) }
}

/// Whether anything lies there. When that cannot be seen, it is taken for yes.
fn has_files(from: &str, folder: &str) -> bool {
    let Ok(mut out) = give(from, folder) else { return true };
    let Some(pipe) = out.stdout.take() else { return true };
    let found = holds_files(pipe);
    if found == Some(true) {
        let _ = out.kill();
        let _ = out.wait();
        return true;
    }
    out.wait_with_output().map_or(true, |given| if given.status.success() { found.is_none() } else { !missing(&String::from_utf8_lossy(&given.stderr)) })
}

/// Whether a tar has a file in it that somebody put there. `None` when it cannot be read.
fn holds_files(tar: impl Read) -> Option<bool> {
    for entry in tar::Archive::new(tar).entries().ok()? {
        let entry = entry.ok()?;
        if !entry.header().entry_type().is_dir() && entry.path().ok()?.file_name().is_some_and(|name| name != ".gitignore") {
            return Some(true);
        }
    }
    Some(false)
}

/// What a command would change in a copy is lost with it. Turning an extension off is noted in the database, so that stays.
pub fn may(command: &str, looks: bool) -> Result<(), String> {
    let loose = LOOSE.lock().map(|loose| *loose).unwrap_or_default();
    if looks { Ok(()) } else { refused(loose, command).map_or(Ok(()), |why| Err(why.into())) }
}

fn refused(loose: Loose, command: &str) -> Option<&'static str> {
    match command {
        "off" | "info" | "list" | "history" | "query" | "debug" => None,
        _ if loose.folders => Some("The panel's container stops as soon as it starts, and its extensions or keys lie in that container, not in a volume. Until it runs again, byp could not keep what this command changes, so nothing was done. What works: byp doctor, byp doctor --find and byp off <name>. Once the panel is open, run this again."),
        "backup" if loose.uploads => Some("The panel's container stops as soon as it starts, and the uploads lie in that container, not in a volume, so a backup would be without them. Nothing was done. byp doctor says what stops it. Once the panel is open, run this again."),
        "undo" | "remove" if loose.files => Some("The panel's container stops as soon as it starts, and files that belong to extensions lie in that container, not in a volume. byp can neither keep nor delete them there, so nothing was done. byp off <name> works and opens the panel. Once it is open, run this again."),
        _ => None,
    }
}

fn quiet(args: &[&str]) -> bool {
    docker().args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// Takes it away again. Whoever calls it twice does no harm.
pub fn close() {
    if let Some((_, beside, mut child)) = NOW.lock().ok().and_then(|mut now| now.take()) {
        quiet(&["rm", "-f", &beside]);
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// After a repair: the panel's own container gets another start, and byp says whether it stays up.
pub fn reopen(panel: &Panel, ui: &mut Ui, repaired: bool) {
    let Some(of) = panel.falls() else { return };
    close();
    if !repaired {
        return;
    }
    ui.busy("Starting the panel");
    let mut open = false;
    if quiet(&["restart", of]) {
        for _ in 0..40 {
            std::thread::sleep(Duration::from_secs(3));
            let Some(about) = about(of) else { break };
            if about["State"]["Status"] == "exited" {
                break;
            }
            if about["State"]["Running"] == true && panel.web() == Web::Fine {
                open = true;
                break;
            }
        }
    }
    ui.quiet();
    if open {
        ui.step(Dot::Good, "Panel", "its container stays up and the page opens again");
    } else {
        ui.step(Dot::Bad, "Panel", &format!("its container does not stay up yet. What is left: byp doctor. What it says itself: docker logs --tail 40 {of}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_a_fall_from_a_stop() {
        assert_eq!(judge("running", 0, 0, "Up 3 seconds"), Kept::Fine);
        assert_eq!(judge("running", 1, 5, "Up 3 seconds (health: starting)"), Kept::Unsure);
        assert_eq!(judge("running", 1, 5, "Up Less than a second"), Kept::Unsure);
        assert_eq!(judge("running", 1, 5, "Up 30 seconds (healthy)"), Kept::Fine);
        assert_eq!(judge("running", 1, 5, "Up 2 hours"), Kept::Fine);
        assert_eq!(judge("restarting", 255, 1, ""), Kept::Unsure);
        assert_eq!(judge("exited", 255, 0, ""), Kept::Falls);
        assert_eq!(judge("exited", 143, 0, ""), Kept::Stopped);
        assert_eq!(judge("exited", 0, 0, ""), Kept::Stopped);
        assert_eq!(judge("", 0, 0, ""), Kept::Fine);
        assert_eq!(name("shop"), "shop");
        assert!(may("remove", false).is_ok());
    }

    #[test]
    fn sees_files_in_a_tar() {
        let tar = |names: &[&str]| {
            let mut all = tar::Builder::new(Vec::new());
            for name in names {
                let mut header = tar::Header::new_gnu();
                header.set_entry_type(if name.ends_with('/') { tar::EntryType::Directory } else { tar::EntryType::Regular });
                header.set_size(0);
                all.append_data(&mut header, name, std::io::empty()).unwrap();
            }
            all.into_inner().unwrap()
        };
        assert_eq!(holds_files(tar(&["files/", "files/.gitignore", "files/shop/"]).as_slice()), Some(false));
        assert_eq!(holds_files(tar(&["files/", "files/shop/", "files/shop/a.png"]).as_slice()), Some(true));
        assert_eq!(holds_files([7u8; 700].as_slice()), None);
    }

    #[test]
    fn refuses_only_what_would_be_lost() {
        let mounts = |all: &[&str]| serde_json::json!({"Mounts": all.iter().map(|to| serde_json::json!({"Destination": to})).collect::<Vec<_>>()});
        // The panel's own example: everything has a line but the uploads.
        let example = mounts(&["/app/var", "/app/extensions", "/app/public/assets/extensions", "/app/storage/logs"]);
        assert!(FOLDERS.iter().all(|folder| mounted(&example, folder)) && !mounted(&example, UPLOADS));
        assert!(mounted(&mounts(&["/app/public"]), "/app/public/assets/extensions") && !mounted(&mounts(&["/app/extensions-old"]), "/app/extensions"));
        let uploads = Loose { uploads: true, ..Loose::default() };
        assert!(refused(uploads, "undo").is_none() && refused(uploads, "remove").is_none() && refused(uploads, "off").is_none());
        assert!(refused(uploads, "backup").is_some_and(|why| why.contains("uploads")));
        let files = Loose { files: true, ..uploads };
        assert!(refused(files, "undo").is_some() && refused(files, "remove").is_some() && refused(files, "off").is_none());
        let folders = Loose { folders: true, ..Loose::default() };
        assert!(refused(folders, "undo").is_some() && refused(folders, "list").is_none());
        assert!(refused(Loose::default(), "remove").is_none());
    }
}
