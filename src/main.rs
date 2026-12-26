//! byp: build, install and manage extensions and themes for Pterodactyl v2.

mod admin;
mod backup;
mod bare;
mod color;
mod compose;
mod conf;
mod convert;
mod dev;
mod directory;
mod github;
mod home;
mod lab;
mod lists;
mod menu;
mod moving;
mod needs;
mod ops;
mod package;
mod panel;
mod print;
mod project;
mod renew;
mod site;
mod standin;
mod still;
mod store;
mod style;
mod ui;
mod v1;
mod whole;

use ops::Options;
use panel::Panel;
use std::process::ExitCode;
use store::{Config, Store};
use ui::Ui;

const HELP: &[(&str, &str)] = &[
    ("install <file or link>", "Install an extension from a file, by name or from its GitHub page."),
    ("off <name>", "Pause it. Settings and data stay."),
    ("on <name>", "Turn it back on."),
    ("off --all", "Turn everything off in an emergency."),
    ("on --all", "Turn back on what off --all paused."),
    ("search [words]", "Look for extensions and themes in the extension list."),
    ("show <name>", "What a listed one does, its versions and links."),
    ("update [name]", "Update every extension, with a restore point first."),
    ("undo [name or number]", "Go back to before the last change, or to a point of byp history."),
    ("settle", "Say that a database byp left half there is whole again."),
    ("remove <name>", "Take it out."),
    ("query <name>", "Everything about one extension."),
    ("list", "What is installed, its version and state."),
    ("doctor", "Find the problem and the command that fixes it."),
    ("doctor --find", "Search for the extension that causes a problem."),
    ("doctor --fix", "Repair what byp can repair by itself."),
    ("backup [folder]", "Everything in one file: database, keys, extensions, uploads."),
    ("backup restore <file>", "Bring the panel back to that backup."),
    ("move", "Take a panel 1.x to 2.x on this machine, rehearsed on a copy first."),
    ("move back", "Bring the old panel back, also after a move that was cut off."),
    ("move away", "Delete what a move left over, when all is well."),
    ("theme [name or file]", "See the themes, or change the look for everyone."),
    ("kit [name or file]", "Install a whole setup in one step."),
    ("kit save <file>", "Write your setup to a file for the next panel."),
    ("ready <version>", "Which extensions work with that panel version."),
    ("history", "What was changed, and when."),
    ("info", "Your panel at a glance."),
    ("self-update", "Get the newest byp."),
    ("debug [lines]", "The last lines of the panel's own log."),
    ("admin", "Give Byteprint its own section in the panel's admin area, the first time with the theme Roost."),
];

const BUILD: &[(&str, &str)] = &[
    ("init [name]", "Start an extension that is written as conf.yml."),
    ("convert <file>", "Bring an extension for v1 over to v2."),
    ("help conf", "Everything conf.yml can say."),
    ("create <name>", "Start from a template without conf.yml, or a theme."),
    ("parts [word]", "Every part of the panel you can rebuild or add to."),
    ("take <part>", "Copy a part of the panel into your theme, to change it."),
    ("lab", "Start a practice panel on this machine. Needs Docker."),
    ("build [folder]", "Install it once, as it is now."),
    ("dev [folder]", "Install it again after every save. Also: byp watch."),
    ("validate [file]", "Run the checks an install runs, without a panel."),
    ("package [folder]", "Make the file you share. Also: byp export."),
    ("make-list <folder>", "Write an extension list from a folder of packages."),
    ("completions <shell>", "Tab completion for bash, zsh or fish."),
];

