//! One file with everything the panel needs to come back: database, keys, extensions and uploads.

use crate::ops::{Done, Look, Options, count, left_open, look_at};
use crate::package::{plain, valid_id};
use crate::panel::{Keys, Panel, Place, Secrets, Web, tables_in};
use crate::store::{self, Half, Loading, Origin, RESTORE, Store, now, when};
use crate::ui::{Dot, Ui};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tar::EntryType;

const FORMAT: u32 = 1;
const ABOUT: &str = "about.json";
const DATABASE: &str = "database.sql";
const KEYS: &str = "keys.json";
/// The panel's .env as it was. For people; a restore takes only the keys.
const ENV: &str = "panel.env";
const FOLDERS: &[&str] = &["extensions/", "public/assets/extensions/", "storage/app/"];

#[derive(Serialize, Deserialize)]
struct About {
    format: u32,
    panel: String,
    time: u64,
    /// Which extensions came from a project on GitHub. Nothing in backups from before it was kept.
    #[serde(default)]
    origins: Option<BTreeMap<String, Origin>>,
    /// Made while the database may have been only half there.
    #[serde(default)]
    half: bool,
}

struct Item {
    mode: u32,
    /// Nothing for a folder.
    bytes: Option<Vec<u8>>,
}

struct Backup {
    about: About,
    sql: Vec<u8>,
    keys: Keys,
    env: Vec<u8>,
    files: BTreeMap<String, Item>,
}

/// A path that stays in one of the three folders and reads the same everywhere.
fn inside(path: &str) -> bool {
    FOLDERS.iter().any(|f| path.starts_with(f)) && !path.contains(|c: char| c == '\\' || c.is_control()) && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// Reads the panel's own tar. Links and odd names are left out and counted, a restore would refuse them.
fn collect(tar: &[u8]) -> Result<(BTreeMap<String, Item>, usize), String> {
    let broken = |e: std::io::Error| format!("The panel's files could not be read: {e}.");
    let mut files: BTreeMap<String, Item> = BTreeMap::new();
    let mut left_out = 0;
    for entry in tar::Archive::new(tar).entries().map_err(broken)? {
        let mut entry = entry.map_err(broken)?;
        // "extensions/./good/x" is the same place as "extensions/good/x".
        let tidy = |raw: &[u8]| String::from_utf8(raw.to_vec()).ok().map(|p| p.trim_end_matches('/').replace("/./", "/"));
        let kind = entry.header().entry_type();
        let path = tidy(&entry.path_bytes());
        if kind.is_dir() && path.as_deref().is_some_and(|p| FOLDERS.iter().any(|f| f.trim_end_matches('/') == p.trim_end_matches("/."))) {
            continue;
        }
        let Some(path) = path.filter(|p| inside(p)) else {
            left_out += 1;
            continue;
        };
        let mode = entry.header().mode().map_err(broken)? & 0o777;
        let bytes = match kind {
            EntryType::Directory => None,
            EntryType::Regular | EntryType::Continuous => {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).map_err(broken)?;
                Some(bytes)
            }
            // The same file under a second name: keep it as a file of its own.
            EntryType::Link => match entry.link_name_bytes().and_then(|l| tidy(&l)).and_then(|l| files.get(&l)?.bytes.clone()) {
                Some(bytes) => Some(bytes),
                None => {
                    left_out += 1;
                    continue;
                }
            },
            _ => {
                left_out += 1;
                continue;
            }
        };
        files.insert(path, Item { mode, bytes });
    }
    Ok((files, left_out))
}

impl Backup {
    fn from_panel(panel: &Panel, store: &Store, version: &str, secrets: &Secrets) -> Result<(Self, usize), String> {
        let sql = panel.dump()?;
        if tables_in(&sql).len() < 10 {
            return Err("The panel has no tables yet, so there is nothing to keep. A new panel first needs: php artisan migrate --seed --force".into());
        }
        let (files, left_out) = collect(&panel.folders()?)?;
        let about = About { format: FORMAT, panel: version.into(), time: now(), origins: Some(store.memory.projects.clone()), half: false };
        Ok((Backup { about, sql, keys: secrets.keys.clone(), env: secrets.env.clone().into_bytes(), files }, left_out))
    }

