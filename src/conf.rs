//! Extensions written as conf.yml, Components.yml and Console.yml, turned into what the v2 panel loads.
//! The finished extension is made in .byteprint, next to the sources, and is never edited by hand.

use crate::bare;
use crate::directory::link;
use crate::package::{self, Files};
use crate::project;
use regex_lite::Regex;
use serde_json::{Value as Json, json};
use serde_yaml_ng::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MADE: &str = ".byteprint";

macro_rules! runtime {
    ($($to:literal => $from:literal),* $(,)?) => { &[$(($to, include_str!(concat!("../runtime/", $from)))),*] };
}

const PHP: &[(&str, &str)] = runtime! {
    "byteprint/Provider.php" => "php/Provider.php",
    "byteprint/Library.php" => "php/Library.php",
    "byteprint/PageController.php" => "php/PageController.php",
    "byteprint/AdminFormRequest.php" => "php/AdminFormRequest.php",
    "byteprint/Settings.php" => "php/Settings.php",
    "byteprint/ScriptCommand.php" => "php/ScriptCommand.php",
    "byteprint/routes/admin.php" => "php/routes/admin.php",
    "byteprint/routes/server.php" => "php/routes/server.php",
    "byteprint/routes/web.php" => "php/routes/web.php",
};
const COMPAT: &str = include_str!("../runtime/compat/all.tsx");

/// Where v1 called a place, and the places of v2 that are the same or the closest.
const AREAS: &[(&str, &[&str])] = &[
    ("Navigation.NavigationBar.BeforeNavigation", &["nav.items.before"]),
    ("Navigation.NavigationBar.AdditionalItems", &["nav.items.after"]),
    ("Navigation.NavigationBar.AfterNavigation", &["nav.items.after"]),
    ("Navigation.SubNavigation.BeforeSubNavigation", &["server.navigation.before", "account.navigation.before"]),
    ("Navigation.SubNavigation.AdditionalServerItems", &["server.navigation.after"]),
    ("Navigation.SubNavigation.AdditionalAccountItems", &["account.navigation.after"]),
    ("Navigation.SubNavigation.AfterSubNavigation", &["server.navigation.after", "account.navigation.after"]),
    ("Dashboard.BeforeSection", &["dashboard.before"]),
    ("Dashboard.AfterSection", &["dashboard.after"]),
    ("Dashboard.BeforeContent", &["dashboard.before"]),
    ("Dashboard.AfterContent", &["dashboard.after"]),
    ("Dashboard.ServerRow.BeforeEntryName", &["dashboard.serverRow.before"]),
    ("Dashboard.ServerRow.AfterEntryName", &["dashboard.serverRow.name.after"]),
    ("Dashboard.ServerRow.BeforeEntryDescription", &["dashboard.serverRow.name.after"]),
    ("Dashboard.ServerRow.AfterEntryDescription", &["dashboard.serverRow.after"]),
    ("Dashboard.ServerRow.ResourceLimits", &["dashboard.serverRow.metrics.after"]),
    ("Authentication.Container.BeforeContent", &["auth.login.before", "auth.checkpoint.before", "auth.password.before", "auth.passwordReset.before"]),
    ("Authentication.Container.AfterContent", &["auth.login.after", "auth.checkpoint.after", "auth.password.after", "auth.passwordReset.after"]),
    ("Account.Overview.BeforeContent", &["account.overview.before"]),
    ("Account.Overview.AfterContent", &["account.overview.after"]),
    ("Account.API.BeforeContent", &["account.api.before"]),
    ("Account.API.AfterContent", &["account.api.after"]),
    ("Account.SSH.BeforeContent", &["account.ssh.before"]),
    ("Account.SSH.AfterContent", &["account.ssh.after"]),
    ("Server.Terminal.BeforeContent", &["server.console.before"]),
    ("Server.Terminal.AdditionalPowerButtons", &["server.console.power.after"]),
    ("Server.Terminal.BeforeInformation", &["server.console.before"]),
    ("Server.Terminal.AfterInformation", &["server.console.after"]),
    ("Server.Terminal.CommandRow", &["server.console.after"]),
    ("Server.Terminal.AfterContent", &["server.console.after"]),
    ("Server.Files.Browse.BeforeContent", &["server.files.before"]),
    ("Server.Files.Browse.FileButtons", &["server.files.toolbar"]),
    ("Server.Files.Browse.DropdownItems", &["server.files.rowActions"]),
    ("Server.Files.Browse.AfterContent", &["server.files.after"]),
    ("Server.Files.Edit.BeforeEdit", &["server.files.editor.before"]),
    ("Server.Files.Edit.AfterEdit", &["server.files.editor.after"]),
    ("Server.Databases.BeforeContent", &["server.databases.before"]),
    ("Server.Databases.AfterContent", &["server.databases.after"]),
    ("Server.Schedules.List.BeforeContent", &["server.schedules.before"]),
    ("Server.Schedules.List.AfterContent", &["server.schedules.after"]),
    ("Server.Schedules.Edit.BeforeEdit", &["server.schedules.detail.before"]),
    ("Server.Schedules.Edit.AfterEdit", &["server.schedules.detail.after"]),
    ("Server.Users.BeforeContent", &["server.users.before"]),
    ("Server.Users.AfterContent", &["server.users.after"]),
    ("Server.Backups.BeforeContent", &["server.backups.before"]),
    ("Server.Backups.DropdownItems", &["server.backups.after"]),
    ("Server.Backups.AfterContent", &["server.backups.after"]),
    ("Server.Network.BeforeContent", &["server.network.before"]),
    ("Server.Network.AfterContent", &["server.network.after"]),
    ("Server.Startup.BeforeContent", &["server.startup.before"]),
    ("Server.Startup.AfterContent", &["server.startup.after"]),
    ("Server.Settings.BeforeContent", &["server.settings.before"]),
    ("Server.Settings.AfterContent", &["server.settings.after"]),
];

/// Modules of the v1 panel, and what stands in for them.
pub const MODULES: &[(&str, &str)] = &[
    ("@/api/http", "export { http as default, httpErrorToHuman } from '@pterodactyl/sdk';"),
    ("@/state/server", "export { ServerContext } from '#all';"),
    ("@/state", "export type ApplicationStore = any;"),
    ("@/helpers", "export { bytesToString, encodePathSegments, hashToPath, randomInt } from '#all';"),
    ("@/lib/formatters", "export { bytesToString, ip, mbToBytes } from '@pterodactyl/sdk';"),
    ("@/plugins/useFlash", "export { useFlash as default, useFlash, useFlashKey } from '#all';"),
    ("@/plugins/usePermissions", "export { usePermissions as default, usePermissions } from '@pterodactyl/sdk';"),
    ("@/components/FlashMessageRender", "export { FlashMessageRender as default } from '#all';"),
    ("@/components/elements/Button", "export { Button as default, Button } from '#all';"),
    ("@/components/elements/button", "export { Button, Button as default, Options } from '#all';"),
    ("@/components/elements/button/index", "export { Button, Button as default, Options } from '#all';"),
    ("@/components/elements/Can", "export { Can as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/Code", "export { Code as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/ContentBox", "export { ContentBox as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/CopyOnClick", "export { CopyOnClick as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/GreyRowBox", "export { GreyRowBox as default } from '#all';"),
    ("@/components/elements/Input", "export { Input as default, Input, Textarea } from '#all';"),
    ("@/components/elements/inputs", "export { Input } from '#all';\nexport { Checkbox } from '@pterodactyl/sdk';"),
    ("@/components/elements/Label", "export { Label as default } from '#all';"),
    ("@/components/elements/PageContentBlock", "export { PageContentBlock as default } from '#all';"),
    ("@/components/elements/ServerContentBlock", "export { ServerContentBlock as default } from '#all';"),
    ("@/components/elements/Select", "export { Select as default } from '#all';"),
    ("@/components/elements/Spinner", "export { Spinner as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/SpinnerOverlay", "export { SpinnerOverlay as default } from '#all';"),
    ("@/components/elements/TitledGreyBox", "export { TitledGreyBox as default } from '@pterodactyl/sdk';"),
    ("@/components/elements/alert", "export { Alert } from '@pterodactyl/sdk';"),
    ("@/components/elements/dialog", "export { Dialog } from '@pterodactyl/sdk';"),
    ("@/api/server/files/getFileContents", "export { getFileContents as default } from '#all';"),
    ("@/api/server/files/saveFileContents", "export { saveFileContents as default } from '#all';"),
    ("@/components/server/files/FileNameModal", "export { FileNameModal as default } from '#all';"),
    ("@/modes", "export { modes as default } from '#all';"),
    ("@blueprint/ui", "export { UiAlert, UiBadge, UiDivider } from '#all';"),
    ("@blueprint/ui/alert", "export { UiAlert } from '#all';"),
    ("@blueprint/ui/alert/UiAlert", "export { UiAlert as default } from '#all';"),
    ("@blueprint/ui/badge", "export { UiBadge } from '#all';"),
    ("@blueprint/ui/badge/UiBadge", "export { UiBadge as default } from '#all';"),
    ("@blueprint/ui/divider", "export { UiDivider } from '#all';"),
    ("@blueprint/ui/divider/UiDivider", "export { UiDivider as default } from '#all';"),
    ("path", "export { basename, dirname, extname, join } from '#all';"),
    ("easy-peasy", "export { useStoreState, useStoreActions } from '#all';\nexport type Actions<T = any> = any;\nexport type State<T = any> = any;"),
    ("react-router-dom", "export { Link, NavLink, useHistory, useLocation, useNavigate, useParams, useRouteMatch } from '#all';"),
    ("react-router", "export { Link, NavLink, useHistory, useLocation, useNavigate, useParams, useRouteMatch } from '#all';"),
    ("twin.macro", "export { tw as default, tw, theme } from '#all';"),
];