const FLAGS: &[(&str, &str)] = &[
    ("--dry-run", "Check only, change nothing."),
    ("--yes", "Agree to questions, for scripts."),
    ("--wait", "Wait while another byp is changing the panel, 15 minutes at most."),
    ("--look", "With move: only look and say what is in the way."),
    ("--to <version>", "With move: the version of 2.x to go to."),
    ("--with-database", "With undo: also put the database back."),
    ("--allow-design", "Install although it repaints the panel."),
    ("--new-source", "Take an extension from another place than before. --yes does not cover that."),
    ("--new-notes", "Go on without byp's notes about this panel when they cannot be read. The old file is kept."),
    ("--with-key", "With backup restore: take over the keys of the backup."),
    ("--other-version", "With backup restore: use one of another panel version."),
    ("--half", "With backup restore: use a copy byp made while the database may have been only half there."),
    ("--cut-off", "With undo: go back over everything that was cut off half way."),
    ("--no-theme", "With admin, the first time: without the theme Roost."),
    ("--kit <name>", "With admin, the first time: only this kit, not everything."),
    ("--only-tool", "With admin, the first time: no extensions and no theme."),
    ("--panel <where>", "A folder, or docker:NAME."),
    ("--lab", "Use the practice panel of byp lab."),
    ("--url <address>", "Where the panel opens, for the health check."),
    ("--directory <list>", "The extension list to use."),
    ("--type <kind>", "With search: theme or extension."),
    ("--template <kind>", "With create: message, page, full, backend, react, theme or layout. With init: barebones, page, form, components, console or full."),
    ("--ci", "With init: also a GitHub workflow that checks and packs it."),
    ("--remember", "Keep --panel, --url and --directory for next time."),
    ("--json", "Answer as JSON."),
    ("--no-color", "Plain text."),
];

const SAME: &[(&str, &str)] = &[
    ("-install", "install"), ("-add", "install"), ("-i", "install"), ("-remove", "remove"), ("-r", "remove"), ("-query", "query"), ("-q", "query"),
    ("-init", "init"), ("-I", "init"), ("-build", "build"), ("-b", "build"), ("-watch", "watch"), ("-export", "export"), ("-e", "export"),
    ("-version", "version"), ("-v", "version"), ("-help", "help"), ("-info", "info"), ("-f", "info"), ("-debug", "debug"),
];

/// Finds the panel. With several, asks once and remembers the answer.
fn open(place: Option<String>, url: Option<String>, ui: &Ui, config: &mut Config) -> Result<Panel, String> {
    let found = Panel::find(place.as_deref(), url.clone());
    let known = found.as_ref().ok().map(|p| match &p.place {
        panel::Place::Host(folder) => folder.clone(),
        panel::Place::Docker(name) => format!("docker:{name}"),
    });
    if let Some(why) = moving::unfinished(known.as_deref().or(place.as_deref())) {
        return Err(why);
    }
    if found.is_ok() || place.is_some() || !menu::possible() {
        return found;
    }
    let names = Panel::containers().unwrap_or_default();
    if names.len() < 2 {
        return found;
    }
    let rows: Vec<menu::Row> = names.iter().map(|n| menu::Row::new(n, "Docker")).collect();
    let Some(n) = menu::pick(ui, "Which panel?", &rows, 0) else { return found };
    let chosen = format!("docker:{}", names[n]);
    let panel = Panel::find(Some(&chosen), url)?;
    config.panel = Some(chosen);
    config.save()?;
    Ok(panel)
}

/// One after the other, and no further when one fails.
fn several(names: &[String], mut run: impl FnMut(&str) -> Result<serde_json::Value, String>) -> Result<serde_json::Value, String> {
    if let [one] = names {
        return run(one);
    }
    let mut done = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for name in names {
        // Two files of the same extension count too.
        let name = if ops::is_path(name) { package::Package::open(std::path::Path::new(name)).map_or_else(|_| name.clone(), |p| p.manifest.id) } else { name.clone() };
        if seen.contains(&name) {
            return Err(format!("{} is named twice. Nothing was changed.", package::plain(&name)));
        }
        seen.push(name);
    }
    for name in names {
        done.push(run(name).map_err(|why| if done.is_empty() { why } else { format!("{why} The {} before it are done.", done.len()) })?);
    }
    Ok(done.into())
}

