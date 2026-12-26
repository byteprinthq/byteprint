//! Byteprint's own section in the admin area of the panel.

use crate::ops::{self, Options};
use crate::package::{Files, Package, content_hash};
use crate::panel::Panel;
use crate::store::{Point, Store, now};
use crate::ui::{Dot, Ui};
use serde_json::{Value, json};
use std::io::{Cursor, Write};

pub const ID: &str = "byteprint";
const SHOWN: usize = 10;

macro_rules! files {
    ($($name:literal)*) => { &[$(($name, include_str!(concat!("../admin/", $name)))),*] };
}

const FILES: &[(&str, &str)] = files![
    "extension.json" "routes/admin.php" "src/ByteprintProvider.php" "src/NoteCommand.php" "src/Guard.php" "src/Bridge.php" "src/Home.php" "src/Shelf.php"
    "early.php" "src/Quick.php" "src/Kept.php" "src/Dates.php"
    "dist/client.js" "dist/client.css" "dist/page.js" "dist/places.js" "dist/words.js" "dist/known.js" "dist/ui.js"
    "dist/home.js" "dist/trouble.js" "dist/one.js" "dist/form.js" "dist/more.js" "dist/rest.js"
    "dist/words/en.js" "dist/words/ar.js" "dist/words/de.js" "dist/words/fr.js" "dist/words/es.js" "dist/words/ru.js" "dist/words/zh-Hans.js"
];

