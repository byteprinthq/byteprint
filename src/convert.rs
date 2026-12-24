//! Turns an extension for v1 into a conf.yml project for v2, and says honestly what a person still has to look at.

use crate::bare;
use crate::conf::{self, Conf};
use crate::package::{Files, plain};
use crate::project;
use crate::style;
use crate::ui::{Dot, Ui};
use regex_lite::{Captures, Regex};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Component, Path};

const CLASSES: &str = include_str!("../kit/classes.txt");

/// Packages the v1 panel had lying around, with a version that fits React 19.
const NPM: &[(&str, &str)] = &[
    ("@fortawesome/fontawesome-svg-core", "^7"), ("@fortawesome/free-solid-svg-icons", "^7"), ("@fortawesome/free-brands-svg-icons", "^7"), ("@fortawesome/free-regular-svg-icons", "^7"), ("@fortawesome/react-fontawesome", "^3"),
    ("@heroicons/react", "^2"), ("classnames", "^2"), ("date-fns", "^4"), ("debounce", "^2"), ("deepmerge-ts", "^7"), ("formik", "^2"), ("yup", "^1"), ("react-icons", "^5"), ("styled-components", "^6"), ("swr", "^2"),
    ("uuid", "^11"), ("chart.js", "^4"), ("react-chartjs-2", "^5"), ("framer-motion", "^12"), ("qrcode.react", "^4"), ("react-fast-compare", "^3"), ("i18next", "^25"), ("react-i18next", "^15"), ("copy-to-clipboard", "^3"),
];

const LEFT_OUT: &[&str] = &[".git", ".github", "node_modules", ".dist", ".kit", ".byteprint"];

fn rule(text: &str) -> Regex {
    Regex::new(text).expect("the rules are part of the program")
}

fn read(from: &Path) -> Result<Files, String> {
    let mut files = Files::new();
    if from.is_dir() {
        fn walk(at: &Path, base: &str, into: &mut Files, left: &mut u64) -> Result<(), String> {
            for entry in std::fs::read_dir(at).map_err(|e| format!("{} cannot be read: {e}.", at.display()))?.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if kind.is_symlink() || LEFT_OUT.contains(&name.as_str()) {
                    continue;
                }
                if kind.is_dir() {
                    walk(&entry.path(), &format!("{base}{name}/"), into, left)?;
                } else {
                    let size = entry.metadata().map_err(|e| e.to_string())?.len();
                    *left = left.checked_sub(size).ok_or("The extension is larger than 200 MB.")?;
                    into.insert(format!("{base}{name}"), std::fs::read(entry.path()).map_err(|e| format!("{} cannot be read: {e}.", entry.path().display()))?);
                }
            }
            Ok(())
        }
        walk(from, "", &mut files, &mut (200 * 1024 * 1024))?;
    } else {
        let file = std::fs::File::open(from).map_err(|e| format!("{} cannot be read: {e}.", from.display()))?;
        let mut zip = zip::ZipArchive::new(file).map_err(|_| format!("{} is not a .blueprint file.", from.display()))?;
        let mut left: u64 = 200 * 1024 * 1024;
        for n in 0..zip.len().min(5000) {
            let mut entry = zip.by_index(n).map_err(|e| format!("The file is damaged: {e}."))?;
            let name = entry.name().map_err(|e| format!("The file is damaged: {e}."))?.replace('\\', "/");
            // The same folders that are left out above: git and the build would run what lies in them.
            if name.split('/').any(|part| LEFT_OUT.contains(&part)) {
                continue;
            }
            if entry.is_dir() || entry.is_symlink() || name.contains(':') || name.contains('\0') || !Path::new(&name).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
                continue;
            }
            let mut bytes = Vec::new();
            entry.by_ref().take(left + 1).read_to_end(&mut bytes).map_err(|e| format!("The file is damaged: {e}."))?;
            left = left.checked_sub(bytes.len() as u64).ok_or("The extension is larger than 200 MB.")?;
            files.insert(name.trim_start_matches("./").into(), bytes);
        }
    }
    // Some lie in a folder of their own inside the file.
    if !files.contains_key("conf.yml") && let Some(base) = files.keys().filter(|k| k.ends_with("/conf.yml")).min_by_key(|k| k.len()).map(|k| k[..k.len() - 8].to_string()) {
        files = files.into_iter().filter_map(|(k, v)| Some((k.strip_prefix(&base)?.to_string(), v))).collect();
    }
    if files.contains_key("conf.yml") { Ok(files) } else { Err("There is no conf.yml in it, so it is not a v1 extension.".into()) }
}

