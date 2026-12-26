//! Everything in one step: the section, the theme and the extensions of the list, behind one restore point.

use crate::admin;
use crate::directory::{Directory, Entry};
use crate::ops::{self, Done, Look, Options, count};
use crate::package::{Package, content_hash, design};
use crate::panel::{Panel, State};
use crate::store::{Change, Point, Store};
use crate::ui::{Dot, Ui};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const LIST: &str = "https://raw.githubusercontent.com/byteprinthq/list/main/list.json";
/// The name of the kit that is simply all of the list.
pub const ALL: &str = "everything";
/// Downloads at the same time. More gain nothing and look like an attack to a small host.
const AT_ONCE: usize = 6;
/// So many are installed by one start of the panel's command line.
const AT_A_TIME: usize = 8;
/// Memory that has to be free besides what the panel uses now, in MB.
const MEMORY: u64 = 200;
/// Room for the copy of the database, the logs and the panel itself, besides three times the packages, in MB.
const ROOM: u64 = 300;

pub type Left = Vec<(String, String)>;

/// Installs the extensions of the list, or of one kit, on a panel. With `section` Byteprint's own page comes first.
pub fn run(panel: &Panel, store: &mut Store, ui: &mut Ui, section: bool, options: &Options) -> Done {
    let kit = options.kit.as_deref().unwrap_or(ALL);
    ui.busy("Asking for the extension list");
    let list = match Directory::load(Some(options.directory.as_deref().unwrap_or(LIST))) {
        Ok(list) => list,
        Err(why) if section => {
            let done = ops::install_package(panel, store, ui, admin::package()?, ops::Source::Own, options)?;
            ui.step(Dot::Care, "Missing", &format!("the extensions and the theme Roost, because {why}"));
            ui.line(&format!("Get them when the list can be reached: {}", ui.cmd(&format!("byp kit {kit}"))));
            return Ok(json!({"section": done, "installed": [], "missing": why}));
        }
        Err(why) => return Err(why),
    };
    let look = ops::look_at(panel, ui)?;
    look.healthy()?;
    let mut left = Left::new();
    let look_kept = admin::kept(options.no_theme, &look.state.theme, look.state.extensions.contains_key(admin::ROOST), store.points().iter().map(|p| p.command.as_str()));
    let entries = chosen(panel, &list, &look.state, kit, look_kept.is_none(), &mut left)?;
    if entries.is_empty() && !section {
        ui.line("You already have everything in it.");
        return Ok(json!({"installed": []}));
    }

    let mut packages = fetch(ui, &list, &entries, &mut left);
    // What a kit does not name but its extensions need comes along, as with byp install. Each round can bring new needs.
    loop {
        let have = |id: &str| look.state.extensions.contains_key(id) || packages.iter().any(|p| p.manifest.id == id) || left.iter().any(|(l, _)| l == id);
        let needed: BTreeSet<String> = packages.iter().flat_map(|p| p.manifest.requires.extensions.keys()).filter(|id| !have(id)).cloned().collect();
        let more = if needed.is_empty() { Vec::new() } else { fitting(panel, &list, &look.state, needed.iter().map(String::as_str), &mut left)? };
        if more.is_empty() {
            break;
        }
        packages.extend(fetch(ui, &list, &more, &mut left));
    }
    let mut packages: Vec<Package> = packages.into_iter().filter(|p| {
        // Only a theme may change the look, and it is not shown before the end.
        let fine = p.manifest.is_theme() || options.allow_design || design(&p.manifest, &p.files).repaints.is_empty();
        if !fine {
            left.push((p.manifest.id.clone(), "it would change how your panel looks".into()));
        }
        fine
    }).collect();
    if section {
        packages.insert(0, admin::package()?);
    }
    let packages = in_order(&look.state, packages, &mut left);
    for (id, why) in &left {
        ui.step(Dot::Care, "Left out", &format!("{id}: {why}"));
    }
    if packages.is_empty() {
        return Err("Nothing could be installed. Your panel is as it was.".into());
    }
    let theme = packages.iter().find(|p| p.manifest.id == admin::ROOST).filter(|_| look_kept.is_none()).map(|p| p.manifest.id.clone());
    let others = packages.iter().filter(|p| p.manifest.id != admin::ID && !p.manifest.is_theme()).count();

    // Three lines before anything happens: what comes, what it takes, the way back.
    let bytes: u64 = packages.iter().map(|p| p.archive.len() as u64 + 2 * p.files.values().map(|f| f.len() as u64).sum::<u64>()).sum();
    let need = (bytes >> 20) + ROOM;
    let memory = MEMORY + 4 * packages.len() as u64;
    let room = panel.room();
    ui.line("");
    ui.line(&format!("{} {}{}{}.", ui.bold("What comes:"), if section { "the page Byteprint, " } else { "" }, count(others, "extension"), if theme.is_some() { " and the theme Roost, which everybody then sees" } else { "" }));
    ui.line(&format!("{} {need} MB of disk{}, and {memory} MB of free memory{} while it works.", ui.bold("What it takes:"), said(room.disk), said(room.memory)));
    ui.line(&format!("{} {} takes all of it back.", ui.bold("The way back:"), ui.cmd("byp undo")));
    if let Some(why) = &look_kept {
        ui.line(&ui.soft(&format!("{why} Roost later: byp theme roost")));
    }
    enough(room.disk, need, "disk space")?;
    enough(room.memory, memory, "free memory")?;
    if options.dry_run {
        ui.line(&format!("Would install {}. Nothing was changed.", packages.iter().map(|p| p.manifest.id.as_str()).collect::<Vec<_>>().join(", ")));
        return Ok(json!({"would_install": packages.iter().map(|p| &p.manifest.id).collect::<Vec<_>>(), "left_out": left, "disk": need, "memory": memory}));
    }
    if ui.can_ask() && !options.yes && !ui.ask("Install all of it?") {
        return Err("Nothing was changed. Only the tool: byp admin --only-tool".into());
    }

    let known: BTreeSet<String> = list.newest().iter().map(|e| e.id.clone()).collect();
    let done = put(panel, store, ui, look, &packages, kit, theme.as_deref(), &mut left)?;
    if kit == ALL {
        store.memory.everything = Some(known);
        store.save_memory()?;
    }
    ui.line("");
    ui.line(&ui.bold(&format!("{} running.", if done.len() == 1 { "One extension is".into() } else { format!("{} extensions are", done.len()) })));
    ui.line("Open your panel: Admin, Byteprint. Everything is there, with its settings.");
    for (id, why) in &left {
        ui.line(&format!("{} {id}: {why}", ui.soft("Not installed:")));
    }
    ui.line(&format!("Changed your mind? {}{}", ui.cmd("byp undo"), if theme.is_some() { format!(". Only the look from before: {}", ui.cmd("byp theme classic")) } else { String::new() }));
    Ok(json!({"installed": done, "left_out": left, "changed": true}))
}