/// The extension with the section, made from the files inside this program.
pub fn package() -> Result<Package, String> {
    let version = env!("CARGO_PKG_VERSION");
    let kit: Value = serde_json::from_str(include_str!("../kit/parts.json")).map_err(|e| e.to_string())?;
    let parts: Vec<Value> = kit["parts"].as_array().into_iter().flatten().map(|p| json!({"name": p["name"], "kind": p["kind"], "about": p["about"]})).collect();
    let mut files = Files::new();
    for (name, text) in FILES {
        files.insert((*name).into(), text.replace("__VERSION__", version).into_bytes());
    }
    files.insert("dist/parts.js".into(), format!("export default {};\n", Value::from(parts)).into_bytes());
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Package::from_archive(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// The one step that brings Byteprint's own page, not at its end.
fn half_way(point: &Point) -> bool {
    point.command.starts_with("kit ") && point.changes.iter().any(|c| c.id == ID && c.before.is_none())
}

/// Whether the panel has the section from an earlier version of this program.
pub fn older(panel: &Panel) -> bool {
    // The name belongs to Byteprint, so the panel alone says it. byp forgets what it installed when that is undone.
    panel.state().is_ok_and(|s| s.extensions.get(ID).is_some_and(|e| e.enabled && crate::directory::newer(env!("CARGO_PKG_VERSION"), &e.manifest.version)))
}

pub fn run(panel: &Panel, store: &mut Store, ui: &mut Ui, options: &Options) -> Result<Value, String> {
    let package = package()?;
    // The same line again after a cut finishes it: back to before, and once more from the start.
    if !options.only_tool && store.stopped_for_certain().iter().any(half_way) {
        ui.step(Dot::Care, "Again", "everything in one step was cut off here. What it had begun goes back first, then it starts anew");
        if options.dry_run {
            return Ok(json!({"id": ID, "version": package.manifest.version, "changed": false}));
        }
        ops::undo_cut_off(panel, store, ui, options)?;
    }
    let same = store.memory.prints.get(ID).is_some_and(|print| *print == content_hash(&package.files));
    if same && panel.state()?.extensions.get(ID).is_some_and(|e| e.enabled && e.error.is_empty()) {
        ui.line("Byteprint is in your panel already: Admin, Byteprint.");
        return Ok(json!({"id": ID, "version": package.manifest.version, "changed": false}));
    }
    if !options.only_tool && !panel.state()?.extensions.contains_key(ID) {
        return crate::whole::run(panel, store, ui, true, options);
    }
    ops::install_package(panel, store, ui, package, ops::Source::Own, options)
}

/// The theme that comes with everything.
pub const ROOST: &str = "roost";

/// Why the look of the panel stays as it is, when it does.
pub fn kept<'a>(no_theme: bool, theme: &str, has_roost: bool, mut commands: impl Iterator<Item = &'a str>) -> Option<String> {
    if no_theme {
        Some("The look of your panel stays as it is.".into())
    } else if theme != "classic" {
        Some(format!("Your panel keeps its theme, {}.", crate::package::plain(theme)))
    } else if has_roost || commands.any(|c| c.starts_with("theme ")) {
        Some("Your panel keeps the look you chose.".into())
    } else {
        None
    }
}

/// Tells the section that a change begins. If it never hears of the end, the change was cut off, and the page can say so.
pub fn begun(panel: &Panel, store: &Store, command: &str, ids: &[&str]) {
    let _ = panel.note(json!({"begun": {"time": now(), "command": command, "ids": ids, "cut": cut(panel, store)}}).to_string().as_bytes());
}

fn cut(panel: &Panel, store: &Store) -> Vec<Value> {
    store.stopped(panel).iter().rev().take(SHOWN).map(|p| json!({"number": p.number, "command": p.command, "ids": p.changes.iter().map(|c| &c.id).collect::<Vec<_>>()})).collect()
}

/// Tells the section what byp did. It is a courtesy: when it does not work, nothing else suffers.
pub fn note(panel: &Panel, doctor: Option<&Value>) {
    let Ok(store) = Store::open(panel, false) else { return };
    let points: Vec<Value> = store.points().iter().rev().take(SHOWN).map(|p| json!({
        "number": p.number, "time": p.time, "command": p.command, "result": p.result, "database": p.database,
        "changes": p.changes.iter().map(|c| json!({"id": c.id, "before": c.before.as_ref().map(|b| &b.version), "after": c.after})).collect::<Vec<_>>(),
    })).collect();
    // The page asks the same extension list as byp does.
    let config = crate::store::Config::load();
    let list = config.directory;
    let mut notes = json!({"begun": {}, "state": {"byp": env!("CARGO_PKG_VERSION"), "time": now(), "points": points, "list": list, "cut": cut(panel, &store), "at": panel.must_be_named(config.panel.as_deref())}});
    if let Some(doctor) = doctor {
        notes["doctor"] = json!({"time": now(), "fixes": doctor["fixes"], "unfit": doctor["unfit"], "panel": doctor["panel"], "php": doctor["php"]});
    }
    let _ = panel.note(notes.to_string().as_bytes());
}

#[cfg(test)]
mod tests {
    #[test]
    fn roost_comes_once_and_never_over_a_choice() {
        let kept = |no, theme, has, commands: &[&'static str]| super::kept(no, theme, has, commands.iter().copied());
        assert_eq!(kept(false, "classic", false, &["install byteprint"]), None);
        assert!(kept(true, "classic", false, &[]).unwrap().contains("stays as it is"));
        assert!(kept(false, "night", false, &[]).unwrap().contains("night"));
        assert!(kept(false, "classic", true, &[]).is_some());
        assert!(kept(false, "classic", false, &["theme classic"]).is_some());
    }

    #[test]
    fn every_language_says_everything() {
        let names = |text: &str| text.lines().filter_map(|l| l.strip_prefix("        ")?.split_once(": ").map(|(name, _)| name.to_string())).collect::<Vec<_>>();
        let words = |language: &str| super::FILES.iter().find(|(name, _)| *name == format!("dist/words/{language}.js")).unwrap().1;
        let english = names(words("en"));
        assert!(english.len() > 200);
        for language in ["ar", "de", "fr", "es", "ru", "zh-Hans"] {
            assert_eq!(names(words(language)), english, "{language}");
        }
    }

    #[test]
    fn the_section_is_a_good_package() {
        let package = super::package().unwrap();
        assert_eq!(package.manifest.id, super::ID);
        assert_eq!(package.manifest.version, env!("CARGO_PKG_VERSION"));
        assert!(package.missing_modules().is_empty());
        let found = crate::package::design(&package.manifest, &package.files);
        assert!(found.repaints.is_empty() && found.unprefixed.is_empty(), "{:?} {:?}", found.repaints, found.unprefixed);
    }
}
