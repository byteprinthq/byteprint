//! Projects written in React and TypeScript: the kit, the build, the check, and the panel's own parts to start from.

use crate::ops;
use crate::package::plain;
use crate::ui::{Dot, Ui};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;

const SDK: &[u8] = include_bytes!("../kit/pterodactyl-sdk.tgz");
const NODE_IMAGE: &str = "node:24-alpine";
const TOOL: &str = "node_modules/@pterodactyl/sdk/bin/pterodactyl-theme.mjs";

type Files = Vec<(&'static str, &'static str)>;

macro_rules! file {
    ($from:literal, $to:literal) => {
        ($to, include_str!(concat!("../templates/", $from, "/", $to)))
    };
}

pub fn shared() -> Files {
    vec![file!("layout", "package.json"), file!("layout", "tsconfig.json"), (".npmrc", "# npm 10 stops with \"edgesOut\" without this.\nlegacy-peer-deps=true\n"), (".gitignore", "node_modules\n.kit\n*.byp\n*.pteroext\n")]
}

pub fn layout() -> Files {
    vec![
        file!("layout", "README.md"),
        file!("layout", "vite.config.mjs"),
        file!("layout", "postcss.config.mjs"),
        file!("layout", "src/theme.tsx"),
        file!("layout", "src/theme.css"),
        file!("layout", "src/parts.ts"),
        file!("layout", "src/views/Frame.tsx"),
        file!("layout", "src/views/AreaFrame.tsx"),
        file!("layout", "src/views/AreaMenu.tsx"),
        file!("layout", "src/views/menuItem.ts"),
        file!("layout", "src/views/SearchBox.tsx"),
        file!("layout", "src/views/ServerFrame.tsx"),
        file!("layout", "src/views/ServerGrid.tsx"),
        file!("layout", "src/views/ServerCard.tsx"),
        file!("layout", "src/views/ServerNumbers.tsx"),
        file!("layout", "src/views/ConsolePage.tsx"),
        file!("layout", "src/views/SignInLayout.tsx"),
    ]
}

pub fn react() -> Files {
    vec![
        file!("react", "README.md"),
        file!("react", "vite.config.mjs"),
        file!("react", "postcss.config.mjs"),
        file!("react", "src/index.tsx"),
        file!("react", "src/styles.css"),
        file!("react", "src/Page.tsx"),
        file!("react", "src/Welcome.tsx"),
    ]
}

/// A folder that has to be built before a panel can use it.
pub fn is(folder: &Path) -> bool {
    folder.join("package.json").is_file() && folder.join("vite.config.mjs").is_file()
}

pub fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if std::fs::read(path).is_ok_and(|now| now == bytes) {
        return Ok(());
    }
    if path.is_symlink() {
        return Err(format!("{} is a link. Delete it and run this again.", path.display()));
    }
    let new: Vec<&Path> = path.ancestors().take_while(|p| !p.as_os_str().is_empty() && !p.exists()).collect();
    std::fs::create_dir_all(path.parent().unwrap_or(path)).and_then(|()| std::fs::write(path, bytes)).map_err(|e| format!("{} cannot be written: {e}.", path.display()))?;
    give(&new);
    Ok(())
}

/// The same for a path that came with somebody else's extension: it never leaves the folder, not through a link either.
pub fn write_in(folder: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    if !crate::package::stays(path) {
        return Err(format!("{} would be written outside of {}. Nothing of it was written.", crate::package::plain(path), folder.display()));
    }
    let mut at = folder.to_path_buf();
    for part in std::iter::once("").chain(path.split('/')) {
        at.push(part);
        if at.is_symlink() {
            return Err(format!("{} is a link. Delete it and run this again.", at.display()));
        }
    }
    write(&folder.join(path), bytes)
}

/// With sudo, new files belong to whoever owns the folder they are in, not to root.
#[cfg(unix)]
fn give(new: &[&Path]) {
    use std::os::unix::fs::{MetadataExt, lchown};
    let Some(top) = new.last().filter(|_| crate::panel::is_root()) else { return };
    let above = top.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let Ok(about) = std::fs::metadata(above) else { return };
    for path in new {
        let _ = lchown(path, Some(about.uid()), Some(about.gid()));
    }
}