fn said(mb: Option<u64>) -> String {
    mb.map_or(String::new(), |mb| format!(" ({} are free)", if mb >= 1024 { format!("{} GB", mb / 1024) } else { format!("{mb} MB") }))
}

fn enough(have: Option<u64>, need: u64, what: &str) -> Result<(), String> {
    match have {
        Some(have) if have < need => Err(format!("There is too little {what}: {have} MB, and this takes {need}. Nothing was changed. Fewer extensions: byp admin --kit starter, or byp admin --only-tool")),
        _ => Ok(()),
    }
}

/// What of the list is meant and not there yet, with what it needs.
fn chosen(panel: &Panel, list: &Directory, state: &State, kit: &str, theme: bool, left: &mut Left) -> Result<Vec<Entry>, String> {
    let ids: Vec<String> = if kit == ALL {
        list.newest().into_iter().filter(|e| !e.is_theme()).map(|e| e.id.clone()).collect()
    } else {
        list.kits.iter().find(|k| k.id == kit).ok_or_else(|| format!("There is no kit called {}. See byp kit.", crate::package::plain(kit)))?.extensions.clone()
    };
    fitting(panel, list, state, ids.iter().map(String::as_str).chain(theme.then_some(admin::ROOST)), left)
}

/// The entries of the list with these names that are not there yet and are made for this panel.
fn fitting<'a>(panel: &Panel, list: &Directory, state: &State, ids: impl Iterator<Item = &'a str>, left: &mut Left) -> Result<Vec<Entry>, String> {
    let wanted: Vec<&Entry> = ids.filter(|id| !state.extensions.contains_key(*id)).filter_map(|id| {
        if state.invalid.contains_key(id) {
            left.push((id.into(), format!("something the panel cannot read lies there under its name. Take it out, with a copy: byp remove {id}")));
            return None;
        }
        list.need(id).map_err(|why| left.push((id.into(), why))).ok()
    }).collect();
    let rules: Vec<String> = wanted.iter().map(|e| e.panel.clone().unwrap_or_else(|| "*".into())).collect();
    let fits = if rules.is_empty() { Vec::new() } else { panel.fits(&state.version, &rules)? };
    Ok(wanted.into_iter().zip(fits).filter(|(e, fits)| {
        if !fits {
            left.push((e.id.clone(), format!("it is not made for panel {}", state.version)));
        }
        *fits
    }).map(|(e, _)| e.clone()).collect())
}