fn main() -> ExitCode {
    let mut words: Vec<String> = Vec::new();
    let mut options = Options { dry_run: false, yes: false, with_database: false, allow_design: false, new_source: false, own: false, with_key: false, other_version: false, half: false, no_theme: false, only_tool: false, kit: None, directory: std::env::var("BYP_DIRECTORY").ok() };
    if std::env::args().skip(1).any(|a| a == "--lab") || std::env::args().nth(1).is_some_and(|w| matches!(w.trim_start_matches('-'), "dev" | "watch" | "w" | "build" | "b" | "lab")) {
        store::building();
    }
    let mut config = Config::load();
    let (mut find, mut fix, mut once, mut remember, mut template, mut kind) = (false, false, false, false, None, None);
    let (mut ci, mut source, mut cut_off) = (false, None, false);
    let (mut look, mut to) = (false, None);
    let (mut all, mut json, mut no_color, mut help) = (false, false, false, false);
    let mut place = std::env::var("BYP_PANEL").ok();
    let mut url = std::env::var("BYP_URL").ok();
    let mut problem = None;
    let mut given: Vec<String> = std::env::args().skip(1).collect();
    // The way it is written for v1 works too: byp -install name, byp -b.
    if let Some(first) = given.first_mut() {
        *first = SAME.iter().find(|(old, _)| old == first).map_or_else(|| first.clone(), |(_, new)| (*new).to_string());
    }
    let mut args = given.into_iter();
    while let Some(arg) = args.next() {
        let (flag, mut value) = match arg.split_once('=') {
            Some((f, v)) if f.starts_with("--") => (f.to_string(), Some(v.to_string())),
            _ => (arg.clone(), None),
        };
        match flag.as_str() {
            "--dry-run" => options.dry_run = true,
            "--yes" | "-y" => options.yes = true,
            "--wait" => store::wait(),
            "--with-database" => options.with_database = true,
            "--allow-design" => options.allow_design = true,
            "--new-source" => options.new_source = true,
            "--new-notes" => store::new_notes(),
            "--with-key" => options.with_key = true,
            "--other-version" => options.other_version = true,
            "--half" => options.half = true,
            "--no-theme" => options.no_theme = true,
            "--only-tool" => options.only_tool = true,
            "--all" => all = true,
            "--find" => find = true,
            "--fix" => fix = true,
            "--cut-off" => cut_off = true,
            "--once" => once = true,
            "--look" => look = true,
            "--ci" => ci = true,
            "--lab" => place = Some(lab::place()),
            "--remember" => remember = true,
            "--json" => json = true,
            "--no-color" => no_color = true,
            "--help" | "-h" => help = true,
            "--version" | "-V" => words.insert(0, "version".into()),
            "--panel" | "--kit" | "--url" | "--directory" | "--template" | "--type" | "--source" | "--to" => {
                value = value.or_else(|| args.next()).filter(|v| !v.starts_with("--"));
                if value.is_none() {
                    problem = Some(format!("{flag} needs a value."));
                }
                match flag.as_str() {
                    "--panel" => place = value,
                    "--to" => to = value,
                    "--kit" => options.kit = value,
                    "--url" => url = value,
                    "--template" => template = value,
                    "--type" => kind = value,
                    "--source" => source = value,
                    _ => options.directory = value,
                }
            }
            f if f.starts_with('-') => problem = Some(format!("Unknown option {}. See byp help.", package::plain(f))),
            _ => words.push(arg),
        }
    }
    let mut ui = Ui::new(json, no_color);
    let command = words.first().cloned().unwrap_or_else(|| if menu::possible() && !json { "home".into() } else { "help".into() });
    let command = match command.as_str() {
        _ if help => "help".to_string(),
        "watch" => "dev".into(),
        "export" => "package".into(),
        "build" => {
            once = true;
            "dev".into()
        }
        _ => command,
    };
    let rest = words.get(1..).unwrap_or_default().to_vec();
    let one = |example: &str| match rest.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(format!("Which one? For example: byp {command} {example}")),
        _ => Err("One at a time, please.".to_string()),
    };
    // Mistakes in the command itself end with code 2, before anything is touched.
    let usage = problem.map(Err).unwrap_or_else(|| match command.as_str() {
        "help" | "version" => Ok(()),
        "init" if options.dry_run => Err("byp init has no --dry-run. It writes files in this folder only.".into()),
        "init" if rest.len() < 2 => Ok(()),
        "init" => Err("One at a time, please.".into()),
        "convert" => one("my-extension.blueprint").map(|_| ()),
        "query" => one("player-manager").map(|_| ()),
        "completions" => one("bash").map(|_| ()),
        "debug" if rest.is_empty() || (rest.len() == 1 && rest[0].parse::<u16>().is_ok_and(|n| n > 0)) => Ok(()),
        "debug" => Err("Say how many lines, for example: byp debug 100".into()),
        "search" if kind.as_deref().is_none_or(|k| matches!(k, "theme" | "extension")) => Ok(()),
        "search" => Err("--type is theme or extension.".into()),
        "show" => one("player-manager").map(|_| ()),
        "make-list" if rest.len() < 2 => Ok(()),
        "make-list" => Err("One at a time, please.".into()),
        "list" if rest.first().is_some_and(|w| w == "make") => Err("byp list shows what is installed. To write an extension list: byp make-list <folder>".into()),
        "info" | "list" | "doctor" | "history" | "admin" | "settle" | "self-update" if rest.is_empty() => Ok(()),
        "info" | "list" | "doctor" | "history" | "admin" | "settle" | "self-update" => Err(format!("byp {command} takes no name.")),
        "home" => Ok(()),
        "install" | "remove" if rest.len() > 1 => Ok(()),
        "install" => one("my-extension.byp").map(|_| ()),
        "create" | "package" | "take" if options.dry_run => Err(format!("byp {command} has no --dry-run. It writes files in this folder only.")),
        "create" => one("my-extension").map(|_| ()),
        "ready" => one("2.1.0").map(|_| ()),
        "take" => one("page.server.console").map(|_| ()),
        "dev" | "package" | "validate" | "parts" | "lab" if rest.len() < 2 => Ok(()),
        "dev" | "package" | "validate" | "parts" | "lab" => Err("One at a time, please.".into()),
        "theme" if rest.len() < 2 => Ok(()),
        "theme" => Err("One at a time, please.".into()),
        "kit" if rest.len() < 2 && rest.first().is_none_or(|w| w != "save") => Ok(()),
        "kit" if rest.len() == 2 && rest[0] == "save" => Ok(()),
        "kit" => Err("For example: byp kit starter, or byp kit save my-setup.json".into()),
        "backup" if rest.len() < 2 && rest.first().is_none_or(|w| w != "restore") => Ok(()),
        "backup" if rest.len() == 2 && rest[0] == "restore" => Ok(()),
        "backup" if rest == ["restore"] => Err("Which file? For example: byp backup restore byteprint-backup-2026-12-22-185407.tar.gz".into()),
        "backup" => Err("For example: byp backup /root, or byp backup restore <file>".into()),
        "on" | "off" if all && rest.is_empty() => Ok(()),
        "on" | "off" | "remove" => one("player-manager").map(|_| ()),
        "move" if rest.is_empty() || (rest.len() == 1 && matches!(rest[0].as_str(), "back" | "away")) => Ok(()),
        "move" => Err("It is byp move, byp move back or byp move away.".into()),
        _ if look || to.is_some() => Err("--look and --to belong to byp move.".into()),
        "undo" if cut_off && !rest.is_empty() => Err("Either one point, or --cut-off for everything that was cut off.".into()),
        "undo" if rest.len() < 2 => Ok(()),
        "undo" => Err("One at a time, please.".into()),
        "update" => Ok(()),
        _ => Err(format!("Unknown command {}. See byp help.", package::plain(&command))),
    });
    if let Err(error) = usage {
        ui.finish(&command, &Err(error));
        return ExitCode::from(2);
    }
    if command == "help" && rest.first().is_some_and(|w| w == "conf") {
        print!("{}", dev::conf_help());
        return ExitCode::SUCCESS;
    }
    if command == "completions" {
        let names = HELP.iter().chain(BUILD).filter_map(|(what, _)| what.split_whitespace().next()).chain(["watch", "export"]);
        let mut names: Vec<&str> = names.collect();
        names.sort_unstable();
        names.dedup();
        let names = names.join(" ");
        let flags = FLAGS.iter().filter_map(|(what, _)| what.split_whitespace().next()).collect::<Vec<_>>().join(" ");
        match rest[0].as_str() {
            "bash" => println!("_byp() {{\n  local at=\"${{COMP_WORDS[COMP_CWORD]}}\"\n  if [ \"$COMP_CWORD\" = 1 ]; then COMPREPLY=($(compgen -W \"{names}\" -- \"$at\"));\n  elif [ \"${{at#--}}\" != \"$at\" ]; then COMPREPLY=($(compgen -W \"{flags}\" -- \"$at\"));\n  else COMPREPLY=($(compgen -f -- \"$at\")); fi\n}}\ncomplete -o filenames -F _byp byp"),
            "zsh" => println!("_byp() {{\n  if (( CURRENT == 2 )); then compadd -- {names}\n  elif [[ $words[CURRENT] == --* ]]; then compadd -- {flags}\n  else _files; fi\n}}\ncompdef _byp byp"),
            "fish" => println!("complete -c byp -n __fish_use_subcommand -f -a '{names}'\n{}", FLAGS.iter().filter_map(|(what, text)| Some(format!("complete -c byp -l {} -d '{}'", what.split_whitespace().next()?.trim_start_matches('-'), text.replace('\'', "\\'")))).collect::<Vec<_>>().join("\n")),
            _ => {
                ui.finish(&command, &Err("Choose bash, zsh or fish.".into()));
                return ExitCode::from(2);
            }
        }
        return ExitCode::SUCCESS;
    }
    if command == "help" && json {
        let commands: Vec<_> = HELP.iter().chain(BUILD).map(|(what, text)| serde_json::json!({"command": what, "text": text})).collect();
        ui.finish("help", &Ok(commands.into()));
        return ExitCode::SUCCESS;
    }
    if command == "help" {
        ui.line(&format!("{} {}", ui.bold("Byteprint"), ui.soft("by Zrzur. Build, install and manage extensions and themes for Pterodactyl v2.")));
        ui.line("");
        for (what, text) in HELP {
            ui.line(&format!("  {} {}", ui.cmd(&format!("byp {what:<21}")), ui.soft(text)));
        }
        ui.line("");
        ui.line(&ui.bold("Building extensions and themes"));
        for (what, text) in BUILD {
            ui.line(&format!("  {} {}", ui.cmd(&format!("byp {what:<21}")), ui.soft(text)));
        }
        ui.line("");
        for (what, text) in FLAGS {
            ui.line(&format!("  {} {}", ui.cmd(&format!("{what:<22}")), ui.soft(text)));
        }
        return ExitCode::SUCCESS;
    }
    if command == "version" {
        println!("byp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let here = rest.first().map_or(".", String::as_str);
    if remember {
        config.panel = place.as_deref().map(|p| if p.starts_with("docker:") { p.to_string() } else { panel::whole(p) }).or(config.panel);
        config.url = url.clone().or(config.url);
        config.source = source.or(config.source);
        config.directory = options.directory.clone().or(config.directory);
        if let Err(error) = config.save() {
            ui.finish(&command, &Err(error));
            return ExitCode::FAILURE;
        }
    }
    // An address belongs to the panel it was remembered with.
    let url = url.or_else(|| config.url.clone().filter(|_| place.is_none() || remember || place == config.panel));
    let place = place.or(config.panel.clone());
    options.directory = options.directory.take().or(config.directory.clone());
    options.own = command == "dev";
    still::doing(&format!("byp {command}"));
    let result = match command.as_str() {
        "validate" => dev::validate(&mut ui, here),
        "init" => dev::init(&mut ui, rest.first().map(String::as_str), template.as_deref(), ci),
        "convert" => convert::run(&mut ui, here),
        "move" => moving::run(&mut ui, rest.first().map(String::as_str), place.as_deref(), url, &moving::Wish { look: look || options.dry_run, yes: options.yes, to }),
        "parts" => project::parts(&ui, rest.first().map(String::as_str)),
        "lab" => lab::run(&mut ui, rest.first().map(String::as_str)),
        "take" => project::take(&mut ui, here),
        "package" => dev::package(&mut ui, here),
        "create" => dev::create(&mut ui, here, template.as_deref()),
        "search" => lists::search(&ui, &rest, kind.as_deref(), &options),
        "show" => lists::show(&ui, Panel::find(place.as_deref(), url), here, &options),
        "make-list" => lists::make(&mut ui, here, &options),
        "kit" if rest.is_empty() => ops::kits(&ui, &options),
        "self-update" => renew::run(&mut ui, &config, &options),
        _ => open(place, url, &ui, &mut config).and_then(|panel| {
            standin::may(&command, command == "doctor" && !fix)?;
            // These only look, but what they see may be half a database.
            if (matches!(command.as_str(), "query" | "debug" | "ready") || (command == "kit" && rest.len() == 2) || (command == "theme" && rest.is_empty())) && let Ok(store) = Store::open(&panel, false) {
                ops::mention_half(&panel, &store, &mut ui);
            }
            let result = match command.as_str() {
            "query" => ops::query(&panel, &ui, here),
            "debug" => ops::debug(&panel, &ui, rest.first().map_or("50", String::as_str)),
            "home" => home::run(&panel, &mut ui, &options),
            "dev" => dev::dev(&panel, &mut ui, here, &options, once),
            "theme" if rest.is_empty() => ops::themes(&panel, &ui, &options),
            "ready" => ops::ready(&panel, &mut ui, here, &options),
            "kit" if rest.len() == 2 => ops::kit_save(&panel, &mut ui, &rest[1], &options),
            _ => {
                let looking = matches!(command.as_str(), "info" | "list" | "history") || (command == "doctor" && !find && !fix);
                let settles = matches!(command.as_str(), "undo" | "settle") || (command == "backup" && rest.len() == 2);
                let mut store = if looking || options.dry_run { Store::open(&panel, false)? } else if fix { Store::open(&panel, true)? } else { ops::enter(&panel, &mut ui, settles)? };
                if fix {
                    ops::readable(&mut store, &mut ui)?;
                } else if options.dry_run && !looking {
                    ops::mention_unreadable(&store, &mut ui);
                }
                if (options.dry_run || fix) && !settles && let Some(half) = store.half().filter(|_| fix || !panel.busy()) {
                    return Err(half.words());
                }
                if looking && command != "doctor" {
                    ops::mention_half(&panel, &store, &mut ui);
                }
                if !looking && !options.dry_run && !settles {
                    ops::mention_cut_off(&store, &mut ui);
                }
                match command.as_str() {
                    "info" => ops::info(&panel, &ui),
                    "list" => ops::list(&panel, &store, &ui),
                    "doctor" if find => ops::find(&panel, &mut store, &mut ui),
                    "doctor" if fix => ops::fix(&panel, &mut store, &mut ui, &options),
                    "doctor" => ops::doctor(&panel, &store, &mut ui, &options),
                    "backup" if rest.len() == 2 => backup::restore(&panel, &mut store, &mut ui, &rest[1], &options),
                    "backup" => backup::create(&panel, &store, &mut ui, rest.first().map(String::as_str), &options),
                    "history" => ops::history(&panel, &store, &ui),
                    "admin" => admin::run(&panel, &mut store, &mut ui, &options),
                    "install" => several(&rest, |what| ops::install(&panel, &mut store, &mut ui, what, &options)),
                    "theme" => ops::theme(&panel, &mut store, &mut ui, here, &options),
                    "kit" => ops::kit(&panel, &mut store, &mut ui, here, &options),
                    "update" => {
                        let done = ops::update(&panel, &mut store, &mut ui, &rest, &options);
                        // Byteprint's own section comes with this program, not from the list.
                        if done.is_ok() && rest.is_empty() && !options.dry_run && admin::older(&panel) && let Err(why) = admin::run(&panel, &mut store, &mut ui, &options) {
                            ui.step(ui::Dot::Care, "Byteprint", &format!("its own section stayed as it was: {why}"));
                        }
                        done
                    }
                    "settle" => ops::settle(&panel, &mut store, &mut ui, &options),
                    "undo" if cut_off => ops::undo_cut_off(&panel, &mut store, &mut ui, &options),
                    "undo" => ops::undo(&panel, &mut store, &mut ui, rest.first().map(String::as_str), &options),
                    "remove" => several(&rest, |id| ops::remove(&panel, &mut store, &mut ui, id, &options)),
                    on_off if all => ops::turn_all(&panel, &mut store, &mut ui, on_off == "on", &options),
                    on_off => ops::turn(&panel, &mut store, &mut ui, here, on_off == "on", &options),
                }
            }
            };
            // The section in the admin area shows what was done, and the last visit of the doctor.
            let looked = command == "doctor" && !find && !fix;
            let copied = command == "backup" && rest.len() < 2;
            let busy = result.as_ref().is_err_and(|why| why.starts_with(store::BUSY));
            if looked || (!busy && !options.dry_run && !copied && !matches!(command.as_str(), "info" | "list" | "history" | "ready" | "query" | "debug")) {
                ui.busy("Writing it down");
                if !looked && panel.wake_worker() {
                    ui.quiet();
                    ui.step(ui::Dot::Good, "Queue", "the panel's worker had stopped and runs again");
                }
                panel.settle_dates();
                admin::note(&panel, result.as_ref().ok().filter(|_| looked));
                ui.quiet();
            }
            standin::reopen(&panel, &mut ui, result.is_ok() && !options.dry_run && (matches!(command.as_str(), "off" | "undo" | "remove") || (command == "doctor" && (find || fix))));
            result
        }),
    };
    standin::close();
    ui.finish(&command, &result);
    match result {
        Ok(_) => ExitCode::SUCCESS,
        Err(why) if why.starts_with(store::BUSY) => ExitCode::from(3),
        Err(_) => ExitCode::FAILURE,
    }
}
