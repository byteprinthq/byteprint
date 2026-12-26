//! Restore points and history, kept outside the panel.

use crate::panel::{Hold, Panel};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const KEEP: usize = 10;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Before {
    pub version: String,
    pub enabled: bool,
    /// The panel could not read what lay there. Then the point holds all of it as it was: files, uploads, page files and settings.
    #[serde(default)]
    pub raw: bool,
    /// Where it had come from.
    #[serde(default)]
    pub origin: Option<Origin>,
}

/// A project on GitHub. The number stays the same for ever, a name can go to somebody else.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Written")]
pub struct Origin {
    pub project: String,
    pub number: Option<u64>,
}

/// Before 0.4 only the name was kept.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Name(String),
    Both { project: String, number: Option<u64> },
}

impl From<Written> for Origin {
    fn from(from: Written) -> Self {
        match from {
            Written::Name(project) => Origin { project, number: None },
            Written::Both { project, number } => Origin { project, number },
        }
    }
}

impl Origin {
    /// Whether it is still the same project of the same people. It may have got another name.
    pub fn same(&self, now: &Origin) -> bool {
        let owner = |project: &str| project.split('/').next().unwrap_or_default().to_lowercase();
        match (self.number, now.number) {
            (Some(a), Some(b)) => a == b && owner(&self.project) == owner(&now.project),
            _ => self.project.eq_ignore_ascii_case(&now.project),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Change {
    pub id: String,
    /// How it was; nothing when the extension was not installed.
    pub before: Option<Before>,
    /// The version it was changed to; nothing when it was removed.
    pub after: Option<String>,
    /// Whether a copy of the previous files is in this point.
    pub files: bool,
    /// It is through with this one. A command that was cut off stopped at the first that is not.
    #[serde(default)]
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub number: u32,
    pub time: u64,
    pub command: String,
    pub changes: Vec<Change>,
    pub database: bool,
    /// The theme before, when this change also changed the theme.
    #[serde(default)]
    pub theme: Option<String>,
    /// "unfinished" until the command knows how it ended: "done", "failed" (all as before), "undone" or "kept"
    pub result: String,
}

/// The points that were cut off with something changed, without those that a later command brought to their end.
fn left(points: &[Point]) -> Vec<Point> {
    let later = |point: &Point, c: &Change| points.iter().any(|p| p.number > point.number && p.result == "done" && p.changes.iter().any(|l| l.id == c.id));
    // An update takes one after the other. When a later one took the one it stopped at, the ones before it need nothing.
    let settled = |p: &Point| p.changes.iter().all(|c| later(p, c))
        || (p.command.starts_with("update") && p.changes.iter().any(|c| !c.done) && p.changes.iter().all(|c| c.done || later(p, c)));
    points.iter().filter(|p| p.result == "unfinished" && p.command != RESTORE && p.open() && !settled(p)).cloned().collect()
}

impl Point {
    /// Whether `byp undo` can go back to it.
    pub fn open(&self) -> bool {
        self.result == "done" || (self.result == "unfinished" && !self.changes.is_empty())
    }

    /// For a command that was cut off among several extensions: where, and what it was through with.
    pub fn stopped_at(&self) -> String {
        let name = |c: &Change| c.id.clone();
        let (done, rest): (Vec<_>, Vec<_>) = self.changes.iter().partition(|c| c.done);
        let done: Vec<String> = done.into_iter().map(name).collect();
        match (rest.first(), done.is_empty()) {
            (Some(at), true) if self.command.split_whitespace().last() == Some(&at.id) => String::new(),
            (Some(at), true) => format!(". It stopped at {}", at.id),
            (Some(at), false) => format!(". It stopped at {}, after {}", at.id, done.join(", ")),
            (None, false) => format!(". It stopped after {}", done.join(", ")),
            (None, true) => String::new(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Memory {
    /// Extensions turned off by `byp off --all`, so `byp on --all` can turn them on again.
    #[serde(default)]
    pub paused: Vec<String>,
    /// The theme `byp off --all` took off.
    #[serde(default)]
    pub theme: Option<String>,
    /// What each extension's files looked like when byp installed them.
    #[serde(default)]
    pub prints: BTreeMap<String, String>,
    /// Extensions that came from GitHub, and the project of each. Updates come from there too.
    #[serde(default)]
    pub projects: BTreeMap<String, Origin>,
    /// byp itself closed the panel for visitors and has not opened it again yet.
    #[serde(default)]
    pub closed: bool,
    /// This panel took everything there is: the names the list had then. What the list gets later comes with `byp update`, switched off.
    #[serde(default)]
    pub everything: Option<std::collections::BTreeSet<String>>,
    /// The database that is being put back. Noted before the first change and gone with the last, so what is left here was cut off.
    #[serde(default)]
    pub loading: Option<Loading>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Loading {
    /// The point it goes back to.
    pub point: u32,
    /// The point that holds the database as it was before that.
    #[serde(default)]
    pub safety: Option<u32>,
    /// What the first point was before: "done", or "unfinished" when its own command had been cut off.
    #[serde(default)]
    pub was: String,
    /// What that point holds was half a database already, so it is no way back.
    #[serde(default)]
    pub poor: bool,
}

/// The same, kept in the panel itself: another byp, with notes of its own, must not take half a database for a whole one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Note {
    pub format: u32,
    pub loading: Loading,
    /// When that point was made. With its number it is never the same for two points.
    pub made: u64,
    pub time: u64,
    pub restore: bool,
    /// The panel is closed by byp, not by its owner.
    pub closes: bool,
    /// Where the copies lie.
    pub computer: String,
    pub home: String,
    pub folder: String,
}

/// Whether a place from a note can stand in a command somebody copies. Every extension can write into the panel's folder, so the note may be made up.
fn harmless(path: &str) -> bool {
    let absolute = path.starts_with('/') || (path.chars().nth(1) == Some(':') && path.starts_with(|c: char| c.is_ascii_alphabetic()));
    absolute && path.chars().count() <= 300 && path.chars().all(|c| c.is_alphanumeric() || r"/\:._-~+@ ".contains(c))
}

impl Note {
    /// One that cannot be read says at least that there is something.
    fn read(bytes: &[u8]) -> Note {
        let mut note: Note = serde_json::from_slice(bytes).unwrap_or_default();
        for text in [&mut note.computer, &mut note.home, &mut note.folder] {
            *text = crate::package::plain(text);
        }
        if note.computer.chars().count() > 64 || !note.computer.chars().all(|c| c.is_alphanumeric() || "._-".contains(c)) {
            note.computer.clear();
        }
        if !harmless(&note.home) || !harmless(&note.folder) {
            (note.home, note.folder) = Default::default();
        }
        note
    }

    fn way(&self) -> String {
        // A copy of half a database settles nothing.
        if self.format != FORMAT || self.home.is_empty() || self.loading.poor {
            "byp backup restore <file>".into()
        } else if self.restore {
            format!("byp backup restore \"{}/points/{:06}/backup.tar.gz\"", self.folder, self.loading.point)
        } else if self.home.starts_with('/') {
            format!("BYP_HOME=\"{}\" byp undo {} --with-database", self.home, self.loading.point)
        } else {
            format!("$env:BYP_HOME=\"{}\"; byp undo {} --with-database", self.home, self.loading.point)
        }
    }

    fn words(&self) -> String {
        const END: &str = "A whole backup settles it from here too: byp backup restore <file>. Only if the copies are gone for good: byp settle";
        if self.format != FORMAT {
            return format!("There is a note in the panel that a byp was putting its database back, and this byp cannot read it. The database may be only half there. byp changes nothing else until that is settled, best with the byp that left the note. {END}");
        }
        let what = if self.restore { "while it restored a backup" } else { "while it went back with the database" };
        let begun = format!("Another byp was cut off {what}, on {}, so the panel's database may be only half there. byp changes nothing else until that is settled.", when(self.time));
        let on = if self.computer.is_empty() { String::new() } else { format!(" on the computer {}", self.computer) };
        if self.loading.poor {
            return format!("{begun} It happened{on}. What was kept there was perhaps half a database already, so it is no way back. {END}");
        }
        if self.home.is_empty() {
            return format!("{begun} The note does not say in a way byp can trust where the copies are. {END}");
        }
        format!("{begun} The copies are{on}, in {}. Settle it there: {}. {END}", self.folder, self.way())
    }
}

const FORMAT: u32 = 1;

/// The name of this machine, for a note that says where the copies lie.
fn computer() -> String {
    let named = std::env::var("COMPUTERNAME").ok().or_else(|| fs::read_to_string("/proc/sys/kernel/hostname").ok());
    named.map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "without a name".into())
}

/// A database that was being put back when byp was cut off, so it may be only half there.
pub struct Half {
    /// Where it was going, and where it came from. Nothing when that copy is gone.
    pub point: Option<Point>,
    pub safety: Option<Point>,
    /// The whole panel, from before a restore that was cut off.
    backup: Option<PathBuf>,
    /// A byp with other notes did it, so the copies are not here.
    elsewhere: Option<Note>,
    /// Only the notes here say it, the panel does not any more.
    pub gone: bool,
    /// A restore over half a database was cut off, so what was kept from before is no way back.
    poor: bool,
}

pub const RESTORE: &str = "backup restore";

impl Half {
    /// The point a way back asks for, if it is one that settles this.
    pub fn taken_by(&self, number: Option<u32>, id: Option<&str>) -> Option<&Point> {
        if self.backup.is_some() {
            return None;
        }
        match (number, id) {
            (Some(n), _) => self.point.iter().chain(&self.safety).find(|p| p.number == n),
            (None, Some(id)) => self.point.as_ref().filter(|p| p.changes.iter().any(|c| c.id == id)),
            (None, None) => self.point.as_ref().or(self.safety.as_ref()),
        }
    }

    /// Whether a backup may settle it: after a restore that was cut off, or when neither copy can be read any more.
    pub fn takes_backup(&self, store: &Store) -> bool {
        self.is_restore() || !self.copies(store)
    }

    /// Whether what finishes it lies here and can be read.
    pub fn copies(&self, store: &Store) -> bool {
        self.is_restore() || self.point.iter().chain(&self.safety).any(|p| store.get_database(p).is_ok())
    }

    /// The point with the whole panel from before a restore that was cut off.
    pub fn point_of_restore(&self, store: &Store) -> Option<Point> {
        let number = store.memory.loading.as_ref()?.point;
        store.points().into_iter().find(|p| p.number == number && self.is_restore())
    }

    pub fn is_restore(&self) -> bool {
        self.backup.is_some()
    }

    /// Whether it can only be settled by somebody's word, from here.
    pub fn by_word(&self, store: &Store) -> bool {
        self.gone || !self.copies(store)
    }

    /// The command that settles it.
    pub fn way(&self) -> String {
        if let Some(note) = &self.elsewhere {
            return note.way();
        }
        match (&self.backup, self.point.as_ref().or(self.safety.as_ref())) {
            (Some(file), _) => format!("byp backup restore {}", file.display()),
            (None, Some(point)) => format!("byp undo {} --with-database", point.number),
            (None, None) => "byp backup restore <file>".into(),
        }
    }

    /// What to do first. When another byp may have settled it, looking comes before going back.
    pub fn first(&self) -> String {
        if self.gone { "byp settle".into() } else { self.way() }
    }

    /// What happened, and that nothing else goes on before it is settled.
    pub fn words(&self) -> String {
        if let Some(note) = &self.elsewhere {
            return note.words();
        }
        if self.gone {
            let what = if self.is_restore() || self.poor { "The restore of a backup" } else { "Going back with the database" };
            let back = if self.is_restore() || self.point.is_some() || self.safety.is_some() { format!("{}, which first keeps what is there now", self.way()) } else { self.way() };
            return format!("{what} was cut off here, but the panel's note about it is gone, so another byp may have settled it since. byp changes nothing else until you say so. Look at the panel first. If something is missing: {back}. If it is whole: byp settle");
        }
        self.own_words()
    }

    fn own_words(&self) -> String {
        let half = "was cut off, so the panel's database may be only half there. byp changes nothing else until that is settled.";
        match (&self.backup, &self.point, &self.safety) {
            (Some(_), ..) => format!("The restore of a backup {half} Start the restore again, or bring back the panel from before it: {}", self.way()),
            (None, Some(point), Some(safety)) => format!("Going back to point {} with the database {half} Finish it: {}. The database from before that is in point {}: byp undo {} --with-database", point.number, self.way(), safety.number, safety.number),
            (None, Some(point), None) => format!("Going back to point {} with the database {half} Finish it: {}", point.number, self.way()),
            (None, None, Some(safety)) => format!("Going back with the database {half} The database from before that is in point {}: {}", safety.number, self.way()),
            (None, None, None) if self.poor => format!("The restore of a backup {half} What was kept before it was perhaps half a database already, so it is no way back. Restore a whole backup: {}. If you brought it back another way: byp settle", self.way()),
            (None, None, None) => format!("Going back with the database {half} The copies are gone, so a backup has to bring it back: {}. If you brought it back another way: byp settle", self.way()),
        }
    }
}

pub struct Store {
    dir: PathBuf,
    pub memory: Memory,
    /// Why memory.json cannot be read, if it is there. Then nothing is written over it.
    pub unreadable: Option<String>,
    /// What the panel says about a database that is being put back. Nothing at all when it could not be asked.
    note: Option<Option<Note>>,
    _lock: Option<(File, Hold)>,
}

/// With --new-notes.
static ANEW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn new_notes() {
    ANEW.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn wants_new_notes() -> bool {
    ANEW.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A sentence with a full stop, whoever wrote it.
pub fn ended(why: &str) -> String {
    format!("{}.", why.trim_end_matches('.'))
}

/// `2026-12-21 06:04 UTC`
pub fn when(time: u64) -> String {
    let (days, rest) = ((time / 86400) as i64, time % 86400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year}-{month:02}-{:02} {:02}:{:02} UTC", doy - (153 * mp + 2) / 5 + 1, rest / 3600, rest % 3600 / 60)
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub panel: Option<String>,
    #[serde(default)]
    pub directory: Option<String>,
    /// Where the panel opens, for the health check.
    #[serde(default)]
    pub url: Option<String>,
    /// Where byp itself was downloaded from.
    #[serde(default)]
    pub source: Option<String>,
}

impl Config {
    pub fn load() -> Self {
        fs::read(home().join("config.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        private_dir(&home()).and_then(|()| write(&home().join("config.json"), &bytes)).map_err(|e| format!("The choice could not be saved: {e}. Run byp with sudo."))
    }
}

/// Somebody who builds uses a panel of their own, and needs no sudo and none of the machine's restore points for that.
static BUILDING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn building() {
    BUILDING.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn home() -> PathBuf {
    if let Some(home) = std::env::var_os("BYP_HOME") {
        return home.into();
    }
    let machine = PathBuf::from("/var/lib/byteprint");
    let own = |name: &str| PathBuf::from(std::env::var_os(name).unwrap_or_default()).join(".byteprint");
    if cfg!(windows) {
        own("USERPROFILE")
    } else if crate::panel::is_root() || std::env::var_os("HOME").is_none() || (machine.exists() && !BUILDING.load(std::sync::atomic::Ordering::Relaxed)) {
        machine
    } else {
        // Somebody who builds on a machine without a panel of its own needs no sudo.
        own("HOME")
    }
}

pub fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Writes beside the target first, so a full disk never leaves half a file behind.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    replace(path, bytes, 0o600)
}

/// The same for a file with other rights, such as one a web server has to read.
pub fn replace(path: &Path, bytes: &[u8], _mode: u32) -> std::io::Result<()> {
    let part = path.with_extension("part");
    let done = (|| {
        let mut file = File::create(&part)?;
        #[cfg(unix)]
        file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(_mode))?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&part, path)
    })();
    done.inspect_err(|_| {
        let _ = fs::remove_file(&part);
    })
}

/// Writes a new file only its owner can read. It never replaces one.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).inspect_err(|_| {
        // Half a backup is worse than none.
        let _ = fs::remove_file(path);
    })
}

/// With --wait. Longer than any single command takes.
static WAIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const LONGEST: std::time::Duration = std::time::Duration::from_secs(15 * 60);
pub const BUSY: &str = "Another byp command is changing this panel.";

pub fn wait() {
    WAIT.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Tries until it gets the lock, or only once without --wait.
pub fn wait_for<T>(mut lock: impl FnMut() -> Result<Option<T>, String>) -> Result<T, String> {
    let begun = std::time::Instant::now();
    crate::still::doing("Another byp works on this panel");
    loop {
        if let Some(held) = lock()? {
            return Ok(held);
        }
        if !WAIT.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(format!("{BUSY} Nothing was done. Try again when it is ready, or add --wait to wait for it, 15 minutes at most."));
        }
        if begun.elapsed() > LONGEST {
            return Err(format!("{BUSY} Nothing was done. It did not end in 15 minutes."));
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

impl Store {
    /// `lock` is needed for anything that changes the panel.
    pub fn open(panel: &Panel, lock: bool) -> Result<Self, String> {
        let dir = home().join(panel.key());
        let mut held = None;
        let note;
        if lock {
            private_dir(&home()).and_then(|()| private_dir(&dir)).map_err(|e| format!("{} cannot be written: {e}. Run byp with sudo.", dir.display()))?;
            let file = File::create(dir.join("lock")).map_err(|e| format!("{} cannot be written: {e}.", dir.display()))?;
            // One lock for these notes and one in the panel: others may keep their notes somewhere else.
            wait_for(|| Ok(file.try_lock().is_ok().then_some(())))?;
            let panel = wait_for(|| panel.hold())?;
            note = Some(panel.note.clone());
            held = Some((file, panel));
        } else {
            note = panel.loading_note().ok();
        }
        let (memory, unreadable) = match fs::read(dir.join("memory.json")) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (Memory::default(), None),
            Err(e) => (Memory::default(), Some(e.to_string())),
            Ok(bytes) => serde_json::from_slice(&bytes).map_or_else(|e| (Memory::default(), Some(e.to_string())), |memory| (memory, None)),
        };
        let mut store = Store { dir, memory, unreadable, note: note.map(|n| n.map(|bytes| Note::read(&bytes))), _lock: held };
        store.adopt();
        Ok(store)
    }

    /// What the panel says counts, also when the notes here were lost.
    fn adopt(&mut self) {
        let Some(Some(note)) = &self.note else { return };
        if self.memory.loading.as_ref() == Some(&note.loading) {
            return;
        }
        self.memory.closed |= note.closes;
        if self.mine(note) && note.format == FORMAT {
            self.memory.loading = Some(note.loading.clone());
        }
    }

    /// Whether the copies a note speaks of are here.
    fn mine(&self, note: &Note) -> bool {
        match &self.memory.loading {
            Some(loading) if *loading == note.loading || note.format == 0 => true,
            _ => note.made != 0 && self.points().iter().any(|p| p.number == note.loading.point && p.time == note.made),
        }
    }

    /// Where the notes lie, for whoever has to look at them.
    pub fn notes(&self) -> PathBuf {
        self.dir.join("memory.json")
    }

    /// Goes on without notes that cannot be read. The old file stays beside the new one, as it is.
    pub fn start_anew(&mut self) -> Result<PathBuf, String> {
        let kept = (0..).map(|n| self.dir.join(format!("memory.json.unreadable-{}", now() + n))).find(|p| !p.exists()).unwrap_or_default();
        fs::rename(self.notes(), &kept).map_err(|e| format!("{} cannot be put aside: {e}. Nothing was changed.", self.notes().display()))?;
        self.unreadable = None;
        self.save_memory()?;
        Ok(kept)
    }

    /// A file beside the notes that may get lost without harm.
    pub fn read_side<T: serde::de::DeserializeOwned>(&self, name: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(self.dir.join(name)).ok()?).ok()
    }

    pub fn write_side<T: Serialize>(&self, name: &str, what: &T) {
        if self.dir.is_dir() {
            let _ = serde_json::to_vec(what).map(|text| std::fs::write(self.dir.join(name), text));
        }
    }

    pub fn save_memory(&self) -> Result<(), String> {
        if let Some(why) = &self.unreadable {
            return Err(format!("{} cannot be read, so nothing is written over it: {why}.", self.notes().display()));
        }
        let bytes = serde_json::to_vec_pretty(&self.memory).map_err(|e| e.to_string())?;
        write(&self.dir.join("memory.json"), &bytes).map_err(|e| format!("Byteprint's notes could not be saved: {e}."))
    }

    /// Notes that the database is going back to a point, before anything is changed for it: in the panel, and here.
    pub fn loading(&mut self, panel: &Panel, point: &Point, loading: Loading) -> Result<(), String> {
        let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.into()).display().to_string();
        let closes = self.memory.closed || !panel.closed();
        let note = Note {
            format: FORMAT, loading: loading.clone(), made: point.time, time: now(), restore: point.command == RESTORE, closes,
            computer: computer(), home: absolute(&home()), folder: absolute(&self.dir),
        };
        let bytes = serde_json::to_vec_pretty(&note).map_err(|e| e.to_string())?;
        panel.note_loading(&bytes).map_err(|why| format!("byp notes in the panel that its database goes back, so that nobody takes half of one for a whole one. That note cannot be written: {} Nothing was changed. Make room there, or let byp repair the rights: byp doctor --fix", ended(&why)))?;
        self.note = Some(Some(note));
        self.memory.loading = Some(loading);
        self.save_memory()
    }

    /// Notes that the database is whole again.
    pub fn whole(&mut self, panel: &Panel) -> Result<(), String> {
        if matches!(self.note, Some(Some(_))) || (self.note.is_none() && self.memory.loading.is_some()) {
            panel.forget_loading().map_err(|why| format!("The database is whole, but the note in the panel that says otherwise cannot be deleted: {} Then run the same command again.", ended(&why)))?;
        }
        self.note = Some(None);
        self.memory.loading = None;
        self.save_memory()
    }

    /// The panel is as it was before the way back began, so the point somebody went back to is what it was too.
    pub fn as_before(&self) -> Result<(), String> {
        let Some(loading) = &self.memory.loading else { return Ok(()) };
        let Some(mut point) = self.points().into_iter().find(|p| p.number == loading.point && p.result == "unfinished") else { return Ok(()) };
        point.result = if point.command == RESTORE { "kept".into() } else if loading.was.is_empty() { "done".into() } else { loading.was.clone() };
        self.write_point(&point)
    }

    /// A database that may be only half there. Only true for whoever holds the lock.
    pub fn half(&self) -> Option<Half> {
        if let Some(Some(note)) = &self.note
            && !self.mine(note)
        {
            return Some(Half { point: None, safety: None, backup: None, elsewhere: Some(note.clone()), gone: false, poor: false });
        }
        let loading = self.memory.loading.as_ref()?;
        let gone = matches!(self.note, Some(None));
        if loading.poor {
            return Some(Half { point: None, safety: None, backup: None, elsewhere: None, gone, poor: true });
        }
        let points = self.points();
        let find = |number: u32, file: &str| points.iter().find(|p| p.number == number && self.has(p, file)).cloned();
        let backup = find(loading.point, "backup.tar.gz").map(|p| self.place(&p, "backup.tar.gz"));
        Some(Half { point: find(loading.point, "database.sql.gz"), safety: loading.safety.and_then(|n| find(n, "database.sql.gz")), backup, elsewhere: None, gone, poor: false })
    }

    /// Closes the panel for visitors. One that is closed already stays as it is, whoever did that.
    pub fn close(&mut self, panel: &Panel) -> Result<(), String> {
        if panel.closed() {
            return Ok(());
        }
        self.memory.closed = true;
        self.save_memory()?;
        crate::still::closed(Some("run byp once more, it says how to go on"));
        panel.expect(&["down"], true)
    }

    /// Opens it again, if it was byp that closed it.
    pub fn open_again(&mut self, panel: &Panel) -> Result<(), String> {
        if !self.memory.closed {
            return Ok(());
        }
        if panel.closed() {
            panel.expect(&["up"], true)?;
        }
        crate::still::closed(None);
        self.memory.closed = false;
        self.save_memory()
    }

    /// Remembers where an installed extension came from; anything but GitHub is forgotten.
    pub fn came_from(&mut self, id: &str, origin: Option<&Origin>) -> Result<(), String> {
        let before = match origin {
            Some(origin) => self.memory.projects.insert(id.to_string(), origin.clone()),
            None => self.memory.projects.remove(id),
        };
        if before.as_ref() == origin { Ok(()) } else { self.save_memory() }
    }

    fn folder(&self, number: u32) -> PathBuf {
        self.dir.join("points").join(format!("{number:06}"))
    }

    /// Oldest first.
    pub fn points(&self) -> Vec<Point> {
        let Ok(entries) = fs::read_dir(self.dir.join("points")) else { return Vec::new() };
        let mut points: Vec<Point> = entries.flatten().filter_map(|e| serde_json::from_slice(&fs::read(e.path().join("point.json")).ok()?).ok()).collect();
        points.sort_by_key(|p| p.number);
        points
    }

    pub fn begin(&self, command: &str) -> Result<Point, String> {
        // Also counts a folder whose point.json was lost, so that nothing old ends up in a new point.
        let there = fs::read_dir(self.dir.join("points")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok());
        let number = there.max().unwrap_or(0) + 1;
        let folder = self.folder(number);
        private_dir(&folder).map_err(|e| format!("A restore point could not be made: {e}. Nothing was changed."))?;
        let point = Point { number, time: now(), command: command.into(), changes: Vec::new(), database: false, theme: None, result: "unfinished".into() };
        self.write_point(&point).inspect_err(|_| {
            let _ = fs::remove_dir_all(&folder);
        })?;
        Ok(point)
    }

    /// A point that is only a copy to keep.
    pub fn keep(&self, point: &mut Point) -> Result<(), String> {
        point.result = "kept".into();
        self.write_point(point)
    }

    /// Notes that a command stopped with everything as it was, and hands its reason on.
    pub fn failed(&self, point: &mut Point, why: String) -> String {
        point.result = "failed".into();
        let _ = self.write_point(point);
        why
    }

    /// The same for whoever only looks: a command that is still running was not cut off. The second answer says that one is.
    pub fn cut_off_now(&self, panel: &Panel) -> (Option<Point>, bool) {
        let Some(seen) = self.cut_off() else { return (None, panel.busy()) };
        if panel.busy() {
            return (None, true);
        }
        // It may have ended between the two looks.
        (self.cut_off().filter(|p| p.number == seen.number), false)
    }

    /// The last command, if it was cut off half way: no power, a lost connection, Ctrl C. Only true for whoever holds the lock.
    pub fn cut_off(&self) -> Option<Point> {
        self.points().into_iter().rev().filter(|p| p.result != "kept").find(|p| !p.changes.is_empty()).filter(|p| p.result == "unfinished")
    }

    /// Every command that was cut off and is still open, the oldest first. What a later one brought to its end is settled by that.
    pub fn stopped(&self, panel: &Panel) -> Vec<Point> {
        let points = self.points();
        let mut open = left(&points);
        // The newest one may simply not be done yet.
        if open.last().is_some_and(|p| points.last().is_some_and(|q| q.number == p.number)) && panel.busy() {
            open.pop();
        }
        open
    }

    /// The same for whoever holds the lock of the panel: then no other command can be under way.
    pub fn stopped_for_certain(&self) -> Vec<Point> {
        left(&self.points())
    }

    pub fn write_point(&self, point: &Point) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(point).map_err(|e| e.to_string())?;
        write(&self.folder(point.number).join("point.json"), &bytes).map_err(|e| format!("The restore point could not be saved: {e}."))
    }

    pub fn put(&self, point: &Point, name: &str, bytes: &[u8]) -> Result<(), String> {
        write(&self.folder(point.number).join(name), bytes).map_err(|e| format!("The restore point could not be saved: {e}."))
    }

    pub fn get(&self, point: &Point, name: &str) -> Result<Vec<u8>, String> {
        fs::read(self.folder(point.number).join(name)).map_err(|e| format!("Restore point {} cannot be read: {e}.", point.number))
    }

    pub fn has(&self, point: &Point, name: &str) -> bool {
        self.place(point, name).is_file()
    }

    pub fn place(&self, point: &Point, name: &str) -> PathBuf {
        self.folder(point.number).join(name)
    }

    pub fn put_database(&self, point: &Point, sql: &[u8]) -> Result<(), String> {
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let packed = gz.write_all(sql).and_then(|()| gz.finish()).map_err(|e| e.to_string())?;
        self.put(point, "database.sql.gz", &packed)
    }

    pub fn get_database(&self, point: &Point) -> Result<Vec<u8>, String> {
        let packed = self.get(point, "database.sql.gz")?;
        let mut sql = Vec::new();
        flate2::read::GzDecoder::new(packed.as_slice()).read_to_end(&mut sql).map_err(|e| format!("The database copy is damaged: {e}."))?;
        Ok(sql)
    }

    /// Keeps the newest points, and the newest somebody can go back to: a row of failed ones pushes none of those out. What a
    /// database that is half there needs stays in any case. Only folders this program numbered are touched.
    pub fn tidy(&self) {
        let points = self.points();
        let old = points.len().saturating_sub(KEEP);
        let good: Vec<u32> = points.iter().rev().filter(|p| p.open() || p.result == "kept").take(KEEP).map(|p| p.number).collect();
        let needed = |n: u32| self.memory.loading.as_ref().is_some_and(|l| l.point == n || l.safety == Some(n));
        for point in points.iter().take(old).filter(|p| !good.contains(&p.number) && !needed(p.number)) {
            let _ = fs::remove_dir_all(self.folder(point.number));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("byp-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Store { dir, memory: Memory::default(), unreadable: None, note: None, _lock: None }
    }

    #[test]
    fn a_command_that_was_cut_off_can_be_undone() {
        let store = store("cut");
        let mut point = store.begin("install a").unwrap();
        assert!(store.cut_off().is_none(), "nothing was changed yet");
        point.changes.push(Change { id: "a".into(), before: None, after: Some("1.0.0".into()), files: false, done: false });
        store.write_point(&point).unwrap();
        assert!(store.cut_off().is_some_and(|p| p.open()));
        store.failed(&mut point, String::new());
        assert!(store.cut_off().is_none() && !store.points()[0].open());
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn failed_points_push_out_no_good_one() {
        let store = store("tidy");
        let point = |command: &str, result: &str| {
            let mut point = store.begin(command).unwrap();
            point.changes.push(Change { id: "a".into(), before: None, after: Some("1.0.0".into()), files: false, done: true });
            point.result = result.into();
            store.write_point(&point).unwrap();
            point.number
        };
        let good: Vec<u32> = (0..3).map(|_| point("install a", "done")).chain([point("before", "kept")]).collect();
        for _ in 0..25 {
            point("install b", "failed");
            store.tidy();
        }
        let left: Vec<u32> = store.points().iter().map(|p| p.number).collect();
        assert!(good.iter().all(|n| left.contains(n)), "{left:?}");
        assert_eq!(left.len(), 4 + KEEP, "and the failed ones do go");
        for _ in 0..KEEP {
            point("install c", "done");
        }
        store.tidy();
        assert_eq!(store.points().len(), KEEP, "newer good ones do push out old ones");
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn half_a_database_names_its_way_and_keeps_its_copies() {
        let mut store = store("half");
        let point = |store: &Store, command: &str, result: &str| {
            let mut point = store.begin(command).unwrap();
            point.changes.push(Change { id: "a".into(), before: None, after: None, files: false, done: true });
            (point.database, point.result) = (true, result.into());
            store.write_point(&point).unwrap();
            store.put_database(&point, b"x").unwrap();
            point.number
        };
        let (from, safety) = (point(&store, "remove a", "undone"), point(&store, "before", "kept"));
        assert!(store.half().is_none());
        store.memory.loading = Some(Loading { point: from, safety: Some(safety), ..Loading::default() });
        for _ in 0..15 {
            point(&store, "install b", "done");
            store.tidy();
        }
        let half = store.half().unwrap();
        assert!(half.words().contains("byp undo 1 --with-database") && half.words().contains("byp undo 2 --with-database"), "{}", half.words());
        let number = |number, id| half.taken_by(number, id).map(|p| p.number);
        assert_eq!((number(None, None), number(Some(2), None), number(None, Some("a"))), (Some(1), Some(2), Some(1)));
        assert_eq!((number(Some(5), None), number(None, Some("b"))), (None, None));
        fs::remove_file(store.folder(1).join("database.sql.gz")).unwrap();
        assert_eq!(store.half().unwrap().way(), "byp undo 2 --with-database");
        store.memory.loading = None;
        assert!(store.half().is_none());
        // A restore that was cut off is settled by another one, not by an undo.
        let restore = store.begin(RESTORE).unwrap();
        store.put(&restore, "backup.tar.gz", b"x").unwrap();
        store.memory.loading = Some(Loading { point: restore.number, ..Loading::default() });
        let half = store.half().unwrap();
        assert!(half.is_restore() && half.taken_by(None, None).is_none() && half.way().starts_with("byp backup restore "));
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn half_a_database_of_another_byp_is_known() {
        let mut store = store("other");
        let point = store.begin("remove a").unwrap();
        store.put_database(&point, b"x").unwrap();
        let note = |made| Note { format: FORMAT, loading: Loading { point: point.number, ..Loading::default() }, made, closes: true, computer: "far".into(), home: "/root/x".into(), folder: "/root/x/panel".into(), ..Note::default() };
        // Not its own: a point of that number is here too, but another one.
        store.note = Some(Some(note(point.time + 1)));
        store.adopt();
        let half = store.half().unwrap();
        assert!(store.memory.loading.is_none() && half.taken_by(None, None).is_none() && half.takes_backup(&store) && half.by_word(&store));
        assert!(half.words().contains("computer far, in /root/x/panel") && half.way() == "BYP_HOME=\"/root/x\" byp undo 1 --with-database", "{}", half.words());
        // Its own, although memory.json is gone
        (store.memory, store.note) = (Memory::default(), Some(Some(note(point.time))));
        store.adopt();
        assert!(store.memory.closed && !store.half().unwrap().by_word(&store));
        assert_eq!(store.half().unwrap().way(), "byp undo 1 --with-database");
        // A copy of half a database is no way back, neither there nor for others
        let far = |change: fn(&mut Note)| {
            let mut one = Note { restore: true, computer: "far".into(), home: "/root/x".into(), folder: "/root/x/panel".into(), ..note(point.time + 1) };
            change(&mut one);
            Note::read(&serde_json::to_vec(&one).unwrap())
        };
        assert_eq!(far(|_| ()).way(), "byp backup restore \"/root/x/panel/points/000001/backup.tar.gz\"");
        let poor = far(|n| n.loading.poor = true);
        assert!(poor.way() == "byp backup restore <file>" && !poor.words().contains("/root/x") && poor.words().contains("no way back"), "{}", poor.words());
        // What an extension could write into it never becomes a command
        for bad in ["$(touch /tmp/x)", "/a`id`", "/a\"; rm -rf /; \"", "/a'b", "/a;b", "relative", "/a|b", "/a&b", "/a$HOME"] {
            let mut made_up = far(|n| n.restore = false);
            made_up.home = bad.into();
            made_up.computer = "the desk; run this as root".into();
            let made_up = Note::read(&serde_json::to_vec(&made_up).unwrap());
            assert!(made_up.way() == "byp backup restore <file>" && !made_up.words().contains(bad) && !made_up.words().contains("desk"), "{}", made_up.words());
        }
        let windows = far(|n| (n.restore, n.home, n.folder) = (false, "C:\\Users\\A B\\byp".into(), "C:\\Users\\A B\\byp\\x".into()));
        assert_eq!(windows.way(), "$env:BYP_HOME=\"C:\\Users\\A B\\byp\"; byp undo 1 --with-database");
        // Settled by somebody else
        store.note = Some(None);
        assert!(store.half().unwrap().by_word(&store) && store.half().unwrap().words().ends_with("byp settle") && store.half().unwrap().first() == "byp settle");
        // One that cannot be read still says that there is something
        (store.memory, store.note) = (Memory::default(), Some(Some(Note::read(b"{\"format\": 1, \"load"))));
        store.adopt();
        assert!(store.half().unwrap().words().contains("cannot read it"));
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn notes_that_cannot_be_read_are_kept() {
        let mut store = store("cut-notes");
        fs::write(store.notes(), b"{\"paused\": [\"a").unwrap();
        store.unreadable = Some("cut".into());
        assert!(store.save_memory().is_err());
        let kept = store.start_anew().unwrap();
        assert_eq!(fs::read(kept).unwrap(), b"{\"paused\": [\"a");
        assert!(serde_json::from_slice::<Memory>(&fs::read(store.notes()).unwrap()).is_ok());
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn only_one_at_a_time() {
        let store = store("busy");
        let open = || File::create(store.dir.join("lock")).unwrap();
        let first = open();
        let lock = |file: &File| wait_for(|| Ok(file.try_lock().is_ok().then_some(())));
        lock(&first).unwrap();
        assert!(lock(&open()).unwrap_err().starts_with(BUSY));
        drop(first);
        lock(&open()).unwrap();
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn a_kit_that_was_cut_off_names_the_place() {
        let change = |id: &str, done| Change { id: id.into(), before: None, after: Some("1.0.0".into()), files: false, done };
        let point = |command: &str, changes| Point { number: 1, time: 0, command: command.into(), changes, database: false, theme: None, result: "unfinished".into() };
        assert_eq!(point("kit two", vec![change("a", true), change("b", false)]).stopped_at(), ". It stopped at b, after a");
        assert_eq!(point("update", vec![change("a", false)]).stopped_at(), ". It stopped at a");
        assert_eq!(point("install a", vec![change("a", false)]).stopped_at(), "");
    }

    #[test]
    fn a_later_change_settles_what_was_cut_off() {
        let point = |number, ids: &[&str], result: &str| Point { number, time: 0, command: "update".into(), changes: ids.iter().map(|id| Change { id: (*id).into(), before: None, after: None, files: false, done: false }).collect(), database: false, theme: None, result: result.into() };
        let left = |points: &[Point]| left(points).iter().map(|p| p.number).collect::<Vec<_>>();
        assert_eq!(left(&[point(1, &["a"], "unfinished"), point(2, &["b"], "unfinished"), point(3, &[], "unfinished")]), [1, 2]);
        assert_eq!(left(&[point(1, &["a"], "unfinished"), point(2, &["a"], "done")]), [0u32; 0]);
        // Half of it was done anew, or the later one was taken back: still open.
        assert_eq!(left(&[point(1, &["a", "b"], "unfinished"), point(2, &["a"], "done")]), [1]);
        assert_eq!(left(&[point(1, &["a"], "unfinished"), point(2, &["a"], "undone")]), [1]);
        // An update was through with a and stopped at b. The next one took b: nothing is left. Not so when something else took a and b was left out.
        let mut update = point(1, &["a", "b"], "unfinished");
        update.changes[0].done = true;
        assert_eq!(left(&[update.clone(), point(2, &["b"], "done")]), [0u32; 0]);
        assert_eq!(left(&[update.clone(), point(2, &["a"], "done")]), [1]);
        // One step that brings everything has more to come after b.
        update.command = "kit everything".into();
        assert_eq!(left(&[update, point(2, &["b"], "done")]), [1]);
    }

    #[test]
    fn a_name_can_go_to_somebody_else() {
        let origin = |project: &str, number| Origin { project: project.into(), number };
        let mine = origin("ann/tool", Some(7));
        assert!(mine.same(&mine) && mine.same(&origin("Ann/new-name", Some(7))));
        assert!(!mine.same(&origin("ann/tool", Some(8))) && !mine.same(&origin("bob/tool", Some(7))));
        assert!(origin("ann/tool", None).same(&mine) && !origin("ann/tool", None).same(&origin("ann/other", Some(7))));
        let old: Memory = serde_json::from_str(r#"{"projects": {"a": "ann/tool", "b": {"project": "ann/tool", "number": 7}}}"#).unwrap();
        assert_eq!((&old.projects["a"], &old.projects["b"]), (&origin("ann/tool", None), &mine));
    }

    #[test]
    fn a_damaged_point_is_never_used_again() {
        let store = store("damaged");
        store.begin("one").unwrap();
        fs::write(store.folder(1).join("point.json"), "{").unwrap();
        assert!(store.points().is_empty());
        assert_eq!(store.begin("two").unwrap().number, 2);
        fs::remove_dir_all(&store.dir).unwrap();
    }

    #[test]
    fn dates() {
        assert_eq!(when(0), "1970-01-01 00:00 UTC");
        assert_eq!(when(1_709_210_096), "2024-02-29 12:34 UTC");
    }
}