/// Downloads a few at a time. The address and the checksum come from the list, so GitHub's counted interface is never asked.
fn fetch(ui: &mut Ui, list: &Directory, entries: &[Entry], left: &mut Left) -> Vec<Package> {
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let got: Mutex<BTreeMap<usize, Result<Package, String>>> = Mutex::default();
    ui.busy(&format!("Downloading {}", count(entries.len(), "extension")));
    std::thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(entries.len()) {
            scope.spawn(|| {
                while let Some((n, entry)) = Some(next.fetch_add(1, Ordering::Relaxed)).and_then(|n| Some((n, entries.get(n)?))) {
                    // One lost connection among forty is nothing special.
                    let one = ops::listed(list, entry, &entry.id).or_else(|_| ops::listed(list, entry, &entry.id));
                    got.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(n, one);
                    done.fetch_add(1, Ordering::Relaxed);
                }
            });
        }
    });
    let mut all = Vec::new();
    for (n, one) in got.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner) {
        match one {
            Ok(package) => all.push(package),
            Err(why) => left.push((entries[n].id.clone(), why)),
        }
    }
    ui.step(Dot::Good, "Download", &format!("{}, every checksum is right", count(all.len(), "extension")));
    all
}

/// Whatever is needed comes first. What needs something that is not to be had stays away, and so does what needs that.
fn in_order(state: &State, mut packages: Vec<Package>, left: &mut Left) -> Vec<Package> {
    let on = |id: &str| state.extensions.get(id).is_some_and(|e| e.enabled);
    let mut order: Vec<Package> = Vec::new();
    loop {
        let ready = packages.iter().position(|p| p.manifest.requires.extensions.keys().all(|id| on(id) || order.iter().any(|o| o.manifest.id == *id)));
        match ready {
            Some(n) => order.push(packages.remove(n)),
            None => break,
        }
    }
    for p in packages {
        let missing: Vec<String> = p.manifest.requires.extensions.keys().filter(|id| !on(id) && !order.iter().any(|o| o.manifest.id == **id)).map(|id| crate::package::plain(id)).collect();
        left.push((p.manifest.id, format!("it needs {}", missing.join(", "))));
    }
    order
}