const WORDS: &[(&str, &str)] = &[
    ("everyMinute", "* * * * *"), ("everyTwoMinutes", "*/2 * * * *"), ("everyThreeMinutes", "*/3 * * * *"), ("everyFourMinutes", "*/4 * * * *"),
    ("everyFiveMinutes", "*/5 * * * *"), ("everyTenMinutes", "*/10 * * * *"), ("everyFifteenMinutes", "*/15 * * * *"), ("everyThirtyMinutes", "*/30 * * * *"),
    ("hourly", "0 * * * *"), ("daily", "0 0 * * *"), ("weekdays", "0 0 * * 1-5"), ("weekends", "0 0 * * 6,0"), ("sundays", "0 0 * * 0"), ("mondays", "0 0 * * 1"),
    ("tuesdays", "0 0 * * 2"), ("wednesdays", "0 0 * * 3"), ("thursdays", "0 0 * * 4"), ("fridays", "0 0 * * 5"), ("saturdays", "0 0 * * 6"),
    ("weekly", "0 0 * * 0"), ("monthly", "0 0 1 * *"), ("quarterly", "0 0 1 1-12/3 *"), ("yearly", "0 0 1 1 *"),
];

/// Flags of v1 that mean nothing here, and what does their job.
const FLAGS: &[(&str, &str)] = &[
    ("forceLegacyPlaceholders", "byp convert has already written ^#name#^ and __name__ as {name}. Take the flag out"),
    ("developerIgnoreInstallScript", "install.sh never runs here. Take the flag out"),
    ("developerEscalateInstallScript", "install.sh never runs here, and nothing runs as root. What to do instead is in docs/recipes.md"),
    ("developerEscalateExportScript", "export.sh does not run. Do what it did before you run byp package"),
    ("developerIgnoreRebuild", "the panel is never rebuilt, only your own components. Take the flag out"),
    ("developerKeepApplicationCache", "the panel looks after its own caches. Take the flag out"),
    ("developerForceMigrate", "byp dev runs new migrations by itself. Take the flag out"),
    ("hasInstallScript", "install.sh does not run. What to do instead is in docs/recipes.md"),
    ("hasRemovalScript", "remove.sh does not run. A command with When: \"remove\" does its job, see docs/recipes.md"),
    ("hasExportScript", "export.sh does not run. Do what it did before you run byp package"),
];

/// Every setting conf.yml knows. Anything else is a typing mistake.
const KNOWN: &[(&str, &[&str])] = &[
    ("info", &["name", "identifier", "description", "flags", "version", "target", "author", "icon", "website", "source", "license", "keywords"]),
    ("admin", &["view", "controller", "css", "wrapper"]),
    ("dashboard", &["css", "wrapper", "components"]),
    ("data", &["directory", "public", "console"]),
    ("requests", &["views", "app", "routers"]),
    ("database", &["migrations"]),
    ("requires", &["extensions"]),
];

pub fn is(folder: &Path) -> bool {
    folder.join("conf.yml").is_file() && !folder.join("extension.json").is_file()
}

pub struct Conf {
    all: Value,
    raw: String,
}

