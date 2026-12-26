//! Looking through an extension list, and writing one from a folder of packages.

use crate::directory::{self, Directory, Entry, newer, same};
use crate::ops::{self, Options};
use crate::package::{Files, Package, hex, plain, valid_id};
use crate::panel::Panel;
use crate::store::{self, now, when};
use crate::ui::{Dot, Ui};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::path::Path;

type Done = Result<Value, String>;
type Fields = Map<String, Value>;

fn about(e: &Entry) -> Value {
    json!({
        "id": e.id, "name": e.name, "description": e.description, "type": if e.is_theme() { "theme" } else { "extension" }, "version": e.version,
        "panel": e.panel, "author": e.author, "website": e.website, "source": e.source, "license": e.license, "keywords": e.keywords,
        "icon": e.icon, "date": e.date, "notes": e.notes, "withdrawn": e.withdrawn,
    })
}

/// Every word has to be somewhere. What has one in its name comes first.
pub fn matching<'a>(list: &'a Directory, words: &[String], kind: Option<&str>) -> Vec<&'a Entry> {
    let words: Vec<String> = words.iter().flat_map(|w| w.split_whitespace()).map(str::to_lowercase).collect();
    let name = |e: &Entry| format!("{} {}", e.id, e.title()).to_lowercase();
    let mut found: Vec<&Entry> = list.newest().into_iter()
        .filter(|e| kind.is_none_or(|k| (k == "theme") == e.is_theme()))
        .filter(|e| {
            let rest = [e.description.as_deref(), e.author.as_deref()].into_iter().flatten().chain(e.keywords.iter().map(String::as_str)).collect::<Vec<_>>().join("\n");
            let all = format!("{}\n{}", name(e), rest.to_lowercase());
            words.iter().all(|w| all.contains(w))
        })
        .collect();
    found.sort_by_cached_key(|e| {
        let name = name(e);
        !words.iter().any(|w| name.contains(w))
    });
    found
}

pub fn search(ui: &Ui, words: &[String], kind: Option<&str>, options: &Options) -> Done {
    ui.busy("Reading the extension list");
    let list = Directory::load(options.directory.as_deref())?;
    ui.quiet();
    let found = matching(&list, words, kind);
    for e in &found {
        let by = e.author.as_deref().map(|a| format!("by {a}")).unwrap_or_default();
        let theme = if e.is_theme() { "theme " } else { "" };
        ui.line(format!("{} {}  {}", ui.bold(e.title()), e.version, ui.soft(&format!("{theme}{by}"))).trim_end());
        if let Some(text) = &e.description {
            ui.line(&format!("  {text}"));
        }
        ui.line(&format!("  {}", ui.cmd(&format!("byp show {}", e.id))));
    }
    if found.is_empty() {
        ui.line(&if words.is_empty() { "The extension list has nothing like that yet.".to_string() } else { format!("Nothing in the extension list has {}. See everything with {}.", plain(&words.join(" ")), ui.cmd("byp search")) });
    }
    Ok(json!({"found": found.into_iter().map(about).collect::<Vec<_>>()}))
}

/// What the panel here says about one extension of the list.
struct Here {
    version: String,
    installed: Option<String>,
    /// For each listed version whether it fits.
    fits: Vec<bool>,
}

fn here(panel: &Panel, id: &str, versions: &[&Entry]) -> Result<Here, String> {
    let state = panel.state()?;
    let rules: Vec<String> = versions.iter().map(|e| e.panel.clone().unwrap_or_else(|| "*".into())).collect();
    let fits = panel.fits(&state.version, &rules)?;
    Ok(Here { installed: state.extensions.get(id).map(|e| e.manifest.version.clone()), version: state.version, fits })
}