#[cfg(not(unix))]
fn give(_: &[&Path]) {}

/// Building runs the code of the project, so with sudo it runs as the owner of the folder and away from the terminal.
#[cfg(unix)]
fn as_owner(command: Command, folder: &Path) -> Command {
    use std::os::unix::{fs::MetadataExt, process::CommandExt};
    let Some(about) = std::fs::metadata(folder).ok().filter(|m| m.uid() != 0 && crate::panel::is_root()) else { return command };
    let mut c = Command::new("setsid");
    c.arg(command.get_program()).args(command.get_args()).uid(about.uid()).gid(about.gid());
    let people = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let home = people.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|p| p.get(2) == Some(&about.uid().to_string().as_str())).and_then(|p| p.get(5).map(|h| h.to_string()));
    c.env("HOME", home.unwrap_or_else(|| "/tmp".into())).current_dir(folder);
    c
}

#[cfg(not(unix))]
fn as_owner(command: Command, _: &Path) -> Command {
    command
}

/// The panel's kit for makers is not on npm, so byp brings it along.
pub fn kit(folder: &Path) -> Result<(), String> {
    if folder.join(".kit").is_symlink() || folder.join("node_modules").is_symlink() {
        return Err(".kit or node_modules is a link. Delete it and run this again.".into());
    }
    write(&folder.join(".kit/pterodactyl-sdk.tgz"), SDK)?;
    write(&folder.join(".kit/check.config.mjs"), include_bytes!("../kit/check.config.mjs"))?;
    write(&folder.join(".kit/check.spec.tsx"), include_bytes!("../kit/check.spec.tsx"))
}

/// Changes whenever a file of the project is saved.
pub fn stamp(folder: &Path) -> String {
    fn walk(dir: &Path, all: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if matches!(name.as_str(), "node_modules" | "dist" | ".kit" | ".byteprint" | ".git" | "package-lock.json") || name.ends_with(".byp") || name.ends_with(".pteroext") {
                continue;
            }
            let Ok(about) = entry.metadata() else { continue };
            if about.is_dir() {
                walk(&entry.path(), all);
            } else {
                let time = about.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
                all.push(format!("{} {} {time}", entry.path().display(), about.len()));
            }
        }
    }
    let mut all = Vec::new();
    walk(folder, &mut all);
    all.sort();
    all.join("\n")
}

/// Node on this machine when it is new enough, else Node in Docker.
enum Runner {
    Here(String),
    Docker,
}

impl Runner {
    fn find() -> Result<Self, String> {
        let answer = |program: &str, word: &str| Command::new(program).arg(word).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        if std::env::var("BYP_NODE").as_deref() != Ok("docker") {
            let version = answer("node", "--version").unwrap_or_default();
            let mut numbers = version.trim_start_matches('v').split('.').map(|n| n.parse::<u32>().unwrap_or(0));
            if (numbers.next().unwrap_or(0), numbers.next().unwrap_or(0)) >= (22, 12) {
                return Ok(Runner::Here(version));
            }
        }
        if answer("docker", "--version").is_some() { Ok(Runner::Docker) } else { Err("Building needs Node 22.12 or newer, or Docker. Neither was found on this machine.".into()) }
    }

    fn name(&self) -> String {
        match self {
            Runner::Here(version) => format!("node {version} {}", std::env::consts::OS),
            Runner::Docker => NODE_IMAGE.into(),
        }
    }

