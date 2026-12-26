//! A panel in Docker that a compose file describes: which one, and what has to change in that file for another version.

use crate::package::plain;
use crate::panel::docker;
use crate::site::say;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Stdio;

/// The only image whose way from 1.x to 2.x is known.
pub const IMAGE: &str = "ghcr.io/pterodactyl/panel";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Compose {
    pub project: String,
    pub files: Vec<String>,
    /// The files with values for the compose file, when they were named by hand.
    #[serde(default)]
    pub values: Vec<String>,
    pub folder: String,
    pub service: String,
    pub container: String,
    /// The image as the compose file calls it, and the one that name stood for.
    pub image: String,
    pub id: String,
}

fn labelled(labels: &BTreeMap<String, String>, name: &str) -> String {
    labels.get(&format!("com.docker.compose.{name}")).cloned().unwrap_or_default()
}

fn split(list: &str) -> Vec<String> {
    list.split(',').map(str::trim).filter(|f| !f.is_empty()).map(str::to_string).collect()
}

impl Compose {
    /// The compose project of a container, or why byp cannot move it.
    pub fn of(container: &str) -> Result<Self, String> {
        let ask = r#"{"labels": {{json .Config.Labels}}, "image": {{json .Config.Image}}, "id": {{json .Image}}}"#;
        let got = docker().args(["inspect", "--type", "container", "--format", ask, container]).output().map_err(|e| format!("Docker does not answer: {e}."))?;
        #[derive(Deserialize)]
        struct About {
            labels: Option<BTreeMap<String, String>>,
            image: String,
            id: String,
        }
        let about: About = serde_json::from_slice(&got.stdout).map_err(|_| format!("Docker says nothing about the container {}.", plain(container)))?;
        let labels = about.labels.unwrap_or_default();
        let one = Compose {
            project: labelled(&labels, "project"),
            files: split(&labelled(&labels, "project.config_files")),
            values: split(&labelled(&labels, "project.environment_file")),
            folder: labelled(&labels, "project.working_dir"),
            service: labelled(&labels, "service"),
            container: container.to_string(),
            image: about.image,
            id: about.id,
        };
        if one.project.is_empty() || one.service.is_empty() || one.files.is_empty() {
            return Err("the container was not started from a compose file. byp needs one, because a new version means a new container. Write the panel into a compose file first.".into());
        }
        if one.image.split(['@', ':']).next().is_none_or(|i| i != IMAGE) {
            return Err(format!("it runs the image {}. byp knows the way only for {IMAGE}.", plain(&one.image)));
        }
        if let Some(gone) = one.files.iter().chain(&one.values).find(|f| !Path::new(f).is_file()) {
            return Err(format!("its compose file {} is not here. Run byp on the machine and with the user the panel was started with.", plain(gone)));
        }
        docker().args(["compose", "version"]).stdout(Stdio::null()).stderr(Stdio::null()).status().ok().filter(std::process::ExitStatus::success).ok_or("the command docker compose is missing on this machine.")?;
        Ok(one)
    }

    /// `docker compose` for this project, with `more` as a further file.
    pub fn run(&self, more: Option<&str>, args: &[&str]) -> Result<String, String> {
        let mut all = vec!["compose", "-p", &self.project, "--project-directory", &self.folder];
        self.values.iter().for_each(|f| all.extend(["--env-file", f]));
        self.files.iter().map(String::as_str).chain(more).for_each(|f| all.extend(["-f", f]));
        all.extend(args);
        say("docker", &all)
    }

    /// The file that names the image, and its text.
    pub fn place(&self) -> Result<(String, String), String> {
        for file in &self.files {
            let text = std::fs::read_to_string(file).map_err(|e| format!("{} cannot be read: {e}.", plain(file)))?;
            if image(&text, &self.service).is_some_and(|i| i.starts_with(IMAGE)) {
                return Ok((file.clone(), text));
            }
        }
        Err(format!("the image of the panel is not written out in its compose file. Write it there as image: {IMAGE}:v1.15.3, with the version you have, and start the panel with it."))
    }
}