fn text(value: &Value) -> Option<String> {
    let text = match value {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

fn yaml(file: &Path) -> Result<(Value, String), String> {
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_string();
    no_link(file)?;
    let bytes = std::fs::read(file).map_err(|e| format!("{name} cannot be read: {e}."))?;
    let raw = String::from_utf8(bytes).map_err(|_| format!("{name} is not saved as UTF-8."))?.trim_start_matches('\u{feff}').to_string();
    let all = serde_yaml_ng::from_str(&raw).map_err(|e| format!("{name} has a mistake: {}.", package::plain(&e.to_string())))?;
    Ok((all, raw))
}

impl Conf {
    pub fn read(folder: &Path) -> Result<Self, String> {
        let (all, raw) = yaml(&folder.join("conf.yml"))?;
        Ok(Self { all, raw })
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim_start_matches('\u{feff}').to_string();
        let all = serde_yaml_ng::from_str(&raw).map_err(|e| format!("conf.yml has a mistake: {}.", package::plain(&e.to_string())))?;
        Ok(Self { all, raw })
    }

    pub fn get(&self, path: &str) -> Option<String> {
        let mut at = &self.all;
        for part in path.split('.') {
            at = at.get(part)?;
        }
        // 1.10 is a number to YAML and would become 1.1.
        if let Value::Number(_) = at {
            let key = path.rsplit('.').next().unwrap_or_default();
            if let Some(found) = Regex::new(&format!(r"(?m)^\s*{key}:\s*([0-9.]+)")).ok().and_then(|r| r.captures(&self.raw).map(|c| c[1].to_string())) {
                return Some(found);
            }
        }
        text(at)
    }

    /// The first path in it that does not stay in the folder of the extension.
    pub fn leaves(&self) -> Option<String> {
        let icon = self.get("info.icon").filter(|i| i.contains('.')).map(|i| ("info.icon", i));
        let all = PATHS.iter().filter_map(|key| Some((*key, self.get(key)?)));
        all.chain(icon).find(|(_, path)| !matches!(path.trim_start_matches("./").trim_start_matches('/'), rest if rest.is_empty() || package::stays(rest))).map(|(key, path)| format!("{key} in conf.yml leaves the folder of the extension: {}", package::plain(&path)))
    }

    /// info.target names a panel of version 2, or nothing at all.
    fn for_v2(&self) -> bool {
        self.get("info.target").is_none_or(|target| target.trim_start_matches(['v', '^', '~']).split('.').next() == Some("2"))
    }

    fn unknown(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        for (section, inside) in self.all.as_mapping().into_iter().flatten() {
            let section = text(section).unwrap_or_default();
            if matches!(section.as_str(), "settings" | "permissions") {
                continue;
            }
            let Some((_, known)) = KNOWN.iter().find(|(name, _)| *name == section) else {
                wrong.push(section);
                continue;
            };
            wrong.extend(inside.as_mapping().into_iter().flatten().filter_map(|(key, _)| text(key)).filter(|key| !known.contains(&key.as_str())).map(|key| format!("{section}.{key}")));
        }
        wrong
    }
}

/// A link would put a file from somewhere else on this machine into the package.
fn no_link(file: &Path) -> Result<(), String> {
    if file.is_symlink() { Err(format!("{} is a link, which an extension cannot carry.", file.display())) } else { Ok(()) }
}

/// Everything in conf.yml that names a file or folder.
const PATHS: &[&str] = &[
    "admin.view", "admin.controller", "admin.css", "admin.wrapper", "dashboard.css", "dashboard.wrapper", "dashboard.components", "data.directory", "data.public", "data.console",
    "requests.views", "requests.app", "requests.routers", "requests.routers.client", "requests.routers.application", "requests.routers.web", "requests.routers.server", "requests.routers.admin",
    "database.migrations",
];

/// `../x` or `/etc` in conf.yml would pack files that are not part of the extension.
fn inside(folder: &Path, key: &str, path: &str) -> Result<PathBuf, String> {
    let path = path.trim_start_matches("./").trim_end_matches('/');
    if !path.is_empty() && !package::stays(path) {
        return Err(format!("{key} in conf.yml leaves the folder of the extension: {}.", package::plain(path)));
    }
    // A link would pack files from somewhere else on this machine.
    let mut full = folder.to_path_buf();
    for step in Path::new(path).components() {
        full.push(step);
        if full.is_symlink() {
            return Err(format!("{key} in conf.yml goes through a link, which an extension cannot carry: {}.", package::plain(path)));
        }
    }
    if full.exists() { Ok(full) } else { Err(format!("{key} in conf.yml names {}, which is not there.", package::plain(path))) }
}

/// Short words in scripts that v1 filled in and that stay as they are here.
fn bare_words(folder: &Path, conf: &Conf) -> Vec<String> {
    let mut told = Vec::new();
    for key in ["dashboard.components", "data.public", "data.directory"] {
        let Some(path) = conf.get(key) else { continue };
        let mut files = Files::new();
        let path = path.trim_start_matches("./").trim_end_matches('/');
        if inside(folder, key, path).and_then(|full| collect(&full, path, &mut files)).is_err() {
            continue; // Said where the files are read.
        }
        for (file, bytes) in files.iter().filter(|(file, _)| bare::script(file)) {
            let mut lines: BTreeMap<&str, Vec<String>> = BTreeMap::new();
            for (line, word) in std::str::from_utf8(bytes).map(bare::find).unwrap_or_default() {
                lines.entry(word).or_default().push(line.to_string());
            }
            for (word, lines) in lines {
                let place = format!("{}, line{} {}", package::plain(file), if lines.len() > 1 { "s" } else { "" }, lines.join(", "));
                told.push(format!("{place}: {{{word}}} is not filled in, in a script that could be a variable. Write '{{{word}}}' in quotes, in HTML {{'{{{word}}}'}}"));
            }
        }
    }
    told.sort();
    told.dedup();
    told
}

fn collect(from: &Path, to: &str, into: &mut Files) -> Result<(), String> {
    if from.is_file() {
        into.insert(to.into(), std::fs::read(from).map_err(|e| format!("{} cannot be read: {e}.", from.display()))?);
        return Ok(());
    }
    for entry in std::fs::read_dir(from).map_err(|e| format!("{} cannot be read: {e}.", from.display()))?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_symlink() {
            return Err(format!("{} is a link, which an extension cannot carry.", entry.path().display()));
        }
        // Hidden files such as .env are the developer's own.
        if name.starts_with('.') || name == "node_modules" {
            continue;
        }
        collect(&entry.path(), format!("{to}/{name}").trim_start_matches('/'), into)?;
    }
    Ok(())
}

struct Words {
    id: String,
    space: String,
    pairs: Vec<(String, String)>,
}

/// What the classes and ids of an extension start with.
pub fn prefix(id: &str) -> String {
    id.chars().filter(char::is_ascii_lowercase).take(8).collect::<String>() + "x"
}

pub fn space(id: &str) -> String {
    id.replace('-', "")
}

fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or(String::new(), |c| c.to_uppercase().collect::<String>() + chars.as_str())
}

impl Words {
    fn new(conf: &Conf, id: &str, name: &str, version: &str, develop: bool) -> Self {
        let author = conf.get("info.author").unwrap_or_else(|| "undefined".into());
        let space = space(id);
        let pairs = [
            ("identifier", id.to_string()), ("identifier^", upper_first(id)), ("identifier!", id.to_uppercase()),
            ("name", name.into()), ("name!", name.to_uppercase()), ("author", author), ("version", version.into()),
            ("engine", "byteprint".into()), ("target", env!("CARGO_PKG_VERSION").into()), ("is_target", conf.for_v2().to_string()), ("mode", if develop { "develop" } else { "local" }.into()),
            ("timestamp", crate::store::now().to_string()),
            ("webroot", "/".into()), ("webroot/public", format!("/extensions/{id}/public")), ("webroot/fs", format!("/extensions/{id}/fs")),
            ("fs", format!("byteprint:{id}")), ("fs/private", format!("byteprint_private:{id}")),
            ("appcontext", format!("Byteprint\\Extensions\\{space}")), ("viewcontext", format!("ext-{id}::x")),
            ("runtime", format!("Byteprint\\Runtime\\{space}")),
        ];
        Self { id: id.into(), space, pairs: pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect() }
    }

    /// Components.yml and Console.yml may use {identifier} and the others too.
    fn yaml(&self, file: &Path) -> Result<Value, String> {
        let (_, raw) = yaml(file)?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        serde_yaml_ng::from_slice(&self.fill(&name, raw.as_bytes())?).map_err(|e| format!("{name} has a mistake: {}.", package::plain(&e.to_string())))
    }

    fn own(&self, text: &str) -> String {
        text.replace("\r\n", "\n").replace("__ID__", &self.id).replace("__NS__", &self.space)
    }

    /// Fills {identifier} and the others. In scripts a short word such as {name} is usually code, so there it needs quotes.
    fn fill(&self, path: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
        let ending = path.rsplit('.').next().unwrap_or_default().to_lowercase();
        let Ok(text) = std::str::from_utf8(bytes) else { return Ok(bytes.to_vec()) };
        if !matches!(ending.as_str(), "php" | "js" | "jsx" | "ts" | "tsx" | "css" | "html" | "json" | "yml" | "yaml" | "txt" | "sh" | "xml" | "svg") {
            return Ok(bytes.to_vec());
        }
        let text = if ending == "sh" { shell_places(path, text) } else if ending == "php" && !path.ends_with(".blade.php") { places(path, text)? } else { text.to_string() };
        if path.ends_with(".blade.php") && ["{root}", "{root/public}", "{root/data}", "{root/fs}"].iter().any(|w| text.contains(w)) {
            return Err(format!("{path} uses {{root}}. A view has no folder of its own: use base_path() there, or do it in a PHP file."));
        }
        let script = matches!(ending.as_str(), "js" | "jsx" | "ts" | "tsx");
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        let random = u32::from_be_bytes({ let mut b = [0; 4]; getrandom::fill(&mut b).map_err(|e| e.to_string())?; b }).to_string();
        while let Some(at) = rest.find('{') {
            let (before, from) = rest.split_at(at);
            let word = from[1..].find('}').map(|end| &from[1..=end]).filter(|w| w.len() < 20);
            let value = word.and_then(|w| if w == "random" { Some(&random) } else { self.pairs.iter().find(|(k, _)| k == w).map(|(_, v)| v) });
            let (Some(word), Some(value)) = (word, value) else {
                out.push_str(before);
                out.push('{');
                rest = &from[1..];
                continue;
            };
            let before_one = before.chars().last().or_else(|| out.chars().last());
            let code = script && !word.contains('/') && !word.starts_with("identifier") && !matches!(word, "appcontext" | "is_target") && !matches!(before_one, Some('\'' | '"'));
            if before_one == Some('!') {
                out.push_str(&before[..before.len() - usize::from(before.ends_with('!'))]);
                out.push_str(&from[..word.len() + 2]);
            } else if code || before_one == Some('$') {
                out.push_str(before);
                out.push_str(&from[..word.len() + 2]);
            } else {
                out.push_str(before);
                out.push_str(value);
            }
            rest = &from[word.len() + 2..];
        }
        out.push_str(rest);
        Ok(out.into_bytes())
    }
}