/// The change itself: one point, one copy of the database, and one look at the panel afterwards.
#[allow(clippy::too_many_arguments)]
fn put(panel: &Panel, store: &mut Store, ui: &mut Ui, look: Look, packages: &[Package], kit: &str, theme: Option<&str>, left: &mut Left) -> Result<Vec<String>, String> {
    let command = format!("kit {kit}");
    let mut point = store.begin(&command)?;
    let ids: Vec<&str> = packages.iter().map(|p| p.manifest.id.as_str()).collect();
    ui.busy("Copying the database");
    ops::save_database(panel, store, &mut point).map_err(|why| store.failed(&mut point, why))?;
    // Something can lie there under a name without being installed. That is kept, and goes the careful way.
    let lying = panel.lying(&ids).map_err(|why| store.failed(&mut point, why))?;
    let (careful, packages): (Vec<&Package>, Vec<&Package>) = packages.iter().partition(|p| lying.contains(&p.manifest.id));
    for p in &careful {
        left.push((p.manifest.id.clone(), format!("something lies there under its name already. By itself, with a copy: byp install {}", p.manifest.id)));
    }
    point.changes = packages.iter().map(|p| Change { id: p.manifest.id.clone(), before: None, after: Some(p.manifest.version.clone()), files: false, done: false }).collect();
    store.write_point(&point)?;
    ui.step(Dot::Good, "Restore", "point saved, with the database");

    let folder = panel.stage_all(&packages.iter().map(|p| (p.manifest.id.as_str(), p.archive.as_slice())).collect::<Vec<_>>()).map_err(|why| store.failed(&mut point, why))?;
    let mut bad: BTreeMap<String, String> = BTreeMap::new();
    for (n, some) in packages.chunks(AT_A_TIME).enumerate() {
        ui.busy(&format!("Installing, {} of {}", n * AT_A_TIME, packages.len()));
        let commands: Vec<Vec<String>> = some.iter().map(|p| ["p:extension:install", &format!("{folder}/{}.byp", p.manifest.id), "--replace", "--enable"].map(String::from).to_vec()).collect();
        for (p, said) in some.iter().zip(panel.many(&commands)) {
            if let Err(why) = said {
                bad.insert(p.manifest.id.clone(), why);
            }
        }
    }
    panel.unstage(&folder);

    ui.busy("Making sure the panel runs");
    let own: Vec<&str> = packages.iter().map(|p| p.manifest.id.as_str()).collect();
    let (mut state, mut worse) = look.compare(panel, ui, &own)?;
    for id in ops::skipped(panel, &state).into_iter().filter(|id| own.contains(&id.as_str())) {
        let why = state.extensions.get(&id).map(|e| format!("it does not start, \"{}\"", e.error)).unwrap_or_default();
        bad.entry(id).or_insert(why);
    }
    if !bad.is_empty() {
        ui.busy("Taking out what did not work");
        take_out(panel, store, &mut point, &bad, &state)?;
        (state, worse) = look.compare(panel, ui, &own)?;
    }
    if let Some(why) = worse {
        // Which one it was is not to be seen from here. All of them out again, then one after the other.
        ui.step(Dot::Care, "Again", &format!("together {why}, so they go in one after the other. That takes longer"));
        let all: BTreeMap<String, String> = point.changes.iter().map(|c| (c.id.clone(), String::new())).collect();
        take_out(panel, store, &mut point, &all, &state)?;
        point.result = "failed".into();
        store.write_point(&point)?;
        let again: Vec<Package> = packages.iter().filter(|p| !bad.contains_key(&p.manifest.id)).map(|p| Package { manifest: p.manifest.clone(), files: p.files.clone(), archive: p.archive.clone() }).collect();
        let (done, failed) = ops::one_by_one(panel, store, ui, look, &command, &again)?;
        left.extend(failed);
        point = store.points().pop().ok_or("The restore point is gone.")?;
        point.changes.retain(|c| done.contains(&c.id));
    }
    left.extend(bad);
    for change in &mut point.changes {
        change.done = true;
        if let Some(p) = packages.iter().find(|p| p.manifest.id == change.id) {
            store.memory.prints.insert(change.id.clone(), content_hash(&p.files));
        }
    }
    store.save_memory()?;
    let done: Vec<String> = point.changes.iter().map(|c| c.id.clone()).collect();
    point.result = if done.is_empty() { "failed" } else { "done" }.into();
    store.write_point(&point)?;
    ui.step(Dot::Good, "Install", &format!("{} running", if done.len() == 1 { "one extension is".into() } else { format!("{} extensions are", done.len()) }));
    if let Some(theme) = theme.filter(|t| done.iter().any(|id| id == t)) {
        ui.busy("Changing the look");
        match wear(panel, store, ui, &mut point, theme) {
            Ok(()) => ui.step(Dot::Good, "Theme", &format!("everyone sees {theme} now")),
            Err(why) => ui.step(Dot::Care, "Theme", &format!("your panel keeps its look, because {why}")),
        }
    }
    store.tidy();
    Ok(done)
}