/// Works without a panel; with one it also says what fits.
pub fn show(ui: &Ui, panel: Result<Panel, String>, id: &str, options: &Options) -> Done {
    ui.busy("Reading the extension list");
    let list = Directory::load(options.directory.as_deref())?;
    let versions = list.versions(id);
    let newest = list.get(id).or(versions.first().copied());
    let Some(e) = newest else { return list.need(id).map(about) };
    let here = panel.and_then(|p| here(&p, id, &versions));
    ui.quiet();
    let row = |k: &str, v: &str| ui.line(&format!("  {} {v}", ui.soft(&format!("{k:<12}"))));
    ui.line(&format!("{} {}", ui.bold(e.title()), e.version));
    if let Some(text) = &e.description {
        ui.line(&format!("  {text}"));
    }
    row("Name", id);
    row("Type", if e.is_theme() { "theme" } else { "extension" });
    let keywords = (!e.keywords.is_empty()).then(|| e.keywords.join(", "));
    for (label, value) in [("Author", &e.author), ("Licence", &e.license), ("Website", &e.website), ("Source", &e.source), ("Keywords", &keywords), ("Needs panel", &e.panel)] {
        if let Some(value) = value {
            row(label, value);
        }
    }
    let at = |e: &Entry| versions.iter().position(|v| std::ptr::eq(*v, e)).unwrap_or(0);
    match &here {
        Ok(here) => {
            let (dot, word) = match (here.fits[at(e)], &e.panel) {
                (true, Some(_)) => (Dot::Good, "it fits"),
                (true, None) => (Dot::Care, "it does not say whether it fits, so try it on a test panel"),
                (false, _) => (Dot::Bad, "it does not fit"),
            };
            row("Your panel", &format!("{} {}, {word}", ui.dot(&dot), here.version));
            if let Some(old) = &here.installed {
                row("Installed", old);
            }
        }
        Err(why) => row("Your panel", &ui.soft(&format!("not checked. {why}"))),
    }
    ui.line("");
    ui.line(&ui.bold("Versions"));
    for (n, v) in versions.iter().enumerate() {
        let mut text = vec![format!("{} {:<10}", ui.dot(if v.withdrawn.is_some() { &Dot::Bad } else { &Dot::Good }), v.version)];
        text.extend(v.date.as_ref().map(|d| ui.soft(d)));
        if let Some(why) = &v.withdrawn {
            text.push(format!("withdrawn: {why}"));
        } else if here.as_ref().is_ok_and(|h| !h.fits[n]) {
            text.push("does not fit your panel".into());
        }
        ui.line(&format!("  {}", text.join(" ")));
    }
    if let Some(notes) = &e.notes {
        ui.line("");
        ui.line(&ui.bold(&format!("New in {}", e.version)));
        notes.lines().for_each(|l| ui.line(&format!("  {l}")));
    }
    ui.line("");
    if e.withdrawn.is_some() {
        ui.line("Every version was withdrawn, so it cannot be installed.");
    } else {
        let how = if e.is_theme() { "theme" } else { "install" };
        ui.line(&format!("Get it: {}", ui.cmd(&format!("byp {how} {id}"))));
    }
    let mut data = about(e);
    data["versions"] = versions.iter().enumerate().map(|(n, v)| json!({
        "version": v.version, "date": v.date, "panel": v.panel, "notes": v.notes, "withdrawn": v.withdrawn, "fits": here.as_ref().ok().map(|h| h.fits[n]),
    })).collect();
    data["fits"] = json!(here.as_ref().ok().map(|h| h.fits[at(e)]));
    data["panel_version"] = json!(here.as_ref().ok().map(|h| &h.version));
    data["installed"] = json!(here.as_ref().ok().and_then(|h| h.installed.as_ref()));
    Ok(data)
}