/// {root} and the others in a shell script that PHP starts.
fn shell_places(path: &str, text: &str) -> String {
    let here = format!("$(dirname \"$0\"){}", "/..".repeat(path.matches('/').count()));
    let targets = [("{root/public}", "/public"), ("{root/data}", "/private"), ("{root/fs}", "/../../storage/app/byteprint/__OWN__/public"), ("{root}", "/../..")];
    targets.iter().fold(text.replace("\r\n", "\n"), |text, (word, to)| text.replace(word, &format!("{here}{to}")))
}

/// {root} and the others in PHP. A package does not know where its panel lies, but every file knows where it lies itself.
fn places(path: &str, text: &str) -> Result<String, String> {
    if !text.contains("{root") {
        return Ok(text.into());
    }
    let up = "/..".repeat(path.matches('/').count());
    let targets = [("{root/public}", format!("{up}/public")), ("{root/data}", format!("{up}/private")), ("{root/fs}", format!("{up}/../../storage/app/byteprint/__OWN__/public")), ("{root}", format!("{up}/../.."))];
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut comment: Option<&str> = None;
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(end) = comment {
            if rest.starts_with(end) {
                comment = None;
            }
        } else if let Some((word, to)) = targets.iter().find(|(word, _)| rest.starts_with(word)) {
            if out.ends_with('!') {
                out.pop();
                out.push_str(word);
            } else {
                out.push_str(&quote.map_or_else(|| format!("(__DIR__.'{to}')"), |q| format!("{q}.__DIR__.{q}{to}")));
            }
            rest = &rest[word.len()..];
            continue;
        } else if let Some(q) = quote {
            if c == '\\' {
                out.push(c);
                rest = &rest[1..];
                let Some(next) = rest.chars().next() else { break };
                out.push(next);
                rest = &rest[next.len_utf8()..];
                continue;
            }
            if c == q {
                quote = None;
            }
        } else if rest.starts_with("<<<") {
            return Err(format!("{path} uses {{root}} and a text that starts with <<<. Put the path into a variable in normal quotes first."));
        } else if rest.starts_with("//") || (c == '#' && !rest.starts_with("#[")) {
            comment = Some("\n");
        } else if rest.starts_with("/*") {
            comment = Some("*/");
        } else if c == '\'' || c == '"' {
            quote = Some(c);
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    Ok(out)
}

/// The panel wants a version it can compare.
fn version(text: &str) -> String {
    let clean = text.trim().trim_start_matches(['v', 'V']);
    let parts: Vec<&str> = clean.splitn(2, ['-', '+']).collect();
    let mut numbers: Vec<&str> = parts[0].split('.').collect();
    if numbers.iter().any(|n| n.is_empty() || !n.chars().all(|c| c.is_ascii_digit())) {
        return text.trim().into();
    }
    while numbers.len() < 3 {
        numbers.push("0");
    }
    numbers.join(".") + &clean[parts[0].len()..]
}

pub struct Made {
    pub files: Files,
    pub warnings: Vec<String>,
}

fn php(value: &Json) -> String {
    match value {
        Json::Null => "null".into(),
        Json::String(s) => format!("'{}'", s.replace('\\', "\\\\").replace('\'', "\\'")),
        Json::Array(all) => format!("[{}]", all.iter().map(php).collect::<Vec<_>>().join(", ")),
        Json::Object(all) => format!("[{}]", all.iter().map(|(k, v)| format!("{} => {}", php(&k.as_str().into()), php(v))).collect::<Vec<_>>().join(", ")),
        other => other.to_string(),
    }
}

fn settings(conf: &Conf) -> Result<Vec<Json>, String> {
    let Some(all) = conf.all.get("settings").filter(|v| !v.is_null()) else { return Ok(Vec::new()) };
    let wrong = || "settings in conf.yml is a list, for example:\nsettings:\n  - { key: title, label: Title, type: text, default: Hello }".to_string();
    let mut made = Vec::new();
    for one in all.as_sequence().ok_or_else(wrong)? {
        let key = one.get("key").and_then(text).ok_or_else(wrong)?;
        if !key.starts_with(|c: char| c.is_ascii_lowercase()) || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("The setting {} needs a key of letters, digits and _ only.", package::plain(&key)));
        }
        let kind = one.get("type").and_then(text).unwrap_or_else(|| "text".into());
        let options: Vec<(String, String)> = match one.get("options") {
            Some(Value::Mapping(all)) => all.iter().filter_map(|(k, v)| Some((text(k)?, text(v)?))).collect(),
            Some(Value::Sequence(all)) => all.iter().filter_map(text).map(|v| (v.clone(), v)).collect(),
            _ => Vec::new(),
        };
        let mut rules: Vec<String> = match kind.as_str() {
            "text" | "color" => vec!["nullable", "string", "max:1000"],
            "textarea" => vec!["nullable", "string", "max:5000"],
            "password" => vec!["nullable", "string", "max:1000"],
            "number" => vec!["nullable", "numeric"],
            "toggle" => vec!["boolean"],
            "select" if options.is_empty() => return Err(format!("The setting {key} is a select and needs options.")),
            "select" => vec!["required", "string"],
            _ => return Err(format!("The setting {key} has an unknown type. Use text, textarea, password, number, toggle, select or color.")),
        }.into_iter().map(String::from).collect();
        if kind == "select" {
            rules.push(format!("in:{}", options.iter().map(|o| o.0.clone()).collect::<Vec<_>>().join(",")));
        }
        if let Some(own) = one.get("rules").and_then(text) {
            rules = own.split('|').map(String::from).collect();
        }
        let default = match (one.get("default"), kind.as_str()) {
            (Some(Value::Bool(b)), _) => json!(b),
            (Some(Value::Number(n)), "number") => n.as_i64().map_or_else(|| json!(n.as_f64()), |n| json!(n)),
            (_, "toggle") => json!(false),
            (Some(value), _) => text(value).map_or(Json::Null, Json::from),
            (None, "select") => json!(options[0].0),
            _ => Json::Null,
        };
        let secret = kind == "password";
        made.push(json!({
            "key": key, "label": one.get("label").and_then(text).unwrap_or_else(|| upper_first(&key)), "type": kind, "default": default,
            "help": one.get("help").and_then(text), "rules": rules, "frontend": !secret && one.get("frontend").and_then(Value::as_bool).unwrap_or(false),
            "options": options.iter().map(|(v, l)| json!({"value": v, "label": l})).collect::<Vec<_>>(),
        }));
    }
    Ok(made)
}

struct Route {
    area: String,
    admins: bool,
    component: String,
}

#[derive(Default)]
struct Components {
    places: Vec<(String, String)>,
    routes: Vec<Route>,
    screens: Vec<Json>,
}

fn component(folder: &Path, name: &str) -> Result<String, String> {
    let bad = |why: &str| Err(format!("Components.yml names {}, {why}.", package::plain(name)));
    if [".tsx", ".ts", ".jsx", ".js"].iter().any(|e| name.ends_with(e)) {
        return bad("write it without its ending");
    }
    if name.starts_with('/') || name.starts_with('@') || name.split('/').any(|p| p == "..") || !name.chars().all(|c| c.is_alphanumeric() || "/_-.".contains(c)) {
        return bad("only files inside the components folder can be used");
    }
    let name = name.trim_start_matches("./").to_string();
    if [".tsx", ".jsx", ".ts", ".js", "/index.tsx", "/index.jsx"].iter().any(|e| folder.join(format!("{name}{e}")).is_file()) { Ok(name) } else { bad("which is not there") }
}