/// What to look at, and the files it is about.
type Todo = BTreeMap<String, BTreeSet<String>>;

fn php(id: &str, text: &str) -> String {
    let who = format!(r"(?:\{{identifier\}}|{id})");
    // `use Old\Library;` keeps its short name, so the rest of the file stays as it is.
    let imported = rule(r"(?m)^(\s*)use\s+\\?(Pterodactyl\\BlueprintFramework\\Libraries\\ExtensionLibrary\\\w+\\\w+Library|Pterodactyl\\Services\\Helpers\\BlueprintExtensionLibrary|Pterodactyl\\Http\\Requests\\Admin\\AdminFormRequest|Pterodactyl\\Contracts\\Repository\\SettingsRepositoryInterface)(\s+as\s+\w+)?\s*;");
    let text = imported.replace_all(text, |found: &Captures| {
        let old = found[2].rsplit('\\').next().unwrap_or_default().to_string();
        let new = if old == "AdminFormRequest" { "AdminFormRequest" } else if old.starts_with("Settings") { "Settings" } else { "Library" };
        let name = found.get(3).map_or_else(|| if old == new { String::new() } else { format!(" as {old}") }, |n| n.as_str().to_string());
        format!("{}use {{runtime}}\\{new}{name};", &found[1])
    }).into_owned();
    let text = rule(&format!(r"Pterodactyl\\BlueprintFramework\\Extensions\\{who}")).replace_all(&text, "{appcontext}").into_owned();
    let text = rule(&format!(r"route\((\s*['\x22])admin\.extensions\.{who}\.(?:index|patch|post|put|delete)\b")).replace_all(&text, "route(${1}extensions.{identifier}.admin.page").into_owned();
    let text = rule(&format!(r"(['\x22])admin\.extensions\.{who}\.index")).replace_all(&text, "${1}ext-{identifier}::admin.index").into_owned();
    rule(&format!(r"blueprint\.extensions\.{who}\.")).replace_all(&text, "{viewcontext}.").into_owned()
}

/// The words byp fills in. A text that means them literally gets a ! in front.
fn literal(path: &str, text: &str) -> String {
    let words = rule(r"(.?)\{(identifier[\^!]?|name!?|author|version|random|timestamp|mode|target|is_target|root(?:/public|/data|/fs)?|webroot(?:/public|/fs)?|viewcontext|appcontext|engine|fs(?:/private)?|runtime)\}");
    words.replace_all(text, |found: &Captures| {
        let (before, word) = (&found[1], &found[2]);
        let code = bare::script(path) && !word.contains('/') && !word.starts_with("identifier") && !matches!(word, "appcontext" | "is_target") && !matches!(before, "'" | "\"");
        if code || matches!(before, "$" | "!") { found[0].to_string() } else { format!("{before}!{{{word}}}") }
    }).into_owned()
}

/// How extensions for the first versions of v1 wrote {name}: ^#name#^ or __name__.
fn old_words(text: &str) -> String {
    rule(r"\^#(version|author|name|identifier|path|datapath|publicpath|installmode|blueprintversion|timestamp|componentroot)#\^|__(version|author|name|identifier|path|datapath|publicpath|installmode|blueprintversion|timestamp|componentroot)__").replace_all(text, |found: &Captures| {
        match found.get(1).or_else(|| found.get(2)).map_or("", |word| word.as_str()) {
            "path" => "{root}".to_string(),
            "datapath" => "{root/data}".into(),
            "publicpath" => "{root/public}".into(),
            "installmode" => "{mode}".into(),
            "blueprintversion" => "{target}".into(),
            "componentroot" => "@blueprint/extensions/{identifier}".into(),
            word => format!("{{{word}}}"),
        }
    }).into_owned()
}