/// The part of CHANGELOG.md about one version, and its date if the heading has one.
fn changes(files: &Files, version: &str) -> Option<(String, Option<String>)> {
    let bytes = files.iter().find(|(path, _)| path.eq_ignore_ascii_case("CHANGELOG.md"))?.1;
    let text = String::from_utf8_lossy(bytes);
    let mut found: Option<(usize, Option<String>)> = None;
    let (mut notes, mut code) = (Vec::new(), false);
    for line in text.trim_start_matches('\u{feff}').lines() {
        code ^= line.trim_start().starts_with("```");
        let level = if code { 0 } else { line.len() - line.trim_start_matches('#').len() };
        let heading = (1..=6).contains(&level) && line[level..].starts_with([' ', '\t']);
        if let Some((own, _)) = &found {
            if heading && level <= *own {
                break;
            }
            // Addresses collected at the end of a file are not news.
            if !(line.starts_with('[') && line.contains("]: ")) {
                notes.push(if heading { line[level..].trim() } else { line });
            }
        } else if heading {
            let words: Vec<&str> = line[level..].split(|c: char| c.is_whitespace() || "[]():,".contains(c)).filter(|w| !w.is_empty()).collect();
            let first = words.iter().find(|w| w.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit()) && w.contains('.'));
            if first.is_some_and(|w| w.trim_start_matches('v') == version.trim_start_matches('v')) {
                found = Some((level, words.iter().find(|w| directory::is_date(w)).map(|w| (*w).to_string())));
            }
        }
    }
    Some((directory::lines(&notes.join("\n")), found?.1))
}