    fn run(&self, folder: &Path, words: &[&str]) -> Result<(bool, String), String> {
        let mut command = match self {
            Runner::Here(_) => {
                let mut c = Command::new(if words[0] == "npm" { npm() } else { words[0] });
                c.args(&words[1..]).current_dir(folder);
                as_owner(c, folder)
            }
            Runner::Docker => {
                let place = std::path::absolute(folder).map_err(|e| e.to_string())?;
                let mut c = Command::new("docker");
                c.args(["run", "--rm", "-e", "HOME=/tmp", "-e", "NO_COLOR=1", "-w", "/work", "-v"]).arg(format!("{}:/work", place.display()));
                #[cfg(unix)]
                if let Ok(about) = std::fs::metadata(folder) {
                    use std::os::unix::fs::MetadataExt;
                    c.args(["--user", &format!("{}:{}", about.uid(), about.gid())]);
                }
                c.arg(NODE_IMAGE).args(words);
                c
            }
        };
        let done = command.env("NO_COLOR", "1").output().map_err(|e| format!("{} could not be started: {e}.", words[0]))?;
        Ok((done.status.success(), format!("{}\n{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr))))
    }
}

fn npm() -> &'static str {
    if cfg!(windows) { "npm.cmd" } else { "npm" }
}

/// Installs what the project names, once, and again after package.json or the runner changes.
fn ready(ui: &mut Ui, folder: &Path) -> Result<Runner, String> {
    kit(folder)?;
    let runner = Runner::find()?;
    let wanted = format!("{}\n{}", runner.name(), std::fs::read_to_string(folder.join("package.json")).map_err(|e| format!("package.json cannot be read: {e}."))?);
    let mark = folder.join("node_modules/.byp");
    if std::fs::read_to_string(&mark).is_ok_and(|now| now == wanted) {
        return Ok(runner);
    }
    ui.busy("Getting the build tools, a minute or two the first time");
    let (fine, said) = runner.run(folder, &["npm", "install", "--ignore-scripts", "--no-audit", "--no-fund", "--loglevel=error"])?;
    ui.quiet();
    if !fine {
        return Err(format!("The build tools could not be installed.\n{}", last(&said, 8)));
    }
    write(&mark, wanted.as_bytes())?;
    ui.step(Dot::Good, "Tools", "installed in node_modules");
    Ok(runner)
}

fn last(said: &str, most: usize) -> String {
    let lines: Vec<String> = said.lines().map(plain).filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(most)..].join("\n")
}

/// The part of a build's answer that says what is wrong.
fn trouble(said: &str) -> String {
    let lines: Vec<String> = said.lines().map(plain).filter(|l| !l.trim().is_empty()).collect();
    let from = lines.iter().position(|l| l.to_lowercase().contains("error")).unwrap_or(lines.len().saturating_sub(12));
    lines[from..].iter().filter(|l| !l.trim_start().starts_with("at ")).take(14).cloned().collect::<Vec<_>>().join("\n")
}

pub fn build(ui: &mut Ui, folder: &Path) -> Result<(), String> {
    let runner = ready(ui, folder)?;
    ui.busy("Building");
    let (fine, said) = runner.run(folder, &["node", "node_modules/vite/bin/vite.js", "build", "--logLevel", "error"])?;
    ui.quiet();
    if !fine {
        return Err(format!("It does not build yet.\n{}", trouble(&said)));
    }
    for entry in std::fs::read_dir(folder.join("dist")).into_iter().flatten().flatten() {
        let raw = entry.path().extension().is_some_and(|e| e == "css") && entry.file_name() != "theme-source.css" && std::fs::read_to_string(entry.path()).is_ok_and(|css| css.contains("@tailwind "));
        if raw {
            return Err("Tailwind did not run, so your classes would have no effect. Put postcss.config.mjs back:\nexport default { plugins: { '@tailwindcss/postcss': {} } };".into());
        }
    }
    ui.step(Dot::Good, "Build", "done");
    Ok(())
}

/// Types, and for a theme every part drawn with the panel's own test data.
pub fn check(ui: &mut Ui, folder: &Path) -> Result<(), String> {
    let runner = ready(ui, folder)?;
    ui.busy("Checking the code and drawing every part");
    let theme = folder.join("src/parts.ts").is_file();
    let (types, drawn) = std::thread::scope(|both| {
        let types = both.spawn(|| runner.run(folder, &["node", "node_modules/typescript/bin/tsc", "--pretty", "false"]));
        let drawn = theme.then(|| runner.run(folder, &["node", "node_modules/vitest/vitest.mjs", "run", "--config", ".kit/check.config.mjs", "--reporter=json"]));
        (types.join().unwrap_or_else(|_| Err("The code check stopped.".into())), drawn)
    });
    ui.quiet();
    let (fine, said) = types?;
    if !fine {
        return Err(format!("The code has mistakes.\n{}", last(&said, 200).lines().take(12).collect::<Vec<_>>().join("\n")));
    }
    ui.step(Dot::Good, "Code", "no mistakes found");
    let Some(drawn) = drawn else { return Ok(()) };
    let (_, said) = drawn?;
    let start = said.find("{\"").ok_or_else(|| format!("The parts could not be drawn.\n{}", trouble(&said)))?;
    let answer = serde_json::Deserializer::from_str(&said[start..]).into_iter::<Value>().next().and_then(Result::ok).ok_or("The answer of the check cannot be read.")?;
    let parts = verdict(&answer)?;
    ui.step(Dot::Good, "Parts", &format!("{parts} drawings of your parts, all fine"));
    Ok(())
}

/// How many drawings were fine, or what is wrong with them.
fn verdict(answer: &Value) -> Result<u64, String> {
    let mut wrong: Vec<String> = Vec::new();
    let mut late: Vec<String> = Vec::new();
    for file in answer["testResults"].as_array().into_iter().flatten() {
        let tests = file["assertionResults"].as_array().cloned().unwrap_or_default();
        if tests.is_empty() {
            wrong.push(plain(file["message"].as_str().unwrap_or("The theme does not load.").lines().next().unwrap_or("")));
        }
        for test in tests.iter().filter(|t| t["status"] == "failed") {
            // All that vitest's JSON says about a test that ran out of time.
            if test["failureMessages"][0].as_str().is_some_and(|m| m.starts_with("Error: STACK_TRACE_ERROR")) {
                late.push(plain(test["fullName"].as_str().unwrap_or("a part").trim()));
                continue;
            }
            for line in test["failureMessages"][0].as_str().unwrap_or("").lines().take_while(|l| !l.trim_start().starts_with("at ")) {
                let part = test["ancestorTitles"][0].as_str().filter(|part| !line.contains(part)).map_or(String::new(), |part| format!("{part}: "));
                let line = part + &plain(line.trim_start_matches("ViewLayerError: ").trim_start_matches("Error: "));
                if !line.trim().is_empty() && !wrong.contains(&line) {
                    wrong.push(line);
                }
            }
        }
    }
    if wrong.is_empty() && !late.is_empty() {
        return Err(format!("The check took too long, so nothing is known about: {}. This computer may be busy. Try again.", late.iter().take(5).cloned().collect::<Vec<_>>().join(", ")));
    }
    if wrong.is_empty() && answer["success"] == true {
        return Ok(answer["numPassedTests"].as_u64().unwrap_or(1).saturating_sub(1));
    }
    Err(format!("Some parts would break in the panel.\n{}", wrong.iter().take(12).cloned().collect::<Vec<_>>().join("\n")))
}

pub fn validate(ui: &mut Ui, folder: &str) -> Result<Value, String> {
    let place = Path::new(folder);
    build(ui, place)?;
    check(ui, place)?;
    ops::validate(ui, folder)
}

#[derive(Deserialize)]
struct Catalogue {
    parts: Vec<Part>,
    places: Vec<String>,
}

#[derive(Deserialize)]
struct Part {
    name: String,
    kind: String,
    about: String,
    file: String,
    places: Vec<String>,
}

pub fn places() -> Vec<String> {
    catalogue().places
}

fn catalogue() -> Catalogue {
    serde_json::from_str(include_str!("../kit/parts.json")).expect("the list of parts is made with the tool")
}

const LIST: &str = "src/parts.ts";
const MARK: &str = "    // byp take adds lines above this one.";

/// What can be rebuilt by a theme, and where an extension can add something.
pub fn parts(ui: &Ui, word: Option<&str>) -> Result<Value, String> {
    let all = catalogue();
    let word = word.unwrap_or("").to_lowercase();
    let mine = std::fs::read_to_string(LIST).unwrap_or_default();
    let fits = |p: &&Part| p.name.to_lowercase().contains(&word) || p.about.to_lowercase().contains(&word);
    let found: Vec<&Part> = all.parts.iter().filter(fits).collect();
    let places: Vec<&String> = all.places.iter().filter(|p| !word.is_empty() && (word == "places" || p.to_lowercase().contains(&word))).collect();
    if found.is_empty() && places.is_empty() {
        return Err(format!("No part has {} in its name. See them all: byp parts", plain(&word)));
    }
    for (kind, title) in [("layout", "Frames, around the pages"), ("page", "Whole pages"), ("block", "Pieces of a page")] {
        let rows: Vec<_> = found.iter().filter(|p| p.kind == kind).collect();
        if rows.is_empty() {
            continue;
        }
        ui.line(&ui.bold(title));
        for p in rows {
            let dot = if mine.contains(&format!("'{}'", p.name)) { ui.dot(&Dot::Good) } else { " ".into() };
            ui.line(&format!("{dot} {} {}", ui.cmd(&format!("{:<30}", p.name)), ui.soft(&p.about)));
        }
        ui.line("");
    }
    if places.is_empty() {
        ui.line(&format!("Extensions can add to {} places in these pages: {}", all.places.len(), ui.cmd("byp parts places")));
    } else {
        ui.line(&ui.bold("Places an extension can add to"));
        places.iter().for_each(|p| ui.line(&format!("  {}", ui.cmd(p))));
        ui.line("");
    }
    ui.line(&format!("Change one in your theme: {}", ui.cmd("byp take <part>")));
    let list: Vec<Value> = found.iter().map(|p| json!({"name": p.name, "kind": p.kind, "about": p.about, "places": p.places})).collect();
    Ok(json!({"parts": list, "places": places}))
}

/// Copies the panel's own source of a part into the project and puts it to use.
pub fn take(ui: &mut Ui, name: &str) -> Result<Value, String> {
    let folder = PathBuf::from(".");
    let list = std::fs::read_to_string(LIST).map_err(|_| "Run this inside a theme that byp create --template layout made.".to_string())?.replace("\r\n", "\n");
    let all = catalogue();
    let Some(part) = all.parts.iter().find(|p| p.name == name) else {
        let near: Vec<&str> = all.parts.iter().map(|p| p.name.as_str()).filter(|n| n.contains(name) || name.contains(n)).take(4).collect();
        let hint = if near.is_empty() { "See them all: byp parts".to_string() } else { format!("Did you mean {}?", near.join(", ")) };
        return Err(format!("The panel has no part called {}. {hint}", plain(name)));
    };
    if list.contains(&format!("'{name}':")) {
        return Err(format!("{name} is already yours. Look for it in {LIST}."));
    }
    if !list.contains(MARK) {
        return Err(format!("{LIST} has lost the line byp adds to. Put this back before the last bracket:\n{MARK}"));
    }
    let runner = ready(ui, &folder)?;
    let (fine, said) = runner.run(&folder, &["node", TOOL, "eject", name])?;
    if !fine {
        return Err(last(&said, 3));
    }
    let from = format!("./{}", part.file.trim_end_matches(".tsx"));
    // The frame of the sign-in pages is shown before anything else is loaded.
    let new = if name == "layout.auth" {
        format!("import PanelSignIn from '{from}';\n{}", list.replace(MARK, &format!("    '{name}': PanelSignIn,\n{MARK}")))
    } else {
        list.replace(MARK, &format!("    '{name}': lazyView(() => import('{from}')),\n{MARK}"))
    };
    write(Path::new(LIST), new.as_bytes())?;
    ui.step(Dot::Good, "Copied", &format!("src/{}", part.file));
    ui.step(Dot::Good, "In use", &format!("{LIST} names it now"));
    ui.line("");
    ui.line(&format!("{} {}", ui.bold(&format!("{} is yours to change.", part.about)), ui.soft("It looks like the panel's own until you do.")));
    if !part.places.is_empty() {
        ui.line(&ui.soft(&format!("Keep these places, extensions add to them: {}", part.places.join(", "))));
    }
    Ok(json!({"part": name, "file": format!("src/{}", part.file)}))
}

/// Used by the tests: every part of the list can be taken from the kit.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::Package;