fn components(folder: &Path, words: &Words) -> Result<Components, String> {
    let file = folder.join("Components.yml");
    let mut made = Components::default();
    if !file.is_file() {
        return Err("dashboard.components needs a file Components.yml inside its folder.".into());
    }
    let all = words.yaml(&file)?;
    let id = &words.id;
    let known: Vec<String> = project::places();
    fn walk(value: &Value, path: &str, into: &mut Vec<(String, String)>) {
        match value {
            Value::Mapping(all) => for (key, value) in all {
                let key = text(key).unwrap_or_default();
                walk(value, &if path.is_empty() { key } else { format!("{path}.{key}") }, into);
            },
            Value::Sequence(all) => all.iter().for_each(|one| walk(one, path, into)),
            one => into.extend(text(one).map(|name| (path.to_string(), name))),
        }
    }
    let mut found = Vec::new();
    let mut rest = all.clone();
    let routes = rest.get_mut("Navigation").and_then(Value::as_mapping_mut).and_then(|m| m.remove("Routes"));
    let places = rest.as_mapping_mut().and_then(|m| m.remove("Places"));
    walk(&rest, "", &mut found);
    for (area, name) in found {
        let short = area.replace("Dashboard.Global.", "Dashboard.").replace("Dashboard.Serverlist.", "Dashboard.");
        let Some((_, to)) = AREAS.iter().find(|(a, _)| *a == short) else {
            return Err(format!("Components.yml has an unknown place: {}. For the places of v2 write them under Places, see byp parts places.", package::plain(&area)));
        };
        let name = component(folder, &name)?;
        made.places.extend(to.iter().map(|place| ((*place).to_string(), name.clone())));
    }
    for (place, names) in places.as_ref().and_then(Value::as_mapping).into_iter().flatten() {
        let place = text(place).unwrap_or_default();
        if !known.contains(&place) {
            return Err(format!("There is no place called {}. All of them: byp parts places", package::plain(&place)));
        }
        let mut names_found = Vec::new();
        walk(names, &place, &mut names_found);
        for (_, name) in names_found {
            made.places.push((place.clone(), component(folder, &name)?));
        }
    }
    for (n, route) in routes.as_ref().and_then(Value::as_sequence).into_iter().flatten().enumerate() {
        let get = |key: &str| route.get(key).and_then(text);
        let (Some(path), Some(name)) = (get("Path"), get("Component")) else {
            if route.as_mapping().is_some_and(|m| m.values().all(|v| text(v).is_none())) {
                continue; // The empty line of the template.
            }
            return Err("Every route in Components.yml needs a Path and a Component.".into());
        };
        let area = get("Type").unwrap_or_else(|| "server".into()).to_lowercase();
        if !matches!(area.as_str(), "server" | "account" | "admin") {
            return Err(format!("The route {} has an unknown Type. Use server, account or admin.", package::plain(&path)));
        }
        let path: String = path.trim_matches('/').split('/').map(|p| p.strip_prefix(':').map_or_else(|| p.to_string(), |p| format!("${p}"))).collect::<Vec<_>>().join("/");
        let admins = get("AdminOnly").is_some_and(|v| v.eq_ignore_ascii_case("true")) && area != "admin";
        let mut screen = json!({"id": format!("route-{}", n + 1), "area": area, "path": path});
        if let Some(label) = get("Name") {
            let words: serde_json::Map<String, Json> = path.split('/').filter_map(|p| p.strip_prefix('$')).map(|p| (p.to_string(), json!("-"))).collect();
            screen["nav"] = json!({"label": label, "icon": get("Icon").unwrap_or_else(|| "puzzle".into())});
            if !words.is_empty() {
                screen["nav"]["params"] = words.into();
            }
        }
        if area == "server" || admins {
            screen["when"] = json!({"runtime": true});
        }
        if area == "server" && let Some(permission) = get("Permission") {
            screen["permission"] = json!([if permission.contains('.') { permission } else { format!("ext.{id}.{permission}") }]);
        }
        made.screens.push(screen);
        made.routes.push(Route { area, admins, component: component(folder, &name)? });
    }
    Ok(made)
}

fn commands(folder: &Path, id: &str, words: &Words, files: &mut Files) -> Result<Vec<Json>, String> {
    let file = folder.join("Console.yml");
    if !file.is_file() {
        return Err("data.console needs a file Console.yml inside its folder.".into());
    }
    let all = words.yaml(&file)?;
    let mut made = Vec::new();
    for one in all.as_sequence().into_iter().flatten() {
        let get = |key: &str| one.get(key).and_then(text);
        let (Some(sign), Some(path)) = (get("Signature"), get("Path")) else { return Err("Every command in Console.yml needs a Signature and a Path.".into()) };
        inside(folder, "Console.yml", &path)?;
        let interval = get("Interval");
        let cron = match &interval {
            None => None,
            Some(word) => Some(WORDS.iter().find(|(w, _)| w == word).map(|(_, cron)| (*cron).to_string()).or_else(|| (word.split_whitespace().count() == 5).then(|| word.clone())).ok_or_else(|| {
                format!("Console.yml has an unknown Interval: {}. Use a word such as hourly, or cron such as */5 * * * *", package::plain(word))
            })?),
        };
        let removing = match get("When").as_deref() {
            None => false,
            Some("remove") => true,
            Some(word) => return Err(format!("Console.yml has an unknown When: {}. The only one is remove, for what is run once when the extension is removed.", package::plain(word))),
        };
        let class = format!("Command{}", made.len() + 1);
        let sign = sign.strip_prefix(&format!("{id}:")).unwrap_or(&sign).to_string();
        let (name, about) = (format!("{id}:{sign}"), get("Description").unwrap_or_default());
        files.insert(format!("byteprint/{class}.php"), format!(
            "<?php\n\nnamespace Byteprint\\Runtime\\{};\n\nfinal class {class} extends ScriptCommand\n{{\n    protected const string SCRIPT = {};\n\n    protected $signature = {};\n\n    protected $description = {};\n}}\n",
            words.space, php(&path.trim_start_matches("./").into()), php(&name.clone().into()), php(&about.into())
        ).into_bytes());
        // The first word is the command, the others say what may follow it.
        made.push(json!({"class": format!("Byteprint\\Runtime\\{}\\{class}", words.space), "name": name.split_whitespace().next(), "cron": cron, "removing": removing}));
    }
    Ok(made)
}

