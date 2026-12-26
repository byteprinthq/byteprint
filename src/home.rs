//! What `byp` shows when it is started on its own.

use crate::directory::Directory;
use crate::lists;
use crate::menu::{self, Row, pick};
use crate::ops::{self, Options};
use crate::panel::Panel;
use crate::store::Store;
use crate::ui::{Dot, Ui};
use serde_json::Value;

fn show(ui: &mut Ui, command: &str, result: &Result<Value, String>) {
    ui.finish(command, result);
    menu::wait(ui);
}

pub fn run(panel: &Panel, ui: &mut Ui, options: &Options) -> Result<Value, String> {
    let mut at = 0;
    loop {
        ui.line("");
        // Half a database: only the way out of that is offered, everything else would be refused anyway.
        if let Some(half) = Store::open(panel, false).ok().and_then(|s| s.half()).filter(|_| !panel.busy()) {
            ui.step(Dot::Bad, "Database", &half.words());
            ui.line("");
            let here = Store::open(panel, false).is_ok_and(|s| half.copies(&s));
            let settle = Row::new("Settle it by your word", "Only when the database is whole again");
            let mut rows = match (here, half.gone) {
                (true, true) => vec![Row::new("Go back all the same", "What is there now is kept first"), settle],
                (true, false) => vec![Row::new("Finish it", &half.way())],
                (false, _) => vec![settle],
            };
            rows.push(Row::new("Quit", ""));
            match pick(ui, "What would you like to do?", &rows, 0) {
                Some(0) if here => finish(panel, ui, options),
                Some(n) if n + 1 < rows.len() => {
                    let done = ops::enter(panel, ui, true).and_then(|mut s| ops::settle(panel, &mut s, ui, options));
                    show(ui, "settle", &done);
                }
                _ => break,
            }
            continue;
        }
        ops::info(panel, ui)?;
        ui.line("");
        let rows = [
            Row::new("Extensions", "Turn on or off, take out"),
            Row::new("Install", "Add an extension"),
            Row::new("Themes", "Change the look for everyone"),
            Row::new("Kits", "A whole setup in one step"),
            Row::new("Update", "Bring everything up to date"),
            Row::new("Undo", "Go back to before the last change"),
            Row::new("Backup", "Everything in one file"),
            Row::new("Doctor", "Find a problem and its fix"),
            Row::new("Quit", ""),
        ];
        let Some(chosen) = pick(ui, "What would you like to do?", &rows, at) else { break };
        at = chosen;
        if chosen == 8 {
            break;
        }
        // Opened for each action, so nothing stays locked while the menu waits.
        match chosen {
            0 => extensions(panel, ui, options)?,
            1 => install(panel, ui, options),
            2 => themes(panel, ui, options)?,
            3 => kits(panel, ui, options),
            4 => {
                let done = ops::enter(panel, ui, false).and_then(|mut s| ops::update(panel, &mut s, ui, &[], options));
                show(ui, "update", &done);
            }
            5 => undo(panel, ui, options),
            6 => {
                let Some(folder) = menu::ask(ui, "Folder for the backup") else { continue };
                let done = ops::enter(panel, ui, false).and_then(|s| crate::backup::create(panel, &s, ui, Some(&folder), options));
                show(ui, "backup", &done);
            }
            _ => {
                let done = Store::open(panel, false).and_then(|s| ops::doctor(panel, &s, ui, options));
                show(ui, "doctor", &done);
            }
        }
    }
    Ok(Value::Null)
}

/// Does what settles a database that is half there. It asks before it does.
fn finish(panel: &Panel, ui: &mut Ui, options: &Options) {
    let options = Options { with_database: true, directory: options.directory.clone(), kit: None, ..*options };
    let done = ops::enter(panel, ui, true).and_then(|mut s| match s.half() {
        Some(half) if half.is_restore() => {
            let file = half.way().trim_start_matches("byp backup restore ").to_string();
            crate::backup::restore(panel, &mut s, ui, &file, &options)
        }
        Some(half) if half.taken_by(None, None).is_none() => Err(half.words()),
        _ => ops::undo(panel, &mut s, ui, None, &options),
    });
    show(ui, "undo", &done);
}

fn extensions(panel: &Panel, ui: &mut Ui, options: &Options) -> Result<(), String> {
    let mut at = 0;
    loop {
        ui.busy("Looking at your panel");
        let state = panel.state()?;
        ui.quiet();
        if state.extensions.is_empty() {
            ui.line("No extensions yet.");
            menu::wait(ui);
            return Ok(());
        }
        let ids: Vec<&String> = state.extensions.keys().collect();
        let skipped = ops::skipped(panel, &state);
        let rows: Vec<Row> = state.extensions.iter().map(|(id, e)| Row {
            dot: ui.dot(match (e.enabled, e.error.is_empty()) {
                (false, _) => &Dot::Off,
                (true, true) => &Dot::Good,
                (true, false) if skipped.contains(id) => &Dot::Bad,
                (true, false) => &Dot::Care,
            }),
            label: e.manifest.name.clone(),
            note: format!("{}  {}", e.manifest.version, if !e.error.is_empty() { e.error.as_str() } else if e.enabled { "on" } else { "off" }),
        }).collect();
        let Some(chosen) = pick(ui, "Extensions", &rows, at) else { return Ok(()) };
        at = chosen;
        let (id, e) = (ids[chosen], &state.extensions[ids[chosen]]);
        let actions = [Row::new(if e.enabled { "Turn off" } else { "Turn on" }, if e.enabled { "Its data stays" } else { "" }), Row::new("Remove", "Its settings go with it"), Row::new("Back", "")];
        let done = match pick(ui, &e.manifest.name, &actions, 0) {
            Some(0) => ops::enter(panel, ui, false).and_then(|mut s| ops::turn(panel, &mut s, ui, id, !e.enabled, options)),
            Some(1) => ops::enter(panel, ui, false).and_then(|mut s| ops::remove(panel, &mut s, ui, id, options)),
            _ => continue,
        };
        ui.finish("extensions", &done);
        ui.line("");
    }
}