    /// Every colour and size the panel's kit declares, except the ones only made from others.
    #[test]
    fn a_slow_computer_is_no_broken_part() {
        let answer = |messages: &[&str]| {
            let tests: Vec<Value> = messages.iter().map(|m| json!({"status": "failed", "ancestorTitles": ["page.home"], "fullName": "page.home with test data", "failureMessages": [m]})).collect();
            json!({"success": messages.is_empty(), "numPassedTests": 4, "testResults": [{"assertionResults": if tests.is_empty() { vec![json!({"status": "passed"})] } else { tests }}]})
        };
        let (late, broken) = ("Error: STACK_TRACE_ERROR\n    at task", "ViewLayerError: it has no title\n    at draw");
        assert_eq!(verdict(&answer(&[])), Ok(3));
        assert!(verdict(&answer(&[late])).unwrap_err().contains("took too long"));
        let both = verdict(&answer(&[late, broken])).unwrap_err();
        assert!(both.contains("would break") && both.contains("page.home: it has no title") && !both.contains("STACK"));
    }

    #[test]
    fn every_colour_is_in_the_guide() {
        let guide = include_str!("../docs/themes.md");
        let (mut all, mut sheets) = (String::new(), String::new());
        for entry in tar::Archive::new(flate2::read::GzDecoder::new(SDK)).entries().unwrap() {
            let mut entry = entry.unwrap();
            let name = entry.path().unwrap().to_string_lossy().to_string();
            if ["package/panel.css", "package/theme-tokens.css", "package/THEMES.md"].contains(&name.as_str()) {
                let mut text = String::new();
                std::io::Read::read_to_string(&mut entry, &mut text).unwrap();
                if name.ends_with(".css") {
                    sheets.push_str(&text);
                }
                all.push_str(&text);
            }
        }
        let declared = regex_lite::Regex::new(r"(?m)^\s*(--[a-z][a-z0-9-]*):").unwrap();
        let missing: Vec<&str> = declared.captures_iter(&sheets).map(|c| c.get(1).unwrap().as_str())
            .filter(|name| *name == "--color-scheme" || !["--color-", "--container-", "--radius-", "--terminal-ansi-bright-"].iter().any(|made| name.starts_with(made)))
            .filter(|name| !guide.contains(&format!("`{name}`")) && !name.rsplit_once('-').is_some_and(|(_, last)| (name.starts_with("--terminal-ansi-") || name.starts_with("--editor-syntax-")) && guide.contains(&format!("`-{last}`"))))
            .collect();
        assert!(missing.is_empty(), "not in docs/themes.md: {missing:?}");
        let named = regex_lite::Regex::new(r"`(--[a-z][a-z0-9-]*)`").unwrap();
        let part = guide.split("## All colours and sizes").nth(1).unwrap().split("\n## ").next().unwrap();
        let invented: Vec<&str> = named.captures_iter(part).map(|c| c.get(1).unwrap().as_str()).filter(|name| !all.contains(name)).filter(|name| !name.starts_with("--chart-")).collect();
        assert!(invented.is_empty(), "the panel does not have: {invented:?}");
    }

    #[test]
    fn the_list_is_whole() {
        let all = catalogue();
        assert_eq!(all.parts.len(), 78);
        assert!(all.parts.iter().all(|p| p.file.starts_with("views/") && !p.about.is_empty() && matches!(p.kind.as_str(), "layout" | "page" | "block")));
        assert!(include_str!("../templates/layout/src/parts.ts").replace("\r\n", "\n").contains(MARK));
        assert!(all.places.contains(&"dashboard.before".to_string()));
    }

    #[test]
    fn a_project_is_packed_without_its_sources() {
        let folder = std::env::temp_dir().join(format!("byp-project-{}", std::process::id()));
        for (path, text) in [("extension.json", r#"{"id":"a","name":"A","version":"1.0.0","type":"theme","theme":{"stylesheet":"dist/theme.css","schemes":["dark"]}}"#), ("dist/theme.css", ""), ("src/theme.tsx", ""), ("src/A.php", ""), (".kit/x", ""), ("package.json", "{}")] {
            write(&folder.join(path), text.as_bytes()).unwrap();
        }
        let package = Package::open(&folder).unwrap();
        assert_eq!(package.files.keys().collect::<Vec<_>>(), ["dist/theme.css", "extension.json", "src/A.php"]);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