fn deep(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn empty(line: &str) -> bool {
    line.trim().is_empty() || line.trim_start().starts_with('#')
}

/// The lines of one service, as numbers from its name to the last line that belongs to it.
fn service(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let top = lines.iter().position(|l| l.trim_end() == "services:")?;
    let key = |l: &str| l.trim().split(" #").next().unwrap_or_default().trim().trim_end_matches(':').trim_matches(['"', '\'']).to_string();
    let first = lines.iter().skip(top + 1).find(|l| !empty(l)).map(|l| deep(l)).filter(|d| *d > 0)?;
    let inside = lines.iter().enumerate().skip(top + 1).take_while(|(_, l)| empty(l) || deep(l) > 0);
    let at = inside.clone().find(|(_, l)| !empty(l) && deep(l) == first && key(l) == name).map(|(n, _)| n)?;
    let end = inside.filter(|(n, l)| *n > at && !empty(l)).take_while(|(_, l)| deep(l) > first).map(|(n, _)| n).last()?;
    Some((at, end))
}

/// The line with a setting of the service itself, not one further in.
fn setting(lines: &[&str], (at, end): (usize, usize), name: &str) -> Option<usize> {
    let first = (at + 1..=end).find(|n| !empty(lines[*n])).map(|n| deep(lines[n]))?;
    (at + 1..=end).find(|n| deep(lines[*n]) == first && lines[*n].trim_start().strip_prefix(name).is_some_and(|r| r.starts_with(':')))
}

/// The image of a service, when it is written out.
pub fn image(text: &str, name: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let line = lines[setting(&lines, service(&lines, name)?, "image")?];
    let value = line.split_once(':')?.1.split(" #").next()?.trim().trim_matches(['"', '\'']);
    (!value.is_empty() && !value.contains('$') && !value.starts_with(['&', '*'])).then(|| value.to_string())
}

/// The file with another image for one service. Nothing else in it changes.
pub fn with_image(text: &str, name: &str, new: &str) -> Option<String> {
    let old = image(text, name)?;
    let lines: Vec<&str> = text.lines().collect();
    let at = setting(&lines, service(&lines, name)?, "image")?;
    Some(changed(text, |n, line| if n == at { line.replacen(&old, new, 1) } else { line.to_string() }))
}

/// The file with more folders for one service, written like those that are there. Nothing when it has no such list.
pub fn with_volumes(text: &str, name: &str, more: &[(String, String)]) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (at, end) = service(&lines, name)?;
    let list = setting(&lines, (at, end), "volumes")?;
    let first = (list + 1..=end).find(|n| !empty(lines[*n])).filter(|n| lines[*n].trim_start().starts_with("- "))?;
    let far = deep(lines[first]);
    let last = (first..=end).take_while(|n| empty(lines[*n]) || deep(lines[*n]) > far || lines[*n][far..].starts_with("- ")).filter(|n| !empty(lines[*n])).last()?;
    let new: String = more.iter().map(|(from, to)| format!("\n{}- \"{from}:{to}\"", " ".repeat(far))).collect();
    Some(changed(text, |n, line| if n == last { format!("{line}{new}") } else { line.to_string() }))
}

fn changed(text: &str, line: impl Fn(usize, &str) -> String) -> String {
    let mut out: String = text.lines().enumerate().map(|(n, l)| line(n, l) + "\n").collect();
    if !text.ends_with('\n') {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "x-common:\n  panel:\n    image: not-this\nservices:\n  database:\n    image: mariadb:11\n    volumes:\n      - \"/srv/db:/var/lib/mysql\"\n  # the panel\n  panel:\n    image: ghcr.io/pterodactyl/panel:latest # newest\n    volumes:\n      - \"/srv/p/var/:/app/var/\"\n      - \"/srv/p/logs/:/app/storage/logs\"\n    environment:\n      image: x\nnetworks:\n  default:\n    x: y\n";

    #[test]
    fn changes_the_image_of_the_panel_only() {
        assert_eq!(image(FILE, "panel"), Some("ghcr.io/pterodactyl/panel:latest".into()));
        let new = with_image(FILE, "panel", "ghcr.io/pterodactyl/panel:v2.0.0").unwrap();
        assert_eq!(new, FILE.replace("panel:latest # newest", "panel:v2.0.0 # newest"));
        assert_eq!(image(FILE, "cache"), None);
        assert_eq!(image("services:\n  panel:\n    image: \"ghcr.io/pterodactyl/panel:${TAG}\"\n", "panel"), None);
        assert_eq!(image("services:\n    panel:\n        image: 'a:1'", "panel"), Some("a:1".into()));
    }

    #[test]
    fn adds_folders_at_the_end_of_the_list() {
        let new = with_volumes(FILE, "panel", &[("/srv/p/extensions".into(), "/app/extensions".into())]).unwrap();
        assert_eq!(new, FILE.replace("/app/storage/logs\"\n", "/app/storage/logs\"\n      - \"/srv/p/extensions:/app/extensions\"\n"));
        let flat = "services:\n  panel:\n    image: x\n    volumes:\n    - a:/b\n    ports:\n    - 80:80\n";
        assert_eq!(with_volumes(flat, "panel", &[("c".into(), "/d".into())]).unwrap(), flat.replace("- a:/b\n", "- a:/b\n    - \"c:/d\"\n"));
        assert_eq!(with_volumes("services:\n  panel:\n    image: x\n", "panel", &[]), None);
    }
}