/// Only three addresses are different on v2: the page under Admin, shared files and stored files.
/// /api/client, /api/application and the web routes under /extensions/<id> are the same, so they stay.
fn addresses(id: &str, shared: &[String], text: &str) -> String {
    let who = format!(r"(?:\{{identifier\}}|{id})");
    let text = rule(&format!(r"([\w\}}]?)/fs/extensions/{who}([^\w-]|$)")).replace_all(text, |found: &Captures| if found[1].is_empty() { format!("{{webroot/fs}}{}", &found[2]) } else { found[0].to_string() }).into_owned();
    let text = rule(&format!(r"(/api/\w+|/admin|/fs|/assets|\w)?/extensions/{who}/([\w./-]+)")).replace_all(&text, |found: &Captures| {
        if found.get(1).is_none() && shared.iter().any(|file| *file == found[2]) { format!("{{webroot/public}}/{}", &found[2]) } else { found[0].to_string() }
    }).into_owned();
    // A script asks the API, a link opens the page.
    let text = rule(&format!(r"((?:fetch|\.(?:get|post|put|patch|delete|ajax))\s*\(\s*['\x22`])/admin/extensions/{who}([^\w-]|$)")).replace_all(&text, "${1}/api/admin/extensions/{identifier}/page${2}").into_owned();
    rule(&format!(r"(/api)?/admin/extensions/{who}([^\w-]|$)")).replace_all(&text, |found: &Captures| if found.get(1).is_some() { found[0].to_string() } else { format!("/panel/{{identifier}}{}", &found[2]) }).into_owned()
}

fn look(path: &str, text: &str, todo: &mut Todo) {
    let mut add = |what: String| {
        todo.entry(what).or_default().insert(path.to_string());
    };
    if path.ends_with(".php") {
        for name in rule(r"\\?Pterodactyl(?:\\\w+)+").find_iter(text).map(|m| m.as_str().trim_start_matches('\\')) {
            let own = name.starts_with("Pterodactyl\\Http\\Controllers\\Admin\\Extensions");
            // A name may stand for a folder of classes: use Pterodactyl\Models;
            if !own && !CLASSES.lines().any(|c| c.trim() == name || c.starts_with(&format!("{name}\\"))) {
                add(format!("v2 has no {name}"));
            }
        }
        if text.contains("DB::table('settings')") || text.contains("DB::table(\"settings\")") {
            add("reads the settings table of the panel, which v2 has changed; use $blueprint->dbGet()".into());
        }
        if text.contains("AlertsMessageBag") {
            add("shows messages with AlertsMessageBag, use $blueprint->alert()".into());
        }
        if rule(r"->notify(After|Now)\(").is_match(text) {
            add("calls notifyAfter or notifyNow, which did nothing in v1 either; use $blueprint->alert()".into());
        }
        if text.contains("->extensionMetadata(") {
            add("calls extensionMetadata, which always answers null here, because Byteprint asks no shop".into());
        }
        if rule(r"\b(shell_exec|exec|system|passthru|proc_open|popen)\s*\(").is_match(text) {
            add("starts a program on the server. The panel in Docker has no bash and its files cannot be changed; do it in PHP with Storage::disk({fs}), see docs/recipes.md".into());
        }
    }
    if path.ends_with(".blade.php") {
        if text.contains("@extends(") || text.contains("@section(") {
            add("extends a page of the v1 admin area; keep only what is inside it".into());
        }
        if rule(r"\$\(\s*['\x22(]|jQuery|\$\.(ajax|get|post)|\.modal\(").is_match(text) {
            add("uses jQuery, which v2 does not have".into());
        }
    }
    if [".tsx", ".ts", ".jsx", ".js"].iter().any(|e| path.ends_with(e)) {
        for found in rule(r#"(?:from|import)\s*\(?\s*['"]([^'"]+)['"]"#).captures_iter(text) {
            let name = &found[1];
            let own = name.starts_with("@blueprint/extensions/");
            let known = own || conf::MODULES.iter().any(|(m, _)| *m == name) || name.starts_with('.') || matches!(name, "react" | "react-dom" | "react-dom/client" | "react/jsx-runtime" | "@tanstack/react-query") || name.starts_with("@pterodactyl/sdk");
            if !known && (name.starts_with("@/") || name.starts_with("@blueprint/") || name.starts_with("@definitions/") || name.starts_with("@feature/")) {
                add(format!("needs {name} of the v1 panel; use the part of @pterodactyl/sdk that does it"));
            }
        }
    }
}

pub fn run(ui: &mut Ui, from: &str) -> Result<Value, String> {
    make(ui, from, Path::new(""))
}