impl Made {
    /// `develop` is true while byp dev and byp build put it on a test panel.
    pub fn from(folder: &Path, develop: bool) -> Result<Self, String> {
        let conf = Conf::read(folder)?;
        let need = |key: &str| conf.get(key).ok_or_else(|| format!("conf.yml needs {key}."));
        if let Some(wrong) = conf.unknown().first() {
            return Err(format!("conf.yml has something this byp does not know: {}. Look for a slip in byp help conf. If it was made with a newer byp: byp self-update", package::plain(wrong)));
        }
        let (id, name) = (need("info.identifier")?, need("info.name")?);
        if !package::valid_id(&id) {
            return Err(format!("info.identifier {} is not allowed. Use small letters, digits and hyphens, and start with a letter.", package::plain(&id)));
        }
        if id == crate::admin::ID {
            return Err(format!("The name {id} belongs to Byteprint itself. Choose another info.identifier in conf.yml."));
        }
        let number = version(&need("info.version")?);
        let mut warnings = Vec::new();
        let mut words = Words::new(&conf, &id, &name, &number, develop);
        let flags = conf.get("info.flags").unwrap_or_default();
        for flag in flags.split(',').map(str::trim).filter(|f| !f.is_empty()) {
            if flag == "ignorePlaceholders" {
                words.pairs.clear();
            } else if let Some((_, instead)) = FLAGS.iter().find(|(name, _)| *name == flag) {
                warnings.push(format!("The flag {flag} does nothing here: {instead}."));
            } else {
                warnings.push(format!("There is no flag called {}. The only one is ignorePlaceholders. Take it out of info.flags.", package::plain(flag)));
            }
        }
        if !words.pairs.is_empty() {
            warnings.extend(bare_words(folder, &conf));
        }
        let mut files = Files::new();
        let mut sources = Files::new();
        let mut take = |key: &str, to: &str| -> Result<bool, String> {
            let Some(path) = conf.get(key) else { return Ok(false) };
            collect(&inside(folder, key, &path)?, to, &mut sources)?;
            Ok(true)
        };

        let view = take("admin.view", "resources/views/admin/index.blade.php")?;
        let controller = take("admin.controller", "admin/controller.php")?;
        let admin_wrapper = take("admin.wrapper", "resources/views/byteprint/admin.blade.php")?;
        let wrapper = take("dashboard.wrapper", "resources/views/byteprint/dashboard.blade.php")?;
        take("requests.views", "resources/views/x")?;
        take("requests.app", "app")?;
        take("data.directory", "private")?;
        take("data.public", "public")?;
        let console = take("data.console", "console")?;
        take("database.migrations", "database/migrations")?;
        let mut routers = vec![("requests.routers.client", "client"), ("requests.routers.application", "application"), ("requests.routers.web", "web"), ("requests.routers.server", "server"), ("requests.routers.admin", "admin")];
        if conf.get("requests.routers").is_some() {
            routers = vec![("requests.routers", "web")];
        }
        for (key, to) in routers {
            take(key, &format!("routes/{to}.php"))?;
        }
        let style = take("dashboard.css", "dist/dashboard.css")?;
        let admin_style = take("admin.css", "dist/admin-own.css")?;
        let _ = take;
        for (path, bytes) in sources {
            files.insert(path.clone(), words.fill(&path, &bytes)?);
        }
        for bytes in files.values_mut() {
            if bytes.windows(7).any(|w| w == b"__OWN__") {
                *bytes = String::from_utf8_lossy(bytes).replace("__OWN__", &id).into_bytes();
            }
        }
        let scripts: Vec<&str> = ["install.sh", "update.sh", "remove.sh"].into_iter().filter(|s| files.contains_key(&format!("private/{s}"))).collect();
        if !scripts.is_empty() {
            warnings.push(format!("{} will not run. On v2 nothing may change the panel's files; what to do instead is in docs/recipes.md.", scripts.join(", ")));
        }

        let mut icon = conf.get("info.icon").unwrap_or_else(|| "puzzle".into());
        if icon.contains('.') {
            let from = inside(folder, "info.icon", &icon)?;
            let ending = icon.rsplit('.').next().unwrap_or_default().to_lowercase();
            if matches!(ending.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                icon = format!("icon.{ending}");
                collect(&from, &icon, &mut files)?;
            } else {
                warnings.push(format!("The panel shows PNG, JPEG and WebP icons, not {ending}. A standard icon is used."));
                icon = "puzzle".into();
            }
        }

        let commands = match conf.get("data.console").filter(|_| console) {
            Some(path) => commands(&inside(folder, "data.console", &path)?, &id, &words, &mut files)?,
            None => Vec::new(),
        };
        let class = files.get("admin/controller.php").map(|bytes| {
            let code = String::from_utf8_lossy(bytes).into_owned();
            let find = |rule: &str| Regex::new(rule).ok().and_then(|r| r.captures(&code).map(|c| c[1].to_string()));
            let class = find(r"(?m)^\s*(?:final\s+|readonly\s+)*class\s+(\w*Controller)\b").ok_or("admin.controller has no class whose name ends with Controller.")?;
            Ok::<_, String>(find(r"(?m)^\s*namespace\s+([\w\\]+)\s*;").map_or(class.clone(), |space| format!("{space}\\{class}")))
        }).transpose()?;
        let settings = settings(&conf)?;
        let permissions: serde_json::Map<String, Json> = conf.all.get("permissions").and_then(Value::as_mapping).into_iter().flatten().filter_map(|(k, v)| Some((text(k)?, text(v)?.into()))).collect();
        let facts = json!({"name": name, "controller": class, "settings": settings, "permissions": permissions, "commands": commands});
        files.insert("byteprint/conf.php".into(), format!("<?php\n\n// Made by Byteprint from conf.yml. Change conf.yml, not this file.\nreturn {};\n", php(&facts)).into_bytes());
        for (path, code) in PHP {
            files.insert((*path).into(), words.own(code).into_bytes());
        }

        let parts = match conf.get("dashboard.components") {
            Some(path) => Some((inside(folder, "dashboard.components", &path)?, path)).map(|(f, _)| components(&f, &words).map(|c| (f, c))).transpose()?,
            None => None,
        };
        let mut screens = parts.as_ref().map(|(_, c)| c.screens.clone()).unwrap_or_default();
        let server_pages = screens.iter().any(|s| s["area"] == "server");
        let page = view || controller || server_pages;
        if page {
            screens.insert(0, json!({"id": "byteprint-admin", "area": "admin", "path": id, "nav": {"label": name, "icon": if icon.contains('.') { "puzzle" } else { &icon }}}));
        }
        let website = conf.get("info.website").map(|w| if w.contains("://") { w } else { format!("https://{w}") }).filter(|w| w.starts_with("https://") || w.starts_with("http://"));
        let front = json!({
            "id": id, "name": name, "version": number, "author": conf.get("info.author"), "website": website, "page": page, "serverPages": server_pages,
            "style": style, "adminStyle": page || admin_style || admin_wrapper, "wrapper": wrapper, "adminWrapper": admin_wrapper,
        });
        let front = format!("export default {};\n", serde_json::to_string_pretty(&front).map_err(|e| e.to_string())?);
        let mut admin = words.own(include_str!("../runtime/js/admin.css"));
        if let Some(own) = files.remove("dist/admin-own.css") {
            admin += &String::from_utf8_lossy(&own);
        }
        let mut manifest = json!({
            "id": id, "name": name, "version": number, "description": conf.get("info.description").unwrap_or_default(), "author": conf.get("info.author").unwrap_or_default(),
            "requires": {"panel": "^2.0", "sdk": "^2.0", "php": "^8.3"}, "icon": icon,
            "provider": format!("Byteprint\\Runtime\\{}\\Provider", words.space),
            "autoload": {format!("Byteprint\\Runtime\\{}\\", words.space): "byteprint/"},
        });
        if files.keys().any(|k| k.starts_with("app/")) {
            manifest["autoload"][format!("Byteprint\\Extensions\\{}\\", words.space)] = "app/".into();
        }
        if let Some(wanted) = conf.all.get("requires").and_then(|r| r.get("extensions")).and_then(Value::as_mapping) {
            manifest["requires"]["extensions"] = Json::Object(wanted.iter().filter_map(|(k, v)| Some((text(k)?, text(v)?.into()))).collect());
        }
        let prefix = prefix(&id);
        let own = files.keys().any(|k| k == "dist/dashboard.css");
        if page || own || admin_wrapper || wrapper || admin_style || parts.is_some() {
            manifest["ui"] = json!({"entry": "dist/client.js", "mode": "native", "prefix": prefix, "screens": screens});
            files.insert("dist/admin.css".into(), admin.into_bytes());
            let script = [("runtime.js", include_str!("../runtime/js/runtime.js")), ("page.js", include_str!("../runtime/js/page.js"))];
            if let Some((from, parts)) = &parts {
                build_files(&mut files, &words, &conf, from, parts)?;
                files.insert("src/byteprint/conf.js".into(), front.into_bytes());
                for (name, code) in script {
                    files.insert(format!("src/byteprint/{name}"), words.own(code).into_bytes());
                }
                // The build empties dist first, so finished files wait beside it.
                for name in ["dashboard.css", "admin.css"] {
                    if let Some(bytes) = files.remove(&format!("dist/{name}")) {
                        files.insert(format!("after/{name}"), bytes);
                    }
                }
            } else {
                files.insert("dist/conf.js".into(), front.into_bytes());
                files.insert("dist/client.js".into(), include_bytes!("../runtime/js/client.js").to_vec());
                for (name, code) in script {
                    files.insert(format!("dist/{name}"), words.own(code).into_bytes());
                }
            }
        }
        // For an extension list. The panel does not look at these.
        for key in ["website", "source"] {
            if let Some(address) = conf.get(&format!("info.{key}")).map(|w| if w.contains(':') { w } else { format!("https://{w}") }).and_then(|w| link(&w)) {
                manifest[key] = address.into();
            }
        }
        if let Some(license) = conf.get("info.license") {
            manifest["license"] = license.into();
        }
        if let Some(words) = conf.get("info.keywords") {
            manifest["keywords"] = words.split(',').map(str::trim).filter(|w| !w.is_empty()).collect();
        }
        no_link(&folder.join("CHANGELOG.md"))?;
        if let Ok(bytes) = std::fs::read(folder.join("CHANGELOG.md")) {
            files.insert("CHANGELOG.md".into(), bytes);
        }
        files.insert("extension.json".into(), (serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())? + "\n").into_bytes());
        Ok(Self { files, warnings })
    }

    /// Writes what changed and takes away what is no longer there. The build tools stay.
    pub fn write(&self, folder: &Path) -> Result<PathBuf, String> {
        let made = folder.join(MADE);
        let built = self.files.contains_key("vite.config.mjs");
        let mut there = Files::new();
        // Somebody else's project may bring a link here; writing and tidying up would then happen outside of it.
        fn names(at: &Path, base: &str, into: &mut Files) -> Result<(), String> {
            if at.is_symlink() {
                return Err(format!("{} is a link. Delete it and run this again.", at.display()));
            }
            for entry in std::fs::read_dir(at).into_iter().flatten().flatten() {
                let name = format!("{base}{}", entry.file_name().to_string_lossy());
                let kind = entry.file_type().map_err(|e| e.to_string())?;
                if kind.is_symlink() {
                    return Err(format!("{} is a link. Delete it and run this again.", entry.path().display()));
                }
                if matches!(name.as_str(), "node_modules" | ".kit" | "package-lock.json") {
                    continue;
                }
                if kind.is_dir() { names(&entry.path(), &format!("{name}/"), into)? } else { into.insert(name, Vec::new()); }
            }
            Ok(())
        }
        names(&made, "", &mut there)?;
        for (path, bytes) in &self.files {
            project::write_in(&made, path, bytes)?;
        }
        for old in there.keys().filter(|p| !(self.files.contains_key(*p) || built && p.starts_with("dist/"))) {
            let _ = std::fs::remove_file(made.join(old));
        }
        if built {
            project::kit(&made)?;
        }
        Ok(made)
    }
}