    fn extensions(&self) -> BTreeSet<&str> {
        self.files.keys().filter_map(|p| p.strip_prefix("extensions/")?.split_once('/').map(|(id, _)| id)).filter(|id| valid_id(id)).collect()
    }

    fn uploads(&self) -> usize {
        self.files.iter().filter(|(path, item)| path.starts_with("storage/app/") && item.bytes.is_some() && !path.ends_with("/.gitignore")).count()
    }

    fn add_files<W: Write>(&self, tar: &mut tar::Builder<W>) -> std::io::Result<()> {
        for (path, item) in &self.files {
            match &item.bytes {
                Some(bytes) => add(tar, path, item.mode, EntryType::Regular, bytes)?,
                None => add(tar, &format!("{path}/"), item.mode, EntryType::Directory, &[])?,
            }
        }
        Ok(())
    }

    /// Only the three folders, for the panel to unpack.
    fn folders(&self) -> Result<Vec<u8>, String> {
        packed(|tar| self.add_files(tar))
    }

    fn pack(&self) -> Result<Vec<u8>, String> {
        let about = serde_json::to_vec_pretty(&self.about).map_err(|e| e.to_string())?;
        let keys = serde_json::to_vec_pretty(&self.keys).map_err(|e| e.to_string())?;
        packed(|tar| {
            for (name, bytes) in [(ABOUT, &about), (KEYS, &keys), (ENV, &self.env), (DATABASE, &self.sql)] {
                add(tar, name, 0o600, EntryType::Regular, bytes)?;
            }
            self.add_files(tar)
        })
    }

    /// Reads a backup and refuses everything `pack` would not have written.
    fn open(bytes: &[u8]) -> Result<Self, String> {
        // Unpacked to the end first: that also checks that nothing is missing or damaged.
        let mut all = Vec::new();
        flate2::read::GzDecoder::new(bytes).read_to_end(&mut all).map_err(|_| "This is not a backup made with byp backup, or it is damaged. Try another copy of it.")?;
        let broken = |_| "The backup is damaged. Try another copy of it.".to_string();
        let mut top: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut files = BTreeMap::new();
        for entry in tar::Archive::new(all.as_slice()).entries().map_err(broken)? {
            let mut entry = entry.map_err(broken)?;
            let raw = String::from_utf8_lossy(&entry.path_bytes()).into_owned();
            let odd = || format!("The backup holds something that does not belong there: {}. Nothing was changed. Use only backups you made yourself.", plain(&raw));
            let kind = entry.header().entry_type();
            let mode = entry.header().mode().map_err(broken)? & 0o777;
            let path = if kind.is_dir() { raw.strip_suffix('/').unwrap_or(&raw) } else { raw.as_str() };
            if !kind.is_file() && !kind.is_dir() {
                return Err(odd());
            }
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(broken)?;
            let twice = if kind.is_file() && [ABOUT, KEYS, ENV, DATABASE].contains(&path) {
                top.insert(path.into(), bytes).is_some()
            } else if inside(path) {
                files.insert(path.to_string(), Item { mode, bytes: kind.is_file().then_some(bytes) }).is_some()
            } else {
                return Err(odd());
            };
            if twice {
                return Err(odd());
            }
        }
        let mut take = |name: &str| top.remove(name).ok_or("This is not a complete backup made with byp backup. Try another copy of it.");
        let about: About = serde_json::from_slice(&take(ABOUT)?).map_err(|_| broken(std::io::ErrorKind::InvalidData.into()))?;
        if about.format != FORMAT {
            return Err("This backup was made by a newer byp. Update byp first.".into());
        }
        let keys: Keys = serde_json::from_slice(&take(KEYS)?).map_err(|_| broken(std::io::ErrorKind::InvalidData.into()))?;
        let (env, sql) = (take(ENV)?, take(DATABASE)?);
        if keys.app_key.is_empty() || tables_in(&sql).len() < 10 || !String::from_utf8_lossy(&sql[sql.len().saturating_sub(200)..]).contains("Dump completed") {
            return Err("The database in this backup is not complete. Try another copy of it.".into());
        }
        Ok(Backup { about: About { panel: plain(&about.panel), ..about }, sql, keys, env, files })
    }

    /// Puts everything in place while visitors see the maintenance page.
    /// When it fails the panel stays closed.
    fn load(&self, panel: &Panel, store: &mut Store, with_keys: bool, migrate: bool) -> Result<(), String> {
        store.close(panel)?;
        self.load_quietly(panel, with_keys, migrate)?;
        store.open_again(panel)
    }

