//! Byteprint's own section in the admin area of the panel.

use crate::ops::{self, Options};
use crate::package::{Files, Package, content_hash};
use crate::panel::Panel;
use crate::store::{Store, now};
use crate::ui::Ui;
use serde_json::{Value, json};
use std::io::{Cursor, Write};

pub const ID: &str = "byteprint";
const SHOWN: usize = 10;

/// The extension with the section, made from the files inside this program.
pub fn package() -> Result<Package, String> {
    let version = env!("CARGO_PKG_VERSION");
    let kit: Value = serde_json::from_str(include_str!("../kit/parts.json")).map_err(|e| e.to_string())?;
    let parts: Vec<Value> = kit["parts"].as_array().into_iter().flatten().map(|p| json!({"name": p["name"], "kind": p["kind"], "about": p["about"]})).collect();
    let mut files = Files::new();
    for (name, text) in [
        ("extension.json", include_str!("../admin/extension.json").replace("__VERSION__", version)),
        ("src/ByteprintProvider.php", include_str!("../admin/src/ByteprintProvider.php").into()),
        ("src/NoteCommand.php", include_str!("../admin/src/NoteCommand.php").into()),
        ("src/Quick.php", include_str!("../admin/src/Quick.php").into()),
        ("src/Kept.php", include_str!("../admin/src/Kept.php").into()),
        ("src/Dates.php", include_str!("../admin/src/Dates.php").into()),
        ("early.php", include_str!("../admin/early.php").into()),
        ("routes/admin.php", include_str!("../admin/routes/admin.php").into()),
        ("dist/client.js", include_str!("../admin/dist/client.js").into()),
        ("dist/client.css", include_str!("../admin/dist/client.css").into()),
        ("dist/page.js", include_str!("../admin/dist/page.js").into()),
        ("dist/places.js", include_str!("../admin/dist/places.js").into()),
        ("dist/parts.js", format!("export default {};\n", Value::from(parts))),
    ] {
        files.insert(name.into(), text.into_bytes());
    }
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in &files {
        zip.start_file(name, zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    Package::from_archive(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Whether the panel has the section from an earlier version of this program.
pub fn older(panel: &Panel) -> bool {
    // The name belongs to Byteprint, so the panel alone says it. byp forgets what it installed when that is undone.
    panel.state().is_ok_and(|s| s.extensions.get(ID).is_some_and(|e| e.enabled && crate::directory::newer(env!("CARGO_PKG_VERSION"), &e.manifest.version)))
}

pub fn run(panel: &Panel, store: &mut Store, ui: &mut Ui, options: &Options) -> Result<Value, String> {
    let package = package()?;
    let same = store.memory.prints.get(ID).is_some_and(|print| *print == content_hash(&package.files));
    if same && panel.state()?.extensions.get(ID).is_some_and(|e| e.enabled && e.error.is_empty()) {
        ui.line("Byteprint is in your panel already: Admin, Byteprint.");
        return Ok(json!({"id": ID, "version": package.manifest.version, "changed": false}));
    }
    ops::install_package(panel, store, ui, package, ops::Source::Own, options)
}

/// Tells the section what byp did. It is a courtesy: when it does not work, nothing else suffers.
pub fn note(panel: &Panel, doctor: Option<&Value>) {
    let Ok(store) = Store::open(panel, false) else { return };
    if !store.memory.prints.contains_key(ID) {
        return;
    }
    let points: Vec<Value> = store.points().iter().rev().take(SHOWN).map(|p| json!({
        "number": p.number, "time": p.time, "command": p.command, "result": p.result, "database": p.database,
        "changes": p.changes.iter().map(|c| json!({"id": c.id, "before": c.before.as_ref().map(|b| &b.version), "after": c.after})).collect::<Vec<_>>(),
    })).collect();
    let mut notes = json!({"state": {"byp": env!("CARGO_PKG_VERSION"), "time": now(), "points": points}});
    if let Some(doctor) = doctor {
        notes["doctor"] = json!({"time": now(), "fixes": doctor["fixes"]});
    }
    let _ = panel.note(notes.to_string().as_bytes());
}

#[cfg(test)]
mod tests {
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