fn make(ui: &mut Ui, from: &str, at: &Path) -> Result<Value, String> {
    let files = read(Path::new(from))?;
    let raw = String::from_utf8_lossy(&files["conf.yml"]).into_owned();
    let (target, flags) = Conf::parse(&raw).map(|c| (c.get("info.target").unwrap_or_default(), c.get("info.flags").unwrap_or_default()))?;
    let flag = |name: &str| flags.split(',').any(|f| f.trim() == name);
    let old = target.starts_with("alpha-") || target.starts_with("indev-") || flag("forceLegacyPlaceholders");
    // Words of its own that only look like ours are marked, so that ours can be used.
    let literally = old || flag("ignorePlaceholders");
    let kept: Vec<&str> = flags.split(',').map(str::trim).filter(|f| !f.is_empty() && !matches!(*f, "ignorePlaceholders" | "forceLegacyPlaceholders")).collect();
    let raw = rule(r"(?m)^(\s+flags:\s*).*$").replace(&raw, |found: &Captures| format!("{}\"{}\"", &found[1], kept.join(","))).into_owned();
    let raw = rule(r#"(?m)^(\s*target:\s*).*$"#).replace(&raw, "${1}\"2.0\"").into_owned();
    let conf = Conf::parse(&raw)?;
    let id = conf.get("info.identifier").ok_or("conf.yml needs info.identifier.")?;
    if !crate::package::valid_id(&id) {
        return Err(format!("info.identifier {} is not allowed on v2. Use small letters, digits and hyphens.", plain(&id)));
    }
    if id == crate::admin::ID {
        return Err(format!("The name {id} belongs to Byteprint itself. Give the extension another info.identifier in its conf.yml first."));
    }
    // Nothing of a stranger's package is written before every path in it was looked at.
    if let Some(why) = conf.leaves() {
        return Err(format!("{why}. Nothing was written. Ask its maker, or correct conf.yml in the package first."));
    }
    let folder = &at.join(&id);
    if folder.exists() {
        return Err(format!("There is already something called {id} here. Run this in an empty folder."));
    }
    let mut todo = Todo::new();
    let mut packages = BTreeMap::new();
    let mut changed = 0;
    let components = conf.get("dashboard.components").map(|c| c.trim_matches('/').trim_start_matches("./").to_string());
    let shared: Vec<String> = conf.get("data.public").map(|p| format!("{}/", p.trim_start_matches("./").trim_end_matches('/')))
        .map(|p| files.keys().filter_map(|k| k.strip_prefix(&p).map(String::from)).collect()).unwrap_or_default();
    let opacity = rule(r"\b((?:hover:|focus:|dark:|\w+:)*(?:bg|text|border)-[a-z]+(?:-\d+)?)\s+(?:hover:|focus:)*(?:bg|text|border)-opacity-(\d+)");
    let mut all = Files::new();
    for (path, bytes) in files {
        if path == "conf.yml" {
            all.insert(path, raw.clone().into_bytes());
            continue;
        }
        let known = ["php", "ts", "tsx", "js", "jsx", "css", "yml", "html", "sh"].iter().any(|e| path.ends_with(&format!(".{e}")));
        let Some(text) = known.then(|| std::str::from_utf8(&bytes).ok()).flatten() else {
            all.insert(path, bytes);
            continue;
        };
        let mut new = if literally { literal(&path, text) } else { text.to_string() };
        if old {
            new = old_words(&new);
        }
        new = addresses(&id, &shared, &new);
        // The page of the panel carries the same token under another name.
        new = rule(r"(meta\[name=\\?['\x22]?)_token\b").replace_all(&new, "${1}csrf-token").into_owned();
        if path.ends_with(".php") {
            new = php(&id, &new);
        }
        let script = [".tsx", ".ts", ".jsx", ".js"].iter().any(|e| path.ends_with(e));
        if script {
            new = opacity.replace_all(&new, "$1/$2").into_owned();
            for found in rule(r#"(?:from|import)\s*\(?\s*['"]([^'"./][^'"]*)['"]"#).captures_iter(&new) {
                if let Some((name, version)) = NPM.iter().find(|(n, _)| found[1] == **n || found[1].starts_with(&format!("{n}/"))) {
                    packages.insert(*name, *version);
                }
            }
            if new.contains("@fortawesome/react-fontawesome") {
                packages.insert("@fortawesome/fontawesome-svg-core", "^7");
            }
        }
        look(&path, &new, &mut todo);
        changed += usize::from(new != text);
        all.insert(path, new.into_bytes());
    }
    if let Some(components) = &components && !packages.is_empty() {
        let path = format!("{components}/package.json");
        all.entry(path).or_insert_with(|| (serde_json::to_string_pretty(&json!({"dependencies": packages})).unwrap_or_default() + "\n").into_bytes());
    }
    for (path, bytes) in &all {
        project::write_in(folder, path, bytes)?;
    }
    ui.step(Dot::Good, "Moved", &format!("{} files to {id}, {changed} of them adjusted", all.len()));
    let refused = styles(&id, &conf, &all, &mut todo);
    if !refused.is_empty() {
        for (file, what) in &refused {
            ui.step(Dot::Bad, "Refused", &format!("{file} repaints the panel ({}), so byp install will not take it as it is", plain(&what.join(", "))));
        }
        ui.line(&format!("  {} {}", ui.soft("A new look for the whole panel is a theme on v2:"), ui.cmd(&format!("byp create {id}-theme --template theme"))));
        ui.line(&ui.soft(&format!("  Styles for your own parts start with .{id}-x (components) or .{id}-page (admin page).")));
        ui.line(&ui.soft("  Whoever wants it as it is adds --allow-design."));
    }
    let mut notes = Vec::new();
    let state = match conf::Made::from(folder, false) {
        Ok(made) => {
            made.warnings.iter().for_each(|w| ui.step(Dot::Care, "Note", w));
            notes = made.warnings;
            None
        }
        Err(why) => Some(why),
    };
    let left = todo.len() + refused.len() + notes.len() + usize::from(state.is_some());
    for (what, files) in &todo {
        let names: Vec<&str> = files.iter().take(3).map(String::as_str).collect();
        ui.step(Dot::Care, "Look at", &format!("{}: {}", names.join(", "), plain(what)));
    }
    if let Some(why) = &state {
        ui.step(Dot::Bad, "Look at", why);
    }
    ui.line("");
    if left == 0 {
        ui.line(&ui.bold("Nothing left that byp knows of. Try it, then go through its pages yourself."));
    } else {
        ui.line(&ui.bold(&format!("{left} left to look at. Everything else is done.")));
    }
    ui.line(&format!("Try it on a test panel: {}", ui.cmd(&format!("cd {id} && byp dev"))));
    ui.line(&ui.soft("Check its licence before you share your version of it."));
    Ok(json!({"id": id, "files": all.len(), "changed": changed, "todo": todo, "notes": notes, "refused": refused, "problem": state}))
}

/// Which style files an install would refuse, and why. The same check as there.
fn styles(id: &str, conf: &Conf, all: &Files, todo: &mut Todo) -> Vec<(String, Vec<String>)> {
    let mut refused = Vec::new();
    for key in ["dashboard.css", "admin.css"] {
        let Some(path) = conf.get(key).map(|p| p.trim_start_matches("./").to_string()) else { continue };
        let Some(css) = all.get(&path).map(|bytes| String::from_utf8_lossy(bytes).replace("{identifier}", id)) else { continue };
        let found = style::check(&css, &conf::prefix(id), id);
        if !found.repaints.is_empty() {
            refused.push((path.clone(), found.repaints.into_iter().take(3).collect()));
        }
        if rule(r"-sc-\w+-\d|\.style-module_").is_match(&css) {
            todo.entry("styles parts of the v1 panel by names that v2 does not have, so those rules do nothing".into()).or_default().insert(path);
        }
    }
    refused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_v1_become_names_of_v2() {
        let old = "use Pterodactyl\\BlueprintFramework\\Libraries\\ExtensionLibrary\\Admin\\BlueprintAdminLibrary as Lib;\nuse Pterodactyl\\Contracts\\Repository\\SettingsRepositoryInterface;\nnamespace Pterodactyl\\BlueprintFramework\\Extensions\\cats;\nview('admin.extensions.{identifier}.index'); route('admin.extensions.cats.index'); view('blueprint.extensions.cats.a');";
        assert_eq!(php("cats", old), "use {runtime}\\Library as Lib;\nuse {runtime}\\Settings as SettingsRepositoryInterface;\nnamespace {appcontext};\nview('ext-{identifier}::admin.index'); route('extensions.{identifier}.admin.page'); view('{viewcontext}.a');");
    }

    #[test]
    fn nothing_is_written_outside() {
        let top = std::env::temp_dir().join(format!("byp-convert-{}", std::process::id()));
        let (from, at) = (top.join("from"), top.join("a/b"));
        std::fs::create_dir_all(from.join("components")).unwrap();
        std::fs::create_dir_all(&at).unwrap();
        std::fs::write(from.join("components/A.tsx"), "import useSWR from 'swr';\nimport styled from 'styled-components';\nimport { FontAwesomeIcon } from '@fortawesome/react-fontawesome';\n").unwrap();
        let mut ui = Ui::new(true, true);
        let absolute = top.join("c").to_string_lossy().replace('\\', "/");
        for path in ["../../c", absolute.as_str(), "components/../../../c"] {
            std::fs::write(from.join("conf.yml"), format!("info:\n  name: A\n  identifier: a-tool\n  version: 1.0.0\n  target: beta-2024-12\ndashboard:\n  components: '{path}'\n")).unwrap();
            let done = make(&mut ui, &from.to_string_lossy(), &at);
            assert!(done.is_err() || path == absolute, "{path}");
            assert!(!top.join("c").exists() && !top.join("a/c").exists(), "{path}");
            let _ = std::fs::remove_dir_all(at.join("a-tool"));
        }
        std::fs::write(from.join("conf.yml"), "info:\n  name: A\n  identifier: a-tool\n  version: 1.0.0\n  target: beta-2024-12\ndashboard:\n  components: components\n").unwrap();
        make(&mut ui, &from.to_string_lossy(), &at).unwrap();
        assert!(at.join("a-tool/components/package.json").is_file());
        std::fs::remove_dir_all(top).unwrap();
    }

    #[test]
    fn only_addresses_that_differ_are_changed() {
        let to = |text: &str| addresses("cats", &["img/a.png".into()], text);
        for same in ["http.get('/api/client/extensions/cats/todos')", "/api/application/extensions/cats/x", "/extensions/cats/hook", "/extensions/{identifier}", "/api/admin/extensions/cats/page", "/admin/extensions/catsup", "/fs/extensions/cats-two/a", "/admin/extensions/blueprint"] {
            assert_eq!(to(same), same);
        }
        assert_eq!(to("<img src='/extensions/cats/img/a.png'> /fs/extensions/{identifier}/b.txt"), "<img src='{webroot/public}/img/a.png'> {webroot/fs}/b.txt");
        assert_eq!(to("<a href=\"/admin/extensions/cats\"> fetch('/admin/extensions/cats', {"), "<a href=\"/panel/{identifier}\"> fetch('/api/admin/extensions/{identifier}/page', {");
        assert_eq!(php("cats", "route('admin.extensions.cats.delete', ['target' => 1])"), "route('extensions.{identifier}.admin.page', ['target' => 1])");
    }

    #[test]
    fn words_of_the_first_versions() {
        assert_eq!(old_words("^#identifier#^ __name__ cd ^#path#^; ^#datapath#^/a __componentroot__/b __construct"), "{identifier} {name} cd {root}; {root/data}/a @blueprint/extensions/{identifier}/b __construct");
        assert_eq!(literal("a.php", "{name} !{name} ${name} {root/data} {other}"), "!{name} !{name} ${name} !{root/data} {other}");
        assert_eq!(literal("a.tsx", "<b>{name}</b> '{name}' {identifier}"), "<b>{name}</b> '!{name}' !{identifier}");
    }

    #[test]
    fn missing_names_are_told() {
        let mut todo = Todo::new();
        look("a.php", "use Pterodactyl\\Models\\Server; use Pterodactyl\\Nothing\\Here;", &mut todo);
        look("a.tsx", "import a from '@/api/http'; import b from '@/api/nowhere';", &mut todo);
        assert_eq!(todo.keys().map(String::as_str).collect::<Vec<_>>(), ["needs @/api/nowhere of the v1 panel; use the part of @pterodactyl/sdk that does it", "v2 has no Pterodactyl\\Nothing\\Here"]);
    }
}