fn install(panel: &Panel, ui: &mut Ui, options: &Options) {
    let mut what = None;
    if let Ok(list) = Directory::load(options.directory.as_deref()) {
        let mut entries = list.newest();
        loop {
            let mut rows: Vec<Row> = entries.iter().map(|e| Row::new(e.title(), e.description.as_deref().unwrap_or(""))).collect();
            rows.push(Row::new("Search", "By name, author or what it is for"));
            rows.push(Row::new("From a file", "A .byp or .pteroext on this machine"));
            match pick(ui, if entries.is_empty() { "Nothing found" } else { "Install" }, &rows, 0) {
                None => return,
                // An empty answer brings back the whole list.
                Some(n) if n == entries.len() => entries = lists::matching(&list, &[menu::ask(ui, "Search for").unwrap_or_default()], None),
                Some(n) => {
                    what = entries.get(n).map(|e| e.id.clone());
                    break;
                }
            }
        }
    }
    let Some(what) = what.or_else(|| menu::ask(ui, "Path of the file")) else { return };
    let done = ops::enter(panel, ui, false).and_then(|mut s| ops::install(panel, &mut s, ui, &what, options));
    show(ui, "install", &done);
}

fn kits(panel: &Panel, ui: &mut Ui, options: &Options) {
    let list = match Directory::load(options.directory.as_deref()) {
        Ok(list) if !list.kits.is_empty() => list,
        Ok(_) => return show(ui, "kit", &Err("The extension list has no kits yet.".into())),
        Err(error) => return show(ui, "kit", &Err(error)),
    };
    let rows: Vec<Row> = list.kits.iter().map(|k| Row::new(&k.name, &k.description)).collect();
    let Some(chosen) = pick(ui, "Kits", &rows, 0) else { return };
    let done = ops::enter(panel, ui, false).and_then(|mut s| ops::kit(panel, &mut s, ui, &list.kits[chosen].id, options));
    show(ui, "kit", &done);
}

fn undo(panel: &Panel, ui: &mut Ui, options: &Options) {
    let last = Store::open(panel, false).ok().and_then(|s| s.points().into_iter().rev().find(crate::store::Point::open));
    let Some(last) = last else { return show(ui, "undo", &Err("There is nothing to undo.".into())) };
    if !ui.ask(&format!("Go back to before: {}?", last.command)) {
        return;
    }
    let done = ops::enter(panel, ui, false).and_then(|mut s| ops::undo(panel, &mut s, ui, None, options));
    show(ui, "undo", &done);
}

fn themes(panel: &Panel, ui: &mut Ui, options: &Options) -> Result<(), String> {
    ui.busy("Looking at your panel");
    let state = panel.state()?;
    let list = Directory::load(options.directory.as_deref()).ok();
    ui.quiet();
    let mut ids = vec!["classic".to_string()];
    let mut rows = vec![Row::new("Classic", "The panel's own look")];
    for (id, e) in state.extensions.iter().filter(|(_, e)| e.manifest.is_theme()) {
        ids.push(id.clone());
        rows.push(Row::new(&e.manifest.name, e.manifest.description.as_deref().unwrap_or("")));
    }
    for entry in list.iter().flat_map(Directory::themes).filter(|e| !state.extensions.contains_key(&e.id)) {
        ids.push(entry.id.clone());
        rows.push(Row::new(entry.name.as_deref().unwrap_or(&entry.id), entry.description.as_deref().unwrap_or("")));
    }
    let now = ids.iter().position(|id| *id == state.theme).unwrap_or(0);
    for (n, row) in rows.iter_mut().enumerate() {
        row.dot = ui.dot(if n == now { &Dot::Good } else { &Dot::Off });
    }
    rows.push(Row::new("From a file", "A .byp or .pteroext on this machine"));
    let Some(chosen) = pick(ui, "Themes", &rows, now) else { return Ok(()) };
    let Some(what) = ids.get(chosen).cloned().or_else(|| menu::ask(ui, "Path of the file")) else { return Ok(()) };
    let done = ops::enter(panel, ui, false).and_then(|mut s| ops::theme(panel, &mut s, ui, &what, options));
    show(ui, "theme", &done);
    Ok(())
}
