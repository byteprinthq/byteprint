//! A practice panel on this machine, for people who build.

use crate::panel::Panel;
use crate::store;
use crate::ui::{Dot, Ui};
use serde_json::{Value, json};
use std::path::PathBuf;

const ADDRESS: &str = "http://localhost:58300";
const CONTAINER: &str = "byteprint-lab-panel-1";

fn folder() -> PathBuf {
    store::home().join("lab")
}

/// The password of the practice panel. Made once on this machine.
fn key() -> Result<String, String> {
    let place = folder().join("key");
    if let Some(key) = std::fs::read_to_string(&place).ok().filter(|k| !k.is_empty()) {
        return Ok(key);
    }
    // Its database only opens with the password it was made with.
    if docker(&["container", "inspect", "--format", "{{.Name}}", CONTAINER], "").is_ok() {
        return Err("There is a practice panel already, made with sudo or by another user, and its password is not in your folder. Use byp the way you did then, or remove that panel with everything in it: docker compose -p byteprint-lab down -v".into());
    }
    let mut bytes = [0u8; 12];
    getrandom::fill(&mut bytes).map_err(|e| format!("No password could be made: {e}."))?;
    let key = format!("Lab{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
    store::private_dir(&store::home()).and_then(|()| store::private_dir(&folder())).and_then(|()| store::write(&place, key.as_bytes())).map_err(|e| format!("{} cannot be written: {e}.", place.display()))?;
    Ok(key)
}

fn docker(words: &[&str], key: &str) -> Result<String, String> {
    let done = crate::panel::docker().args(words).env("LAB_KEY", key).output().map_err(|_| "A practice panel needs Docker, and Docker was not found on this machine.".to_string())?;
    let said = |bytes: &[u8]| String::from_utf8_lossy(bytes).lines().map(crate::package::plain).filter(|l| !l.trim().is_empty()).collect::<Vec<_>>();
    if done.status.success() {
        return Ok(said(&done.stdout).join("\n"));
    }
    let lines = said(&done.stderr);
    Err(format!("The practice panel did not start.\n{}", lines[lines.len().saturating_sub(5)..].join("\n")))
}

pub fn run(ui: &mut Ui, word: Option<&str>) -> Result<Value, String> {
    let compose = folder().join("compose.yml");
    let key = key()?;
    std::fs::write(&compose, include_str!("../lab/compose.yml")).and_then(|()| std::fs::write(folder().join("seed.php"), include_str!("../lab/seed.php"))).map_err(|e| format!("The practice panel cannot be prepared: {e}."))?;
    let file = compose.display().to_string();
    match word {
        Some("stop") => {
            ui.busy("Stopping the practice panel");
            let done = docker(&["compose", "-f", &file, "stop"], &key);
            ui.quiet();
            done?;
            ui.line("The practice panel is stopped. Everything in it is kept. Start it again: byp lab");
            return Ok(json!({"running": false}));
        }
        Some(_) => return Err("There is byp lab and byp lab stop.".into()),
        None => {}
    }
    ui.busy("Starting a practice panel. The first time it is downloaded, which takes a few minutes");
    let started = docker(&["compose", "-f", &file, "up", "-d", "--wait"], &key).and_then(|_| {
        docker(&["exec", CONTAINER, "php", "artisan", "migrate", "--seed", "--force"], &key)?;
        // Fails when the user is already there, which is fine.
        let word = format!("--password={key}");
        let _ = docker(&["exec", CONTAINER, "php", "artisan", "p:user:make", "--email=lab@example.test", "--username=lab", "--name-first=Lab", "--name-last=Admin", &word, "--admin=1"], &key);
        docker(&["cp", &folder().join("seed.php").display().to_string(), &format!("{CONTAINER}:/tmp/seed.php")], &key)?;
        docker(&["exec", CONTAINER, "php", "/tmp/seed.php"], &key)
    });
    ui.quiet();
    started?;
    let place = format!("docker:{CONTAINER}");
    Panel::find(Some(&place), None)?;
    ui.step(Dot::Good, "Panel", &format!("{ADDRESS}, only on this machine"));
    ui.step(Dot::Good, "Sign in", &format!("lab, password {key}"));
    ui.line("");
    ui.line(&format!("Build on it: {}", ui.cmd("byp dev --lab")));
    ui.line(&ui.soft("Stop it with byp lab stop. Its server is only for show, so the console and files stay empty."));
    Ok(json!({"running": true, "address": ADDRESS, "panel": place, "user": "lab"}))
}

pub fn place() -> String {
    format!("docker:{CONTAINER}")
}