    fn load_quietly(&self, panel: &Panel, with_keys: bool, migrate: bool) -> Result<(), String> {
        panel.put_folders(&self.folders()?)?;
        panel.restore(&self.sql)?;
        if with_keys {
            panel.put_secrets(&self.keys)?;
        }
        if migrate {
            panel.expect(&["migrate", "--seed", "--force"], true)?;
        }
        panel.expect(&["cache:clear"], true)?;
        // The worker keeps the old files and keys in memory until it starts again.
        panel.expect(&["queue:restart"], true)
    }
}

fn add<W: Write>(tar: &mut tar::Builder<W>, path: &str, mode: u32, kind: EntryType, bytes: &[u8]) -> std::io::Result<()> {
    let mut header = tar::Header::new_gnu();
    header.set_entry_type(kind);
    header.set_mode(mode);
    header.set_mtime(now());
    header.set_size(bytes.len() as u64);
    tar.append_data(&mut header, path, bytes)
}

fn packed(fill: impl FnOnce(&mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>) -> std::io::Result<()>) -> Result<Vec<u8>, String> {
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default()));
    fill(&mut tar).and_then(|()| tar.into_inner()).and_then(flate2::write::GzEncoder::finish).map_err(|e| format!("The backup could not be packed: {e}."))
}

/// `byteprint-backup-2026-12-22-185407.tar.gz`
fn file_name(time: u64) -> String {
    let digits = when(time).trim_end_matches(" UTC").replace(':', "").replace(' ', "-");
    format!("byteprint-backup-{digits}{:02}.tar.gz", time % 60)
}

fn size(bytes: usize) -> String {
    #[allow(clippy::cast_precision_loss)]
    let mb = bytes as f64 / 1_048_576.0;
    if mb < 0.1 { "under 0.1 MB".into() } else { format!("{mb:.1} MB") }
}

/// The folder for a backup: there already, and out of reach of the web server.
fn target(panel: &Panel, folder: &str) -> Result<PathBuf, String> {
    let wanted = Path::new(folder);
    let full = std::fs::canonicalize(wanted).ok().filter(|f| f.is_dir()).ok_or_else(|| format!("There is no folder {}. Make it first, or choose another one.", plain(folder)))?;
    if let Place::Host(dir) = &panel.place
        && std::fs::canonicalize(dir).is_ok_and(|panel| full.starts_with(panel))
    {
        return Err("This folder is part of the panel, so the backup could end up on the web. Choose another one, for example: byp backup /root".into());
    }
    Ok(wanted.into())
}

pub fn create(panel: &Panel, store: &Store, ui: &mut Ui, folder: Option<&str>, options: &Options) -> Done {
    let folder = target(panel, folder.unwrap_or("."))?;
    ui.busy("Copying the panel");
    let (version, secrets) = (panel.version()?, panel.secrets()?);
    if options.dry_run {
        let (files, _) = collect(&panel.folders()?)?;
        ui.quiet();
        let path = folder.join(file_name(now())).display().to_string();
        let held = Backup { about: About { format: FORMAT, panel: version, time: now(), origins: None, half: false }, sql: Vec::new(), keys: secrets.keys, env: Vec::new(), files };
        let (extensions, uploads) = (held.extensions().len(), held.uploads());
        ui.line(&format!("Would write {path} with the database, the keys, {} and {}. Nothing was written.", count(extensions, "extension"), count(uploads, "uploaded file")));
        return Ok(json!({"file": null, "would_write": path, "panel": held.about.panel, "extensions": extensions, "uploads": uploads}));
    }
    let (backup, left_out) = Backup::from_panel(panel, store, &version, &secrets)?;
    let bytes = backup.pack()?;
    // Read back before anybody relies on it.
    Backup::open(&bytes)?;
    let path = folder.join(file_name(backup.about.time));
    store::write_private(&path, &bytes).map_err(|e| format!("{} cannot be written: {e}. Choose another folder, or run byp with sudo.", path.display()))?;
    ui.step(Dot::Good, "Database", &count(tables_in(&backup.sql).len(), "table"));
    ui.step(Dot::Good, "Keys", "APP_KEY and HASHIDS_SALT, with the panel's .env");
    ui.step(Dot::Good, "Extensions", &count(backup.extensions().len(), "extension"));
    ui.step(Dot::Good, "Uploads", &count(backup.uploads(), "file"));
    if left_out > 0 {
        ui.step(Dot::Care, "Left out", &format!("{}, a backup holds only plain files", count(left_out, "link or odd name")));
    }
    if secrets.uploads != "local" {
        ui.step(Dot::Care, "Left out", "uploads of extensions, this panel keeps them on another disk (PTERODACTYL_EXTENSIONS_FILES_DISK)");
    }
    if matches!(panel.place, Place::Docker(_)) {
        ui.step(Dot::Care, "Left out", "your compose file with the panel's settings, keep a copy of it too");
    }
    ui.line("");
    ui.line(&ui.bold(&format!("{} ({})", path.display(), size(bytes.len()))));
    ui.line("It holds secrets: the panel's keys, passwords and everything about your users. Keep it on another machine, where only you can read it.");
    ui.line(&format!("Bring it back: {}", ui.cmd(&format!("byp backup restore {}", path.display()))));
    Ok(json!({"file": path.display().to_string(), "bytes": bytes.len(), "panel": backup.about.panel, "extensions": backup.extensions(), "uploads": backup.uploads(), "left_out": left_out}))
}

