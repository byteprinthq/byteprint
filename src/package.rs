//! Reading an extension package before the panel ever sees it.

use crate::{color, style};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path};

const MAX_ARCHIVE: u64 = 50 * 1024 * 1024;
const MAX_FILES: usize = 5000;
const MAX_UNPACKED: u64 = 200 * 1024 * 1024;

pub type Files = BTreeMap<String, Vec<u8>>;

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub requires: Requires,
    #[serde(default)]
    pub ui: Option<Interface>,
    #[serde(default)]
    pub theme: Option<Theme>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Theme {
    #[serde(default)]
    pub extends: Option<String>,
    #[serde(default)]
    pub schemes: Option<Vec<String>>,
    #[serde(default)]
    pub settings: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub stylesheet: Option<String>,
}

impl Manifest {
    pub fn is_theme(&self) -> bool {
        self.kind.as_deref() == Some("theme")
    }

    /// Whether the panel publishes files of it for the browser.
    pub fn has_pages(&self) -> bool {
        self.ui.is_some() || self.theme.as_ref().is_some_and(|t| t.stylesheet.is_some())
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Requires {
    #[serde(default)]
    pub panel: Option<String>,
    #[serde(default)]
    pub extensions: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Interface {
    #[serde(default)]
    pub prefix: Option<String>,
}

pub struct Package {
    pub manifest: Manifest,
    pub files: Files,
    pub archive: Vec<u8>,
}

pub fn valid_id(id: &str) -> bool {
    id.len() <= 48
        && id.starts_with(|c: char| c.is_ascii_lowercase())
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether a path from somebody else's package stays inside the folder it is joined to, on every system.
pub fn stays(path: &str) -> bool {
    !path.is_empty() && !path.starts_with('/') && !path.contains(['\\', ':', '\0']) && path.split('/').all(|part| part == "." || part.is_empty() || !part.chars().all(|c| c == '.' || c == ' '))
}

/// Text from a package or the panel, safe to show in a terminal.
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        match c {
            // A colour or cursor command goes completely, up to its last letter.
            '\u{1b}' if rest.peek() == Some(&'[') => while rest.next().is_some_and(|c| c == '[' || !('@'..='~').contains(&c)) {},
            c if c.is_control() => out.push(' '),
            // Invisible marks that turn text around can make a name look like another one.
            '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => {}
            c => out.push(c),
        }
    }
    out
}

/// PHP writes an empty list where nothing was mapped, and the panel takes that as it is meant.
fn as_php_means(mut all: serde_json::Value) -> serde_json::Value {
    let empty = |v: &serde_json::Value| v.as_array().is_some_and(Vec::is_empty);
    for place in ["/requires/extensions", "/requires", "/theme/settings", "/theme", "/ui"] {
        if let Some(value) = all.pointer_mut(place).filter(|v| empty(v)) {
            *value = serde_json::json!({});
        }
    }
    all
}

/// An extension the panel has accepted. The panel's word counts: what byp does not understand is left out, and it is never missing.
/// The second answer is false when nothing of it could be read. `version` is the panel's word for it.
pub fn installed_manifest(id: &str, bytes: &[u8], version: &str) -> (Manifest, bool) {
    if let Ok(manifest) = parse_manifest(bytes).map(|m| Manifest { id: id.into(), ..m }) {
        return (manifest, true);
    }
    let all = serde_json::from_slice(bytes).map(as_php_means).unwrap_or_default();
    let words = |key: &str| all[key].as_str().map(plain);
    let part = |key: &str| all[key].clone();
    let manifest = Manifest {
        id: id.into(),
        name: words("name").unwrap_or_else(|| id.into()),
        version: words("version").unwrap_or_else(|| plain(version)),
        description: words("description"),
        kind: words("type"),
        requires: serde_json::from_value(part("requires")).unwrap_or_default(),
        ui: serde_json::from_value(part("ui")).unwrap_or_default(),
        theme: serde_json::from_value(part("theme")).unwrap_or_default(),
    };
    (manifest, all.is_object())
}

pub fn parse_manifest(bytes: &[u8]) -> Result<Manifest, String> {
    let all = serde_json::from_slice(bytes).map(as_php_means).map_err(|e| {
        let hint = if bytes.starts_with(b"\xef\xbb\xbf") { " Save it as UTF-8 without BOM." } else { "" };
        format!("extension.json cannot be read, there is a mistake near line {}: {e}.{hint}", e.line())
    })?;
    let mut manifest: Manifest = serde_json::from_value(all).map_err(|e| format!("extension.json cannot be read: {e}. There is a mistake in it, or it was made for a newer byp: byp self-update"))?;
    if manifest.version.is_empty() || manifest.version.len() > 64 || !manifest.version.chars().all(|c| c.is_ascii_alphanumeric() || ".-+_".contains(c)) {
        return Err("extension.json has a version that is not allowed. Use a number such as 1.0.0.".into());
    }
    if !valid_id(&manifest.id) {
        return Err("extension.json has an id that is not allowed.".into());
    }
    // A theme needs the one it is built on, whether it says so twice or not.
    if let Some(parent) = manifest.theme.as_ref().and_then(|t| t.extends.clone()).filter(|p| p != "classic") {
        manifest.requires.extensions.entry(parent).or_insert_with(|| "*".into());
    }
    manifest.name = plain(&manifest.name);
    manifest.version = plain(&manifest.version);
    manifest.description = manifest.description.map(|d| plain(&d));
    Ok(manifest)
}

/// The same content always gives the same value, whatever built the archive.
pub fn content_hash(files: &Files) -> String {
    let mut all = Sha256::new();
    for (path, bytes) in files {
        all.update(path.as_bytes());
        all.update([0]);
        all.update(Sha256::digest(bytes));
    }
    hex(&all.finalize())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The colours of a theme for each scheme it offers, with the settings an owner starts with.
pub fn theme_colours(manifest: &Manifest, files: &Files) -> Vec<(String, color::Tokens)> {
    let Some(theme) = &manifest.theme else { return Vec::new() };
    let css = files.get("dist/theme.css").map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default();
    let schemes = theme.schemes.clone().filter(|s| !s.is_empty()).unwrap_or_else(|| vec!["dark".into()]);
    schemes.into_iter().filter(|s| s == "dark" || s == "light").map(|scheme| {
        let mut tokens = color::tokens(&css, &scheme);
        for setting in theme.settings.values() {
            if let (Some(token), Some(value)) = (setting["token"].as_str(), setting["default"].as_str()) {
                tokens.insert(token.into(), value.into());
            }
        }
        (scheme, tokens)
    }).collect()
}

/// Colours an extension brings itself, which stay the same whatever theme is on.
pub fn fixed_colours(files: &Files) -> Vec<String> {
    let mut all: Vec<String> = files.iter()
        .filter(|(path, _)| path.starts_with("dist/") && path.ends_with(".css"))
        .flat_map(|(_, bytes)| color::fixed(&String::from_utf8_lossy(bytes)))
        .collect();
    all.sort();
    all.dedup();
    all
}

pub fn design(manifest: &Manifest, files: &Files) -> style::Findings {
    let mut all = style::Findings::default();
    let Some(ui) = &manifest.ui else { return all };
    if manifest.is_theme() {
        return all; // Repainting the panel is what a theme is for.
    }
    let prefix = ui.prefix.clone().unwrap_or_else(|| manifest.id.clone());
    for (path, bytes) in files {
        if path.starts_with("dist/") && path.ends_with(".css") {
            let found = style::check(&String::from_utf8_lossy(bytes), &prefix, &manifest.id);
            all.repaints.extend(found.repaints);
            all.unprefixed.extend(found.unprefixed);
        }
    }
    all
}

/// What stays with the developer: the panel needs none of it. Hidden files (.env, .git) stay as well.
const LEFT_OUT: &[&str] = &["node_modules", "after", "package.json", "package-lock.json", "tsconfig.json", "vite.config.mjs", "postcss.config.mjs"];

impl Package {
    /// Something from outside. Byteprint's own section never comes this way.
    pub fn open(path: &Path) -> Result<Self, String> {
        let package = Self::unchecked(path)?;
        package.not_ours()?;
        Ok(package)
    }

    pub fn not_ours(&self) -> Result<(), String> {
        if self.manifest.id == crate::admin::ID { Err("The name byteprint belongs to Byteprint itself. An extension needs a name of its own, in conf.yml or extension.json.".into()) } else { Ok(()) }
    }

    fn unchecked(path: &Path) -> Result<Self, String> {
        if path.is_dir() {
            return Self::from_folder(path);
        }
        let size = std::fs::metadata(path).map_err(|e| format!("{} cannot be read: {e}.", path.display()))?.len();
        if size > MAX_ARCHIVE {
            return Err("The file is larger than 50 MB, the most a panel accepts.".into());
        }
        Self::from_archive(std::fs::read(path).map_err(|e| format!("{} cannot be read: {e}.", path.display()))?)
    }

    pub fn from_archive(archive: Vec<u8>) -> Result<Self, String> {
        let mut zip = zip::ZipArchive::new(Cursor::new(&archive)).map_err(|_| "This is not an extension package.".to_string())?;
        if zip.len() > MAX_FILES {
            return Err(format!("The package holds more than {MAX_FILES} files."));
        }
        let mut files = Files::new();
        let mut left = MAX_UNPACKED;
        for n in 0..zip.len() {
            let mut entry = zip.by_index(n).map_err(|e| format!("The package is damaged: {e}."))?;
            let name = entry.name().map_err(|e| format!("The package is damaged: {e}."))?.to_string();
            if name.contains('\\') {
                return Err(format!("The package was made with a tool that writes wrong file names: {}. Make it with byp package.", plain(&name)));
            }
            let safe = !name.contains('\0')
                && !name.contains(':')
                && !name.starts_with('/')
                && Path::new(&name).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
            if !safe {
                return Err(format!("The package tries to write outside its own folder: {}.", plain(&name)));
            }
            if entry.is_symlink() {
                return Err(format!("The package contains a link, which is not allowed: {}.", plain(&name)));
            }
            if entry.is_dir() || name.ends_with('/') {
                continue;
            }
            // The panel reads ./a and a as the same file, so byp has to as well.
            let name = Path::new(&name).components().filter_map(|c| if let Component::Normal(part) = c { part.to_str() } else { None }).collect::<Vec<_>>().join("/");
            let mut bytes = Vec::new();
            entry.by_ref().take(left + 1).read_to_end(&mut bytes).map_err(|e| format!("The package is damaged: {e}."))?;
            left = left.checked_sub(bytes.len() as u64).ok_or("The package unpacks to more than 200 MB.")?;
            if files.insert(name.clone(), bytes).is_some() {
                return Err(format!("The package holds {} twice.", plain(&name)));
            }
        }
        drop(zip);
        // A package may sit inside one top folder; the panel accepts that too.
        if !files.contains_key("extension.json") {
            let top = files.keys().next().and_then(|k| k.split_once('/')).map(|(t, _)| format!("{t}/"));
            if let Some(top) = top.filter(|t| files.contains_key(&format!("{t}extension.json")) && files.keys().all(|k| k.starts_with(t.as_str()))) {
                files = files.into_iter().map(|(k, v)| (k[top.len()..].to_string(), v)).collect();
            }
        }
        let manifest = parse_manifest(files.get("extension.json").ok_or("There is no extension.json in this package.")?)?;
        Ok(Package { manifest, files, archive })
    }

    fn from_folder(folder: &Path) -> Result<Self, String> {
        fn walk(root: &Path, dir: &Path, files: &mut Files, total: &mut u64) -> Result<(), String> {
            let entries = std::fs::read_dir(dir).map_err(|e| format!("{} cannot be read: {e}.", dir.display()))?;
            for entry in entries.flatten() {
                let (path, name) = (entry.path(), entry.file_name().to_string_lossy().to_string());
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                let source = [".ts", ".tsx", ".map", ".byp", ".pteroext"].iter().any(|end| name.ends_with(end));
                if kind.is_symlink() || source || name.starts_with('.') || LEFT_OUT.contains(&name.as_str()) {
                    continue;
                }
                if kind.is_dir() {
                    walk(root, &path, files, total)?;
                    continue;
                }
                *total += entry.metadata().map_or(0, |m| m.len());
                if files.len() >= MAX_FILES || *total > MAX_UNPACKED {
                    return Err("The folder is too large for an extension package.".into());
                }
                let key = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                files.insert(key, std::fs::read(&path).map_err(|e| format!("{} cannot be read: {e}.", path.display()))?);
            }
            Ok(())
        }
        let mut files = Files::new();
        walk(folder, folder, &mut files, &mut 0)?;
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for (path, bytes) in &files {
            zip.start_file(path, options).and_then(|()| Ok(zip.write_all(bytes)?)).map_err(|e| e.to_string())?;
        }
        Self::from_archive(zip.finish().map_err(|e| e.to_string())?.into_inner())
    }

    /// Modules the panel does not share. A browser cannot load a script that asks for them.
    pub fn missing_modules(&self) -> Vec<String> {
        const SHARED: &[&str] = &["react", "react/jsx-runtime", "react-dom", "react-dom/client", "@tanstack/react-query", "@pterodactyl/sdk", "@pterodactyl/sdk/api", "@pterodactyl/sdk/theme"];
        let mut missing = Vec::new();
        for (_, bytes) in self.files.iter().filter(|(path, _)| path.starts_with("dist/") && path.ends_with(".js")) {
            for line in String::from_utf8_lossy(bytes).split([';', '\n']).map(str::trim).filter(|l| l.starts_with("import")) {
                let name = line.trim_end().strip_suffix(['"', '\'']).and_then(|l| l.rsplit(['"', '\'']).next()).unwrap_or_default();
                if !name.is_empty() && !name.starts_with(['.', '/']) && !SHARED.contains(&name) && !missing.iter().any(|m| m == name) {
                    missing.push(plain(name));
                }
            }
        }
        missing
    }

    pub fn has_migrations(&self) -> bool {
        self.files.keys().any(|k| k.starts_with("database/migrations/"))
    }
}

/// Lists and kits carry the number of their format. It is read before everything else, as a later one may look different in all the rest.
pub fn is_later(bytes: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(bytes).is_ok_and(|all| all["format"].as_u64().is_some_and(|n| n > 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zipped(entries: &[(&str, &str)]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    const GOOD: &str = r#"{"id":"good","name":"Go\u001bod","version":"1.0.0"}"#;

    #[test]
    fn reads_flat_and_nested_packages_the_same() {
        let flat = Package::from_archive(zipped(&[("extension.json", GOOD), ("a.php", "x")])).unwrap();
        let nested = Package::from_archive(zipped(&[("good/extension.json", GOOD), ("good/a.php", "x")])).unwrap();
        assert_eq!(content_hash(&flat.files), content_hash(&nested.files));
        assert_eq!(flat.manifest.name, "Go od");
    }

    #[test]
    fn a_name_told_twice_differently_fools_nobody() {
        // A zip names every file in front of it and once more in the list at its end. The panel goes by the list.
        let mut fooled = zipped(&[("extension.json", GOOD), ("a.php", "x")]);
        let at = fooled.windows(5).position(|w| w == b"a.php").unwrap();
        fooled[at] = b'b';
        if let Ok(package) = Package::from_archive(fooled) {
            assert!(package.files.contains_key("a.php") && !package.files.contains_key("b.php"));
        }
    }

    #[test]
    fn refuses_paths_outside_the_package() {
        for bad in ["../x", "a/../../x", "/etc/x", "..\\x", "C:/x"] {
            assert!(Package::from_archive(zipped(&[("extension.json", GOOD), (bad, "x")])).is_err(), "{bad}");
        }
    }

    #[test]
    fn finds_modules_the_panel_does_not_share() {
        let js = "import { x } from 'react';\nimport y from \"lodash\";\nimport './a.js';import*as z from\"vue\"";
        let package = Package::from_archive(zipped(&[("extension.json", GOOD), ("dist/client.js", js)])).unwrap();
        assert_eq!(package.missing_modules(), ["lodash", "vue"]);
    }

    #[test]
    fn shows_names_without_tricks() {
        assert_eq!(plain("a\u{1b}[31mb\u{1b}[0m\u{202e}c\n"), "abc ");
        assert_eq!(plain("\u{1b}["), "");
    }

    #[test]
    fn refuses_bad_ids() {
        for bad in ["", "A", "../x", "a b", "-a", "a;b", "a\n"] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert!(valid_id("player-manager2"));
    }

    #[test]
    fn one_name_for_one_file() {
        assert!(Package::from_archive(zipped(&[("extension.json", GOOD), ("./extension.json", GOOD)])).is_err());
        assert!(Package::from_archive(zipped(&[("extension.json", GOOD), ("./database/migrations/a.php", "")])).unwrap().has_migrations());
    }

    #[test]
    fn hidden_files_stay_at_home() {
        let folder = std::env::temp_dir().join(format!("byp-hidden-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(".git")).unwrap();
        for (name, text) in [("extension.json", GOOD), (".env", "SECRET=1"), (".git/config", "x")] {
            std::fs::write(folder.join(name), text).unwrap();
        }
        let package = Package::open(&folder).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        assert_eq!(package.files.keys().collect::<Vec<_>>(), ["extension.json"]);
    }

    #[test]
    fn a_later_format_is_known_whatever_else_it_holds() {
        assert!(is_later(br#"{"format": 2, "extensions": {"new": "shape"}}"#));
        assert!(!is_later(br#"{"format": 1, "extensions": []}"#));
        assert!(!is_later(b"not json"));
    }
}