fn build_files(files: &mut Files, words: &Words, conf: &Conf, from: &Path, parts: &Components) -> Result<(), String> {
    let mut sources = Files::new();
    collect(from, "", &mut sources)?;
    let mut wanted: BTreeMap<String, String> = BTreeMap::new();
    for (path, bytes) in sources {
        match path.as_str() {
            "Components.yml" | "tsconfig.json" | "package-lock.json" => {}
            "package.json" => {
                let all: Json = serde_json::from_slice(&bytes).map_err(|e| format!("package.json in the components folder has a mistake: {e}."))?;
                wanted.extend(all["dependencies"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))));
                // npm would bring in a folder of this machine.
                if let Some((name, _)) = wanted.iter().find(|(_, from)| from.starts_with(['.', '/', '~']) || ["file:", "link:"].iter().any(|word| from.contains(word))) {
                    return Err(format!("package.json in the components folder takes {} from a folder of this machine, which nobody else has. Use a version from npm.", package::plain(name)));
                }
            }
            _ => { files.insert(format!("src/components/{path}"), words.fill(&path, &bytes)?); }
        }
    }
    let mut index = String::from("// Made by Byteprint from Components.yml. Change that file, not this one.\nimport './compat/styles.css';\nimport { createElement } from 'react';\nimport { definePterodactylExtension } from '@pterodactyl/sdk';\nimport { start, visible } from './byteprint/runtime.js';\n");
    let mut names: Vec<&String> = parts.places.iter().map(|(_, c)| c).collect();
    names.sort();
    names.dedup();
    for (n, name) in names.iter().enumerate() {
        index += &format!("import Part{n} from './components/{name}';\n");
    }
    index += &format!("\nconst inside = (Part: any) => (props: any) => <div className='{}-x' style={{{{ display: 'contents' }}}}>{{createElement(Part, props)}}</div>;\n\nexport default definePterodactylExtension({{\n    setup(context) {{\n        start(context);\n        const {{ screens, slots }} = context;\n", words.id);
    for (place, name) in &parts.places {
        let n = names.iter().position(|c| *c == name).unwrap_or(0);
        index += &format!("        slots.register('{place}', inside(Part{n}));\n");
    }
    for (screen, Route { area, admins, component }) in parts.screens.iter().zip(&parts.routes) {
        let shown = if area == "server" || *admins { format!(", {{ visible: visible('{area}', {admins}) }}") } else { String::new() };
        index += &format!("        screens.register({}, () => import('./components/{component}').then((page: any) => ({{ default: inside(page.default) }})){shown});\n", screen["id"]);
    }
    index += "    },\n});\n";
    files.insert("src/index.tsx".into(), index.into_bytes());

    files.insert("src/compat/all.tsx".into(), COMPAT.replace("\r\n", "\n").into_bytes());
    files.insert("src/compat/jsx/jsx-runtime.ts".into(), include_bytes!("../runtime/compat/jsx-runtime.ts").to_vec());
    files.insert("src/compat/styles.css".into(), words.own(include_str!("../runtime/compat/styles.css")).replace("@source './**", "@source '../**").into_bytes());
    files.insert("src/compat/colors.css".into(), include_str!("../runtime/compat/colors.css").replace("\r\n", "\n").into_bytes());
    let mut paths = serde_json::Map::new();
    let mut alias = Vec::new();
    paths.insert(format!("@blueprint/extensions/{}/*", words.id), json!(["./src/components/*"]));
    paths.insert("#all".into(), json!(["./src/compat/all.tsx"]));
    alias.push(("#all".to_string(), "src/compat/all.tsx".to_string()));
    for (n, (module, code)) in MODULES.iter().enumerate() {
        if wanted.contains_key(*module) {
            continue; // The developer brings the real one.
        }
        let file = format!("src/compat/module{n}.ts");
        files.insert(file.clone(), format!("{code}\n").into_bytes());
        paths.insert((*module).into(), json!([format!("./{file}")]));
        alias.push(((*module).to_string(), file));
    }
    let list = alias.iter().map(|(module, file)| format!("    [{module:?}, {file:?}],\n")).collect::<String>();
    files.insert("vite.config.mjs".into(), format!(
        "import {{ copyFileSync, existsSync, readdirSync }} from 'node:fs';\nimport {{ dirname, isAbsolute, resolve, sep }} from 'node:path';\nimport {{ defineExtensionConfig }} from '@pterodactyl/sdk/vite';\n\nconst modules = new Map([\n{list}]);\n\nconst byteprint = {{\n    name: 'byteprint',\n    enforce: 'pre',\n    config: () => ({{ oxc: {{ jsx: {{ runtime: 'automatic', importSource: '#jsx' }} }} }}),\n    resolveId(id, from) {{\n        // A component must not bring along files from elsewhere on this machine.\n        const here = resolve('src') + sep;\n        if (from?.startsWith(here.replaceAll(sep, '/')) || from?.startsWith(here)) {{\n            const wanted = isAbsolute(id) ? resolve(id) : /^\\.{{1,2}}\\//.test(id) ? resolve(dirname(from.split('?')[0]), id) : here;\n            if (!wanted.startsWith(here) && !wanted.startsWith(resolve('node_modules') + sep)) this.error(`${{id}} is outside of the components folder.`);\n        }}\n        if (id === '#jsx/jsx-runtime' || id === '#jsx/jsx-dev-runtime') return resolve('src/compat/jsx/jsx-runtime.ts');\n        // v1 knew the components folder by this name.\n        if (id.startsWith('@blueprint/extensions/{own}/')) return this.resolve(resolve('src/components', id.slice('@blueprint/extensions/{own}/'.length)));\n        return modules.has(id) ? resolve(modules.get(id)) : undefined;\n    }},\n    closeBundle() {{\n        for (const file of existsSync('after') && existsSync('dist') ? readdirSync('after') : []) copyFileSync(`after/${{file}}`, `dist/${{file}}`);\n    }},\n}};\n\nexport default defineExtensionConfig({{ entry: 'src/index.tsx', plugins: [byteprint] }});\n",
        own = words.id,
    ).into_bytes());
    for (name, code) in project::shared() {
        files.insert(name.into(), words.own(code).into_bytes());
    }
    files.insert("postcss.config.mjs".into(), include_bytes!("../templates/react/postcss.config.mjs").to_vec());
    let mut npm: Json = serde_json::from_slice(&files["package.json"]).map_err(|e| e.to_string())?;
    npm["version"] = version(&conf.get("info.version").unwrap_or_default()).into();
    for (name, wanted) in wanted {
        npm["devDependencies"][name] = wanted.into();
    }
    files.insert("package.json".into(), (serde_json::to_string_pretty(&npm).map_err(|e| e.to_string())? + "\n").into_bytes());
    let types = json!({"compilerOptions": {
        "target": "ES2022", "module": "ESNext", "moduleResolution": "bundler", "preserveSymlinks": true, "jsx": "react-jsx",
        "lib": ["ES2023", "DOM", "DOM.Iterable"], "types": ["vite/client", "node"], "strict": false, "noEmit": true, "skipLibCheck": true, "allowSyntheticDefaultImports": true, "paths": paths,
    }, "include": ["src/**/*"]});
    files.insert("tsconfig.json".into(), (serde_json::to_string_pretty(&types).map_err(|e| e.to_string())? + "\n").into_bytes());
    // css={tw`...`} is allowed on every element.
    files.insert("src/compat/types.d.ts".into(), b"import 'react';\n\ndeclare module 'react' {\n    interface Attributes {\n        css?: any;\n    }\n    interface HTMLAttributes<T> {\n        css?: any;\n    }\n    interface SVGAttributes<T> {\n        css?: any;\n    }\n}\n".to_vec());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        let conf = Conf { all: serde_yaml_ng::from_str("info: { author: Ann }").unwrap(), raw: String::new() };
        Words::new(&conf, "my-tool", "My Tool", "1.0.0", false)
    }

    fn fill(path: &str, text: &str) -> String {
        String::from_utf8(words().fill(path, text.as_bytes()).unwrap()).unwrap()
    }

    #[test]
    fn words_are_filled() {
        assert_eq!(fill("a.php", "namespace {appcontext}; // {name} {author} !{name} {other} ${name}"), "namespace Byteprint\\Extensions\\mytool; // My Tool Ann {name} {other} ${name}");
        assert_eq!(fill("a.tsx", "<p>{name}</p> '{name}' {identifier} `${version}` {webroot/public}"), "<p>{name}</p> 'My Tool' my-tool `${version}` /extensions/my-tool/public");
        assert_eq!(fill("a.png", "{name}"), "{name}");
    }

    #[test]
    fn folders_are_found_from_the_file() {
        assert_eq!(fill("app/A.php", "<?php const X = '{root/data}/a'; $y = \"{root}\"; // {root}'\n$z = {root/public};"), "<?php const X = ''.__DIR__.'/../private/a'; $y = \"\".__DIR__.\"/../../..\"; // {root}'\n$z = (__DIR__.'/../public');");
        assert!(words().fill("x.blade.php", b"{root}").is_err());
        assert_eq!(fill("private/a/b.sh", "ls {root/data}/a"), "ls $(dirname \"$0\")/../../private/a");
    }

    #[test]
    fn paths_stay_in_the_folder() {
        for (path, fine) in [("a/b", true), ("./a/", true), ("a..b/c", true), ("../a", false), ("a/../../b", false), ("a/.. /b", false), ("C:/a", false), ("..\\a", false)] {
            let conf = Conf::parse(&format!("dashboard:\n  components: '{path}'\n")).unwrap();
            assert_eq!(conf.leaves().is_none(), fine, "{path}");
        }
        assert!(Conf::parse("info: { icon: ../../secret.png }").unwrap().leaves().is_some());
        assert!(Conf::parse("info: { icon: puzzle }").unwrap().leaves().is_none());
    }

    #[test]
    fn versions_fit_the_panel() {
        for (from, to) in [("v2.0.3", "2.0.3"), ("1.2", "1.2.0"), ("1", "1.0.0"), ("1.0-beta.2", "1.0.0-beta.2"), ("1.10", "1.10.0"), ("next", "next")] {
            assert_eq!(version(from), to);
        }
        let conf = Conf { all: serde_yaml_ng::from_str("info:\n  version: 1.10").unwrap(), raw: "info:\n  version: 1.10".into() };
        assert_eq!(conf.get("info.version").unwrap(), "1.10");
    }

    #[test]
    fn every_library_method_is_in_the_guide() {
        let guide = include_str!("../docs/library.md");
        let found = regex_lite::Regex::new(r"public function (\w+)\(").unwrap();
        let all: Vec<&str> = found.captures_iter(include_str!("../runtime/php/Library.php")).map(|c| c.get(1).unwrap().as_str()).filter(|name| *name != "__construct").collect();
        assert!(all.len() > 20);
        for name in all {
            assert!(guide.contains(&format!("`{name}(")), "{name} is not in docs/library.md");
        }
    }

    #[test]
    fn places_and_modules_exist() {
        let known = project::places();
        for (area, to) in AREAS {
            assert!(to.iter().all(|p| known.contains(&(*p).to_string())), "{area}");
        }
    }

    #[test]
    fn nothing_outside_the_folder_is_packed() {
        for bad in ["../x", "/etc/passwd", "a/../../b", "C:/x", "..\\x"] {
            assert!(inside(Path::new("."), "admin.view", bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn php_values_cannot_break_out() {
        assert_eq!(php(&json!({"a'b": ["x\\", 1, true, null]})), "['a\\'b' => ['x\\\\', 1, true, null]]");
    }

    #[cfg(unix)]
    #[test]
    fn links_lead_nowhere() {
        let top = std::env::temp_dir().join(format!("byp-links-{}", std::process::id()));
        let (project, other) = (top.join("project"), top.join("other"));
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("keep"), "x").unwrap();
        let made = Made { files: Files::from([("a.txt".to_string(), b"a".to_vec())]), warnings: Vec::new() };
        // The whole folder is a link, then one inside it.
        std::os::unix::fs::symlink(&other, project.join(MADE)).unwrap();
        assert!(made.write(&project).unwrap_err().contains("is a link"));
        std::fs::remove_file(project.join(MADE)).unwrap();
        std::fs::create_dir(project.join(MADE)).unwrap();
        std::os::unix::fs::symlink(&other, project.join(MADE).join("in")).unwrap();
        assert!(made.write(&project).unwrap_err().contains("is a link"));
        assert_eq!(std::fs::read_dir(&other).unwrap().count(), 1);
        // A path in conf.yml that goes through a link.
        std::os::unix::fs::symlink(&other, project.join("pub")).unwrap();
        assert!(inside(&project, "data.public", "pub/keep").unwrap_err().contains("link"));
        std::fs::remove_dir_all(top).unwrap();
    }
}