/// What a list says about a package. Only what is really in it.
pub fn entry(package: &Package, file: &str) -> Fields {
    let m = &package.manifest;
    let own: Value = package.files.get("extension.json").and_then(|b| serde_json::from_slice(b).ok()).unwrap_or_default();
    let word = |key: &str| own[key].as_str().map(|t| plain(t).trim().to_string()).filter(|t| !t.is_empty());
    let address = |key: &str| own[key].as_str().and_then(directory::link);
    let keywords: Vec<String> = own["keywords"].as_array().into_iter().flatten().filter_map(Value::as_str).map(plain).collect();
    let (notes, date) = changes(&package.files, &m.version).unwrap_or_default();
    let all = json!({
        "id": m.id, "name": m.name, "description": m.description, "version": m.version, "type": m.is_theme().then_some("theme"),
        "panel": m.requires.panel, "file": file, "sha256": hex(&Sha256::digest(&package.archive)),
        "author": word("author"), "website": address("website"), "source": address("source"), "license": word("license"),
        "keywords": keywords, "notes": notes, "date": date,
    });
    let empty = |v: &Value| v.is_null() || v.as_str() == Some("") || v.as_array().is_some_and(Vec::is_empty);
    all.as_object().into_iter().flatten().filter(|(_, v)| !empty(v)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

fn text<'a>(e: &'a Fields, key: &str) -> &'a str {
    e.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn label(e: &Fields) -> String {
    format!("{} {}", plain(text(e, "id")), plain(text(e, "version")))
}

fn is_same(a: &Fields, b: &Fields) -> bool {
    text(a, "id") == text(b, "id") && same(text(a, "version"), text(b, "version"))
}

/// Anything but nothing and false, as in `Directory`.
fn is_withdrawn(e: &Fields) -> bool {
    !matches!(e.get("withdrawn"), None | Some(Value::Null | Value::Bool(false)))
}

/// The list that is there already, with everything somebody wrote into it by hand.
fn existing(file: &Path) -> Result<(Fields, Vec<Fields>), String> {
    let start = || Fields::from_iter([("format".to_string(), json!(1)), ("extensions".to_string(), json!([]))]);
    if !file.exists() {
        return Ok((start(), Vec::new()));
    }
    let bytes = std::fs::read(file).map_err(|e| format!("list.json cannot be read: {e}."))?;
    let wrong = |why: &str| format!("list.json has a mistake, {why}. Correct it and try again. Nothing was written.");
    let all: Value = serde_json::from_slice(&bytes).map_err(|e| wrong(&format!("near line {}: {}", e.line(), plain(&e.to_string()))))?;
    if all["format"] != 1 {
        return Err("list.json was made with a newer byp, or it is not an extension list. Nothing was written. A newer byp: byp self-update".into());
    }
    let mut entries: Vec<Fields> = Vec::new();
    for e in all["extensions"].as_array().ok_or_else(|| wrong("it has no \"extensions\""))? {
        let e = e.as_object().filter(|e| valid_id(text(e, "id")) && ["version", "file", "sha256"].iter().all(|k| !text(e, k).is_empty()));
        let e = e.ok_or_else(|| wrong(&format!("entry {} needs an id, a version, a file and a sha256", entries.len() + 1)))?;
        if entries.iter().any(|old| is_same(old, e)) {
            return Err(wrong(&format!("it names {} twice", label(e))));
        }
        entries.push(e.clone());
    }
    Ok((all.as_object().cloned().unwrap_or_else(start), entries))
}

/// The package decides what it is; what only a person can know stays as it was written.
fn merge(old: Option<&Fields>, new: Fields) -> Fields {
    let mut all = old.cloned().unwrap_or_default();
    all.remove("panel");
    all.remove("type");
    for (key, value) in new {
        let by_hand = matches!(key.as_str(), "notes" | "date" | "keywords") && all.contains_key(&key);
        // The same package may be offered from somewhere else.
        let elsewhere = key == "file" && old.is_some_and(|o| text(o, "file").starts_with("https://"));
        if !by_hand && !elsewhere {
            all.insert(key, value);
        }
    }
    all
}

/// Reads every package in a folder and writes list.json next to them.
#[allow(clippy::too_many_lines)]
pub fn make(ui: &mut Ui, folder: &str, options: &Options) -> Done {
    let folder = Path::new(folder);
    let shown = plain(&folder.display().to_string());
    if !folder.is_dir() {
        return Err(format!("{shown} is not a folder. Name the one your packages are in, for example: byp make-list my-list"));
    }
    let file = folder.join("list.json");
    let (mut top, old) = existing(&file)?;
    let there = std::fs::read_dir(folder).map_err(|e| format!("{shown} cannot be read: {e}."))?;
    let mut names: Vec<String> = there.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file())).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".byp") || n.ends_with(".pteroext")).collect();
    if names.is_empty() {
        return Err(format!("There is no .byp or .pteroext file in {shown}. Make one with byp package and copy it there."));
    }
    // Both endings hold the same package; .byp is the one that gets listed.
    names.sort_by_key(|n| (n.ends_with(".pteroext"), n.clone()));

    let mut listed: Vec<Fields> = Vec::new();
    let mut from: Vec<(String, String)> = Vec::new();
    let mut problems = 0;
    let stem = |name: &str| name.trim_end_matches(".byp").trim_end_matches(".pteroext").to_string();
    for name in &names {
        ui.busy(&format!("Checking {}", plain(name)));
        let checked = if directory::beside(name) {
            Package::open(&folder.join(name)).and_then(|p| {
                let mut quiet = Ui::new(true, true);
                ops::inspect(&mut quiet, &p, options.allow_design)?;
                Ok((entry(&p, name), quiet.cares()))
            })
        } else {
            Err("a file name in a list has only letters, digits, dots, hyphens, underscores and plus signs. Rename it".into())
        };
        let (new, cares) = match checked {
            Ok(good) => good,
            // A version is often withdrawn because it is broken. That must not hold up the rest.
            Err(_) if old.iter().any(|o| is_withdrawn(o) && stem(text(o, "file")) == stem(name)) => continue,
            Err(why) => {
                ui.step(Dot::Bad, "Refused", &format!("{}: {why}", plain(name)));
                problems += 1;
                continue;
            }
        };
        if let Some(n) = listed.iter().position(|e| is_same(e, &new)) {
            if from[n].1 != text(&new, "sha256") {
                ui.step(Dot::Bad, "Refused", &format!("{} and {name} are different files, but both are {}. Give the newer one a higher version, or take one away", from[n].0, label(&new)));
                problems += 1;
            }
            continue;
        }
        if cares > 0 {
            ui.step(Dot::Care, "Look at", &format!("{name}: {}. See byp validate {name}", if cares == 1 { "1 note".into() } else { format!("{cares} notes") }));
        }
        from.push((name.clone(), text(&new, "sha256").to_string()));
        let before = old.iter().find(|o| is_same(o, &new));
        let changed = before.is_some_and(|b| !text(b, "sha256").eq_ignore_ascii_case(text(&new, "sha256")));
        if changed && before.is_some_and(|b| text(b, "file").starts_with("https://")) {
            ui.step(Dot::Bad, "Refused", &format!("{name} is not the file the list has for {} at {}. Take it away, or give it a higher version", label(&new), plain(before.map_or("", |b| text(b, "file")))));
            problems += 1;
            continue;
        }
        let mut merged = merge(before, new);
        if before.is_none() {
            merged.entry("date").or_insert_with(|| when(now())[..10].into());
            let notes = if merged.contains_key("notes") { "" } else { ", without notes on what is new" };
            ui.step(Dot::Good, "New", &format!("{}{notes}", label(&merged)));
        } else if changed {
            ui.step(Dot::Care, "Changed", &format!("{} is another file than before. Whoever has it gets no update, so a higher version is better", label(&merged)));
        }
        if is_withdrawn(&merged) {
            ui.step(Dot::Off, "Withdrawn", &format!("{}, nobody gets it any more", label(&merged)));
        }
        listed.push(merged);
    }
    if problems > 0 {
        return Err(format!("list.json was not {}. Correct {} first.", if file.exists() { "changed" } else { "written" }, if problems == 1 { "that file" } else { "those files" }));
    }
    for e in old {
        if listed.iter().any(|l| is_same(l, &e)) {
            continue;
        }
        if is_withdrawn(&e) {
            ui.step(Dot::Off, "Withdrawn", &format!("{}, kept so that people who have it are told", label(&e)));
        } else if text(&e, "file").starts_with("https://") {
            ui.step(Dot::Good, "Kept", &format!("{}, which is at {}", label(&e), plain(text(&e, "file"))));
        } else {
            ui.step(Dot::Care, "Gone", &format!("{}: {} is not in the folder, so it is no longer listed", label(&e), plain(text(&e, "file"))));
            continue;
        }
        listed.push(e);
    }
    listed.sort_by(|a, b| text(a, "id").cmp(text(b, "id")).then_with(|| directory::order(text(b, "version"), text(a, "version"))));
    for e in &listed {
        for key in ["website", "source"] {
            if e.get(key).is_some_and(|v| v.as_str().and_then(directory::link).is_none()) {
                ui.step(Dot::Care, "Link", &format!("{}: {key} will not be shown. Write a whole address such as https://example.com", label(e)));
            }
        }
        if directory::beside(text(e, "icon")) && !folder.join(text(e, "icon")).is_file() {
            ui.step(Dot::Care, "Icon", &format!("{}: {} is not in the folder", label(e), text(e, "icon")));
        }
        if !newer(text(e, "version"), "0.0.0-0") {
            ui.step(Dot::Care, "Version", &format!("{}: not a number such as 1.0.0, so it is never offered as an update", label(e)));
        }
    }
    top.insert("extensions".into(), Value::from(listed.iter().cloned().map(Value::Object).collect::<Vec<_>>()));
    let bytes = (serde_json::to_string_pretty(&top).map_err(|e| e.to_string())? + "\n").into_bytes();
    if bytes.len() as u64 > directory::MAX_LIST {
        return Err("The list would be larger than 5 MB, the most byp reads. Shorten the notes or take old versions out.".into());
    }
    // Read back the way owners read it, so nothing is written that byp would refuse.
    let list = Directory::parse(&bytes, "").map_err(|why| format!("{why} Correct list.json by hand. Nothing was written."))?;
    for kit in &list.kits {
        for id in kit.extensions.iter().filter(|id| list.get(id).is_none()) {
            ui.step(Dot::Care, "Kit", &format!("{} names {id}, which cannot be installed from this list", kit.id));
        }
    }
    let ids: std::collections::BTreeSet<&str> = listed.iter().map(|e| text(e, "id")).collect();
    let plural = |n: usize, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    let size = format!("{} in {}", plural(ids.len(), "extension"), plural(listed.len(), "version"));
    let changed = std::fs::read(&file).ok().is_none_or(|was| was != bytes);
    let data = json!({"file": file.display().to_string(), "extensions": ids.len(), "versions": listed.len(), "changed": changed && !options.dry_run});
    if options.dry_run {
        ui.line(&format!("Would write list.json with {size}. Nothing was changed."));
        return Ok(data);
    }
    if !changed {
        ui.line(&ui.bold(&format!("list.json was right already: {size}.")));
        return Ok(data);
    }
    store::replace(&file, &bytes, 0o644).map_err(|e| format!("list.json cannot be written: {e}."))?;
    ui.line(&ui.bold(&format!("list.json is written: {size}.")));
    ui.line(&format!("Try it: {}", ui.cmd(&format!("byp search --directory {}", plain(&file.display().to_string())))));
    ui.line(&ui.soft("Then put the whole folder at an https address."));
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(text: &str) -> Files {
        Files::from([("Changelog.md".to_string(), text.as_bytes().to_vec())])
    }

    #[test]
    fn finds_the_notes_of_one_version() {
        let files = log("# Changelog\n\n## [Unreleased]\n- later\n\n## [1.10.0] - 2026-12-20\n\n### Added\n- a \u{1b}[31mbutton\n```\n# not a heading\n```\n\n## v1.1.0 (2026-11-01)\nFrom 1.10.0 on\n\n## From 1.0.0 to 1.1.0\nx\n[1.1.0]: https://example.com\n");
        let (notes, date) = changes(&files, "1.10.0").unwrap();
        assert_eq!(notes, "Added\n- a button\n```\n# not a heading\n```");
        assert_eq!(date.as_deref(), Some("2026-12-20"));
        assert_eq!(changes(&files, "1.1.0").unwrap(), ("From 1.10.0 on".into(), Some("2026-11-01".into())));
        assert_eq!(changes(&files, "1.0.0").unwrap().0, "x");
        assert!(changes(&files, "2.0.0").is_none() && changes(&Files::new(), "1.0.0").is_none());
    }

    #[test]
    fn keeps_what_was_written_by_hand() {
        let fields = |v: Value| v.as_object().unwrap().clone();
        let old = fields(json!({"id": "a", "version": "1.0.0", "type": "theme", "notes": "mine", "withdrawn": "bad", "mine": 1, "author": "old", "file": "old.byp"}));
        let new = fields(json!({"id": "a", "version": "1.0.0", "notes": "theirs", "author": "new", "file": "a.byp"}));
        let all = merge(Some(&old), new);
        assert_eq!(Value::Object(all), json!({"id": "a", "version": "1.0.0", "notes": "mine", "withdrawn": "bad", "mine": 1, "author": "new", "file": "a.byp"}));
    }

    #[test]
    fn searches_everywhere_and_names_first() {
        let list = Directory::parse(json!({"format": 1, "extensions": [
            {"id": "a", "version": "1", "file": "a", "sha256": "0", "description": "Works with night"},
            {"id": "night", "version": "1", "file": "a", "sha256": "0", "type": "theme", "author": "Ann", "keywords": ["dark"]},
            {"id": "old", "version": "1", "file": "a", "sha256": "0", "withdrawn": "night"},
        ]}).to_string().as_bytes(), "").unwrap();
        let find = |words: &[&str], kind| matching(&list, &words.iter().map(ToString::to_string).collect::<Vec<_>>(), kind).iter().map(|e| e.id.clone()).collect::<Vec<_>>();
        assert_eq!(find(&["NIGHT"], None), ["night", "a"]);
        assert_eq!(find(&["dark ann"], None), ["night"]);
        assert_eq!(find(&[], Some("extension")), ["a"]);
        assert!(find(&["dark", "missing"], None).is_empty());
    }
}