/// Shows the theme, and goes back to the look from before when the panel does not like it.
fn wear(panel: &Panel, store: &Store, ui: &mut Ui, point: &mut Point, theme: &str) -> Result<(), String> {
    let before = Look::new(panel)?;
    point.theme = Some(before.state.theme.clone());
    store.write_point(point)?;
    let why = match panel.wear(theme, false).and_then(|()| before.compare(panel, ui, &[theme])) {
        Ok((state, None)) if state.theme_problem.is_none() => return Ok(()),
        Ok((state, worse)) => worse.or(state.theme_problem).unwrap_or_default(),
        Err(why) => why,
    };
    panel.wear(&before.state.theme, true)?;
    point.theme = None;
    store.write_point(point)?;
    Err(why)
}

/// Takes out some of what was just put in, the last first, because one can need another.
fn take_out(panel: &Panel, store: &Store, point: &mut Point, which: &BTreeMap<String, String>, state: &State) -> Result<(), String> {
    let gone: Vec<Change> = point.changes.iter().rev().filter(|c| which.contains_key(&c.id)).cloned().collect();
    remove_many(panel, &gone.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), state);
    let now = panel.state()?;
    for change in &gone {
        ops::put_back(panel, store, point, change, &now)?;
        point.changes.retain(|c| c.id != change.id);
        store.write_point(point)?;
    }
    Ok(())
}

/// The quick way out for several. What it does not manage, the careful way does afterwards.
pub fn remove_many(panel: &Panel, ids: &[&str], state: &State) {
    let mut commands: Vec<Vec<String>> = Vec::new();
    for id in ids.iter().filter(|id| **id != state.theme) {
        let Some(e) = state.extensions.get(*id) else { continue };
        if e.enabled {
            commands.push(vec!["p:extension:disable".into(), (*id).into()]);
        }
        commands.push(vec!["p:extension:remove".into(), (*id).into()]);
    }
    for some in commands.chunks(2 * AT_A_TIME) {
        panel.many(some);
    }
}

/// For `byp update`: what is new in the list since this panel took everything. Empty for every other panel.
pub fn fresh(panel: &Panel, store: &Store, list: &Directory, state: &State) -> Vec<Entry> {
    let Some(known) = &store.memory.everything else { return Vec::new() };
    let new: Vec<&Entry> = list.newest().into_iter().filter(|e| !e.is_theme() && !known.contains(&e.id) && !state.extensions.contains_key(&e.id) && !state.invalid.contains_key(&e.id)).collect();
    if new.is_empty() {
        return Vec::new();
    }
    let rules: Vec<String> = new.iter().map(|e| e.panel.clone().unwrap_or_else(|| "*".into())).collect();
    let fits = panel.fits(&state.version, &rules).unwrap_or_default();
    new.into_iter().zip(fits).filter(|(_, fits)| *fits).map(|(e, _)| e.clone()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package(id: &str, needs: &str) -> Package {
        let manifest = format!(r#"{{"id":"{id}","name":"{id}","version":"1.0.0","requires":{{"extensions":{{{needs}}}}}}}"#);
        Package { manifest: crate::package::parse_manifest(manifest.as_bytes()).unwrap(), files: Default::default(), archive: Vec::new() }
    }

    #[test]
    fn what_is_needed_comes_first_and_the_rest_goes_on() {
        let mut left = Left::new();
        let order = in_order(&State::default(), vec![package("backups", r#""node":"^1.0""#), package("lonely", r#""nobody":"*""#), package("after", r#""lonely":"*""#), package("node", ""), package("players", "")], &mut left);
        assert_eq!(order.iter().map(|p| p.manifest.id.as_str()).collect::<Vec<_>>(), ["node", "backups", "players"]);
        assert_eq!(left, [("lonely".to_string(), "it needs nobody".to_string()), ("after".to_string(), "it needs lonely".to_string())]);
    }

    #[test]
    fn too_little_room_is_said_before_anything_happens() {
        assert!(enough(Some(100), 350, "free memory").unwrap_err().contains("Nothing was changed"));
        assert!(enough(Some(400), 350, "free memory").is_ok());
        assert!(enough(None, 350, "free memory").is_ok());
    }
}