/// Whether the backup comes from a panel older than this one, so that its database has to catch up.
fn older(backup: &str, panel: &str) -> bool {
    semver::Version::parse(backup).ok().zip(semver::Version::parse(panel).ok()).is_some_and(|(b, p)| b < p)
}

/// Every question a restore needs. An answer that is missing stops it before anything is touched.
fn agree(ui: &Ui, question: &str, flag: &str, given: bool) -> Result<(), String> {
    if given || ui.ask(question) { Ok(()) } else { Err(format!("Nothing was changed. To agree without a question, add {flag}.")) }
}

pub fn restore(panel: &Panel, store: &mut Store, ui: &mut Ui, file: &str, options: &Options) -> Done {
    let half = store.half();
    if let Some(half) = half.as_ref().filter(|h| !h.takes_backup(store)) {
        return Err(half.words());
    }
    bring_back(panel, store, ui, file, half, options).map_err(|why| left_open(store, why))
}

fn bring_back(panel: &Panel, store: &mut Store, ui: &mut Ui, file: &str, half: Option<Half>, options: &Options) -> Done {
    ui.busy("Reading the backup");
    let bytes = std::fs::read(file).map_err(|e| format!("{} cannot be read: {e}.", plain(file)))?;
    let backup = Backup::open(&bytes)?;
    let version = panel.version()?;
    let secrets = panel.secrets()?;
    let from = when(backup.about.time);
    ui.step(Dot::Good, "Backup", &format!("complete, from {from}, panel {}", backup.about.panel));

    let other_version = backup.about.panel != version;
    let migrate = older(&backup.about.panel, &version);
    let other_keys = backup.keys != secrets.keys;
    if other_version {
        ui.step(Dot::Care, "Version", &format!("the backup is from panel {}, this is {version}", backup.about.panel));
    }
    let foreign = panel.foreign_files();
    if foreign > 0 {
        return Err(format!("{} the panel may not write, so nothing was changed. Fix that first: byp doctor --fix", count(foreign, "file")));
    }
    // Keys set outside win over the file, so writing the file would change nothing.
    let fixed: Vec<&str> = secrets.fixed.iter().map(String::as_str).filter(|n| if *n == "APP_KEY" { backup.keys.app_key != secrets.keys.app_key } else { backup.keys.salt != secrets.keys.salt }).collect();
    if !fixed.is_empty() {
        return Err(format!("{} of this panel is not the one of the backup, and it is set outside the panel, in the compose file or service. Nothing was changed. \
            Put the value from {KEYS} in the backup there, start the panel again and repeat this. To see it: tar -xzOf {} {KEYS}", fixed.join(" and "), plain(file)));
    }

    let extensions = backup.extensions();
    let names = if extensions.is_empty() { "none".to_string() } else { extensions.iter().copied().collect::<Vec<_>>().join(", ") };
    ui.line("");
    ui.line(&ui.bold(&format!("This panel goes back to {from}. Overwritten:")));
    ui.line("  the whole database: users, servers, nodes, settings, everything saved since then is lost");
    ui.line(&format!("  all extensions and their page files, afterwards you have: {names}"));
    ui.line(&format!("  everything in storage/app: uploads, logo, pictures, afterwards {}", count(backup.uploads(), "file")));
    if other_keys {
        ui.line("  APP_KEY and HASHIDS_SALT in the panel's .env");
    }
    ui.line("Not touched: the panel's own files, the files of the game servers, and every other line of .env.");
    let where_from = match (&panel.place, secrets.environment_only) {
        (Place::Docker(_), true) => "Address, database, cache and mail stay as they are in your compose file (APP_ENVIRONMENT_ONLY is true).",
        (Place::Host(_), true) => "Address, database, cache and mail stay as they are in .env (APP_ENVIRONMENT_ONLY is true).",
        (_, false) => "Database and cache stay as they are here. Name, address and mail saved in the admin area come from the backup.",
    };
    ui.line(where_from);
    ui.line("");
    let summary = json!({"from": backup.about.time, "panel": backup.about.panel, "extensions": extensions, "uploads": backup.uploads(), "other_version": other_version, "other_key": other_keys});
    if options.dry_run {
        ui.line("Nothing was changed.");
        return Ok(json!({"changed": false, "backup": summary}));
    }
    if other_version {
        ui.line(&if migrate {
            "The backup is older. Its database is brought to this version with the panel's own migrations.".to_string()
        } else {
            format!("This panel may not understand that database. Better: put panel {} here first.", backup.about.panel)
        });
        agree(ui, "Use a backup of another panel version?", "--other-version", options.other_version)?;
    }
    if other_keys {
        ui.line("The backup was made with other keys. Without them the panel cannot read the passwords and tokens in that database, so it has to use them from now on. Everybody signs in again.");
        agree(ui, "Replace APP_KEY and HASHIDS_SALT of this panel?", "--with-key", options.with_key)?;
    }
    if backup.about.half {
        ui.line("byp made this copy while the panel's database may have been only half there. Users, servers or settings can be missing in it.");
        agree(ui, "Use a copy that may hold half a database?", "--half", options.half)?;
    }
    agree(ui, "Overwrite this panel with the backup?", "--yes", options.yes)?;

    panel.takes_database()?;
    // A panel that does not answer at all can still be brought back.
    let look = look_at(panel, ui).ok();
    ui.busy("Making a fresh backup first");
    // After a restore that was cut off, what is there now is half of something. The panel from before it is the one to keep then.
    // Unless the panel's note about it is gone: then another byp may have settled it, and what is there now may be whole and newer.
    let was_half = half.is_some();
    let gone = half.as_ref().is_some_and(|h| h.gone).then(|| store.memory.loading.clone()).flatten();
    let earlier = half.and_then(|h| h.point_of_restore(store));
    let kept_then = earlier.as_ref().filter(|_| gone.is_none()).and_then(|p| Backup::open(&store.get(p, "backup.tar.gz").ok()?).ok());
    // Half a database is kept too, but nobody is sent back to it.
    let doubtful = was_half && kept_then.is_none();
    let poor = doubtful && gone.is_none();
    let mut safety = match kept_then {
        Some(before) => before,
        None => Backup::from_panel(panel, store, &version, &secrets).map_err(|why| format!("No fresh backup could be made, so nothing was changed. {why}"))?.0,
    };
    safety.about.half |= doubtful;
    let mut point = store.begin(RESTORE)?;
    store.put(&point, "backup.tar.gz", &safety.pack()?).map_err(|why| store.failed(&mut point, format!("{why} Nothing was changed.")))?;
    let kept = store.place(&point, "backup.tar.gz").display().to_string();
    // Noted before the first change. If this is cut off, every command knows it and names the way.
    let loading = Loading { point: point.number, poor, ..Loading::default() };
    store.loading(panel, &point, loading).map_err(|why| store.failed(&mut point, why))?;
    ui.step(Dot::Good, "Safety", &format!("the panel as it {} is in {kept}", if doubtful { "is now, perhaps with half a database," } else if earlier.is_some() { "was before the restore that was cut off" } else { "is now" }));
    if let Some(mut earlier) = earlier {
        store.keep(&mut earlier)?;
    }

    ui.busy("Putting the backup in place");
    let worse = backup.load(panel, store, other_keys, migrate).and_then(|()| {
        ui.busy("Making sure the panel runs");
        settled(panel, look.as_ref())
    });
    if let Err(why) = worse {
        ui.step(Dot::Bad, "Restore", &why);
        if poor {
            return Err(format!("The panel does not run with that backup: {}. Try another one.", why.trim_end_matches('.')));
        }
        ui.busy("Going back");
        safety.load(panel, store, other_keys, false).map_err(|e| format!("Going back failed too: {}. The panel as it was is in {kept}. Bring it back with byp backup restore {kept}", e.trim_end_matches('.')))?;
        store.whole(panel)?;
        if gone.is_some() {
            // Nobody said yet that this one is whole.
            store.memory.loading = gone;
            store.save_memory()?;
        }
        point.result = "failed".into();
        store.write_point(&point)?;
        ui.step(Dot::Care, "Panel", "as it was before the restore");
        return Err(format!("The backup was not kept, because the panel does not run with it: {}.", why.trim_end_matches('.')));
    }
    store.whole(panel)?;
    store.keep(&mut point)?;
    ui.step(Dot::Good, "Restored", "database, extensions and uploads");
    if other_keys {
        ui.step(Dot::Good, "Keys", "APP_KEY and HASHIDS_SALT are the ones of the backup");
    }
    // What byp remembered belongs to the panel from before.
    let files = panel.files()?;
    store.memory.prints.retain(|id, print| files.get(id).is_some_and(|f| crate::package::content_hash(f) == *print));
    match &backup.about.origins {
        Some(origins) => store.memory.projects.clone_from(origins),
        // An older backup does not say. What is not in it any more has no place to be updated from either.
        None => store.memory.projects.retain(|id, _| files.contains_key(id)),
    }
    store.memory.paused.clear();
    store.memory.theme = None;
    store.save_memory()?;
    store.tidy();
    ui.step(Dot::Good, "Panel", "running");
    ui.line(&ui.bold(&format!("Your panel is back to {from}.")));
    if !poor {
        ui.line(&format!("Changed your mind? {}", ui.cmd(&format!("byp backup restore {kept}{}", if doubtful { " --half" } else { "" }))));
    }
    Ok(json!({"changed": true, "backup": summary, "before": kept}))
}

