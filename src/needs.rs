//! Whether the extensions still get from this panel what they use: classes, methods, tables, addresses, places on the pages.
//! `runtime/future/needs.php` reads both sides inside the panel and changes nothing. `kit/panel.json` is the last panel everything was tried on.

use crate::package::plain;
use crate::panel::{Panel, State};
use crate::store::Store;
use crate::ui::{Dot, Ui};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const READ: &str = include_str!("../runtime/future/needs.php");
const KNOWN: &str = include_str!("../kit/panel.json");
/// So many parts of one extension are named; the rest are counted.
const NAMED: usize = 3;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Gone {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub why: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Answer {
    pub panel: String,
    pub php: String,
    pub gone: Vec<Gone>,
}

/// The same panel with the same extensions gives the same answer, so it is asked once.
#[derive(Serialize, Deserialize)]
struct Kept {
    of: String,
    answer: Answer,
}

impl Gone {
    /// PHP itself refuses the class: whoever loads it is stopped, and nobody can catch that.
    fn stops(&self) -> bool {
        self.kind == "load"
    }

    fn words(&self) -> String {
        let name = plain(&self.name);
        let short = name.rsplit('\\').next().unwrap_or(&name).to_string();
        let what = match self.kind.as_str() {
            "load" => return format!("PHP cannot load {name}: {}", plain(&self.why)),
            "php" => return format!("{}: {name}", plain(&self.why)),
            "class" | "extends" => format!("the class {name}"),
            "table" => format!("the table {name}"),
            "column" => format!("the column {name}"),
            "address" => format!("the address {name}"),
            "route" => format!("the route {name}"),
            "command" => format!("the command {name}"),
            "config" => format!("the setting {name}"),
            "place" => format!("the place {name} on the pages"),
            "part" | "module" => format!("the part {name} of the pages"),
            "mark" => format!("{name} in the pages, which its look needs,"),
            _ => short,
        };
        let at = if self.at.is_empty() { String::new() } else { format!(" ({})", plain(&self.at)) };
        format!("{what} {}{at}", plain(&self.why))
    }
}

/// Which panel, which PHP and which extensions: when one of them changes, the question is new.
fn key(state: &State, php: &str) -> String {
    let on: Vec<String> = state.extensions.iter().filter(|(_, e)| e.enabled).map(|(id, e)| format!("{id} {}", e.manifest.version)).collect();
    format!("{} {} {} {}", env!("CARGO_PKG_VERSION"), state.version, php.trim(), on.join(" "))
}

pub fn ask(panel: &Panel, store: &Store, state: &State, down: bool, ui: &mut Ui) -> Result<Answer, String> {
    if !state.extensions.values().any(|e| e.enabled) {
        return Ok(Answer::default());
    }
    let of = key(state, &panel.php()?);
    // After a change by hand the files differ and the versions do not, so with a panel that is down or an answer with something wrong it is asked again.
    if let Some(kept) = store.read_side::<Kept>("fits.json").filter(|k| !down && k.of == of && k.answer.gone.is_empty()) {
        return Ok(kept.answer);
    }
    ui.busy("Comparing what the extensions use with what this panel has. The first time takes up to a minute");
    let on: Vec<&str> = state.extensions.iter().filter(|(_, e)| e.enabled).map(|(id, _)| id.as_str()).collect();
    let said = panel.php_file(&format!("{READ}\n__halt_compiler();{KNOWN}"), &[&["doctor", "-"], on.as_slice()].concat())?;
    let answer: Answer = serde_json::from_str(said.lines().last().unwrap_or_default()).map_err(|_| "its answer cannot be read".to_string())?;
    store.write_side("fits.json", &Kept { of, answer: answer.clone() });
    Ok(answer)
}

/// Says it for each extension and adds what helps. Gives what the page in the panel shows.
pub fn tell(answer: &Answer, state: &State, down: bool, ui: &mut Ui, fixes: &mut Vec<(String, String)>) -> Value {
    let mut by: BTreeMap<&str, Vec<&Gone>> = BTreeMap::new();
    for gone in &answer.gone {
        by.entry(gone.id.as_str()).or_default().push(gone);
    }
    if by.is_empty() && !answer.panel.is_empty() {
        ui.step(Dot::Good, "Fits", &format!("this panel has everything the extensions use (panel {}, PHP {})", plain(&answer.panel), plain(&answer.php)));
    }
    let mut unfit = Vec::new();
    for (id, mut all) in by {
        all.sort_by_key(|g| !g.stops());
        let stops = all[0].stops();
        let words: Vec<String> = all.iter().take(NAMED).map(|g| g.words()).collect();
        let more = if all.len() > NAMED { format!("; and {} more", all.len() - NAMED) } else { String::new() };
        ui.step(if stops { Dot::Bad } else { Dot::Care }, "Fits", &format!("{id}: {}{more}", words.join("; ")));
        if stops && down {
            fixes.insert(0, (format!("{id} stops PHP on this panel, so every page is down. Without it the panel opens; its settings and data stay."), format!("byp off {id}")));
        } else if stops {
            fixes.push((format!("PHP cannot load a part of {id} here. Until there is a newer version, it is safer off."), format!("byp off {id}")));
        } else {
            fixes.push((format!("{id} uses something this panel does not have, so a part of it does not work. The panel and the others go on. A newer version of it may fit."), format!("byp update {id}")));
        }
        unfit.push(json!({"id": id, "version": state.extensions.get(id).map(|e| &e.manifest.version), "stops": stops, "parts": all.iter().take(20).map(|g| g.words()).collect::<Vec<_>>()}));
    }
    Value::Array(unfit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone(kind: &str, name: &str, why: &str, at: &str) -> Gone {
        Gone { id: "x".into(), kind: kind.into(), name: name.into(), why: why.into(), at: at.into() }
    }

    #[test]
    fn what_is_gone_is_named_with_its_place() {
        assert_eq!(gone("method", "Pterodactyl\\Models\\Server::node", "is gone", "php/A.php:3").words(), "Server::node is gone (php/A.php:3)");
        assert_eq!(gone("column", "servers.uuid", "is gone", "").words(), "the column servers.uuid is gone");
        assert!(gone("load", "X\\Y", "Declaration of X\\Y::a() must be compatible", "").words().starts_with("PHP cannot load X\\Y: Declaration"));
        assert!(!gone("class", "A\u{1b}[31mB", "is gone", "").words().contains('\u{1b}'));
    }

    #[test]
    fn a_class_php_refuses_comes_first_and_brings_the_panel_back() {
        let answer = Answer { panel: "2.1.0".into(), php: "8.5.0".into(), gone: vec![gone("method", "A::b", "is gone", ""), gone("load", "X\\Y", "no", "")] };
        let (mut ui, mut fixes) = (Ui::new(true, false), Vec::new());
        let unfit = tell(&answer, &State::default(), true, &mut ui, &mut fixes);
        assert_eq!(fixes[0].1, "byp off x");
        assert_eq!(unfit[0]["stops"], true);
        assert!(unfit[0]["parts"][0].as_str().unwrap().starts_with("PHP cannot load"));
    }

    #[test]
    fn the_known_panel_is_the_one_byp_was_tried_with() {
        let known: Value = serde_json::from_str(KNOWN).unwrap();
        assert!(known["panel"].as_str().unwrap().starts_with(crate::panel::TRIED));
        assert_eq!(known["panel"].as_str().unwrap(), crate::v1::newest_tried(), "byp move goes to the panel everything was tried on");
        for part in ["columns", "routes", "modules", "places", "classes", "outside"] {
            assert!(known[part].as_object().map_or_else(|| known[part].as_array().unwrap().len(), serde_json::Map::len) > 5, "{part}");
        }
        assert!(!READ.contains("\n__halt_compiler();\n"));
    }
}