/// The panel has to answer after a restore, whatever it did before.
fn settled(panel: &Panel, before: Option<&Look>) -> Result<(), String> {
    // PHP looks at changed files only every two seconds.
    std::thread::sleep(Duration::from_secs(3));
    let after = Look::new(panel)?;
    if after.state.crashed {
        return Err("the panel's own commands stop early".into());
    }
    if after.state.closed {
        return Ok(()); // Its owner had closed it, so nobody can open a page to look at.
    }
    match after.web {
        Web::Broken(why) => Err(why),
        // It answered before and does not now.
        Web::Unknown(why) if before.is_some_and(|b| b.web == Web::Fine) => Err(why),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Backup {
        let sql = (0..12).map(|n| format!("CREATE TABLE `t{n}` (\n")).collect::<String>() + "-- Dump completed\n";
        let files = [("extensions/good", 0o755, None), ("extensions/good/a.php", 0o640, Some("a")), ("storage/app/private/.gitignore", 0o644, Some("*")), ("storage/app/private/x.png", 0o600, Some("x"))];
        Backup {
            about: About { format: FORMAT, panel: "2.0.0".into(), time: 0, origins: None, half: false },
            sql: sql.into_bytes(),
            keys: Keys { app_key: "base64:test".into(), salt: "salt".into() },
            env: b"APP_KEY=x\n".to_vec(),
            files: files.into_iter().map(|(p, mode, b)| (p.to_string(), Item { mode, bytes: b.map(|b| b.as_bytes().to_vec()) })).collect(),
        }
    }

    fn with(extra: impl FnOnce(&mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>)) -> Result<Backup, String> {
        let good = sample();
        Backup::open(&packed(|tar| {
            add(tar, ABOUT, 0o600, EntryType::Regular, &serde_json::to_vec(&good.about).unwrap())?;
            add(tar, KEYS, 0o600, EntryType::Regular, &serde_json::to_vec(&good.keys).unwrap())?;
            add(tar, ENV, 0o600, EntryType::Regular, &good.env)?;
            add(tar, DATABASE, 0o600, EntryType::Regular, &good.sql)?;
            extra(tar);
            Ok(())
        }).unwrap())
    }

    /// Writes a name the tar crate itself would refuse.
    fn raw(tar: &mut tar::Builder<flate2::write::GzEncoder<Vec<u8>>>, name: &str, kind: EntryType) {
        let mut header = tar::Header::new_old();
        header.as_old_mut().name[..name.len()].copy_from_slice(name.as_bytes());
        header.set_entry_type(kind);
        header.set_mode(0o644);
        header.set_size(0);
        header.set_cksum();
        tar.append(&header, &[][..]).unwrap();
    }

    #[test]
    fn a_backup_reads_back_the_same() {
        let back = Backup::open(&sample().pack().unwrap()).unwrap();
        assert_eq!((back.about.panel.as_str(), back.keys.app_key.as_str(), back.uploads()), ("2.0.0", "base64:test", 1));
        assert_eq!(back.extensions().into_iter().collect::<Vec<_>>(), ["good"]);
        assert_eq!((back.files["extensions/good/a.php"].mode, back.files["extensions/good/a.php"].bytes.as_deref()), (0o640, Some(&b"a"[..])));
        assert!(back.files["extensions/good"].bytes.is_none());
        let long = format!("storage/app/{}/file", "x".repeat(180));
        let mut wide = sample();
        wide.files.insert(long.clone(), Item { mode: 0o644, bytes: Some(vec![1]) });
        assert!(Backup::open(&wide.pack().unwrap()).unwrap().files.contains_key(&long));
    }

    #[test]
    fn refuses_odd_paths_and_links() {
        assert!(with(|_| {}).is_ok());
        for bad in ["../x", "/etc/passwd", "extensions/../../x", "extensions/a/./b", "extensions//x", "extensions/a\\b", "bootstrap/app.php", "extensions", "storage/logs/x", "storage/app/a\nb", DATABASE] {
            assert!(with(|tar| raw(tar, bad, EntryType::Regular)).is_err(), "{bad}");
        }
        for kind in [EntryType::Symlink, EntryType::Link, EntryType::Fifo, EntryType::Char] {
            assert!(with(|tar| raw(tar, "extensions/good/x", kind)).is_err(), "{kind:?}");
        }
    }

    #[test]
    fn refuses_what_is_cut_off_or_not_a_backup() {
        let bytes = sample().pack().unwrap();
        assert!(Backup::open(&bytes[..bytes.len() - 20]).is_err());
        assert!(Backup::open(b"hello").is_err());
        let mut half = sample();
        half.sql.truncate(100);
        assert!(Backup::open(&half.pack().unwrap()).is_err());
        let mut newer = sample();
        newer.about.format = 2;
        assert!(Backup::open(&newer.pack().unwrap()).err().unwrap().contains("newer byp"));
    }

    #[test]
    fn collects_plain_files_and_counts_the_rest() {
        let mut tar = tar::Builder::new(Vec::new());
        add(&mut tar, "extensions/./", 0o755, EntryType::Directory, &[]).unwrap();
        add(&mut tar, "extensions/./good/a", 0o644, EntryType::Regular, b"a").unwrap();
        let mut link = tar::Header::new_gnu();
        link.set_size(0);
        link.set_mode(0o644);
        link.set_entry_type(EntryType::Link);
        tar.append_link(&mut link, "extensions/./good/b", "extensions/./good/a").unwrap();
        link.set_entry_type(EntryType::Symlink);
        tar.append_link(&mut link, "extensions/./good/c", "/etc/passwd").unwrap();
        let (files, left_out) = collect(&tar.into_inner().unwrap()).unwrap();
        assert_eq!(files.keys().collect::<Vec<_>>(), ["extensions/good/a", "extensions/good/b"]);
        assert_eq!((files["extensions/good/b"].bytes.as_deref(), left_out), (Some(&b"a"[..]), 1));
    }

    #[test]
    fn small_things() {
        assert_eq!(file_name(1_709_210_096), "byteprint-backup-2024-02-29-123456.tar.gz");
        assert!(older("2.0.0", "2.1.0") && older("2.0.0-beta.1", "2.0.0") && !older("2.1.0", "2.0.0") && !older("canary", "2.0.0"));
    }
}
