//! Extensions straight from their project on GitHub: the .byp file of a release.

use crate::directory::{Directory, is_here, newer, read};
use crate::package::{plain, valid_id};
use crate::store::Origin;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAX_ANSWER: u64 = 5 << 20;

/// What somebody pasted: a project, one release of it, or one file of a release.
#[derive(Debug, PartialEq)]
pub struct Place {
    pub project: String,
    tag: Option<String>,
    file: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    digest: Option<String>,
}

/// One package of a release.
pub struct Found {
    pub version: String,
    file: String,
    sha256: String,
    notes: Option<String>,
    date: Option<String>,
}

fn word(text: &str) -> bool {
    !text.is_empty() && text.len() <= 100 && !text.starts_with('.') && text.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
}

/// The version in a tag: v1.2.0, 1.2.0, roost-v1.2.0 or release/1.2.0.
fn version(tag: &str) -> String {
    let starts = tag.char_indices().filter(|(n, c)| c.is_ascii_digit() && !tag[..*n].ends_with(|b: char| b.is_ascii_digit() || b == '.'));
    let found: Vec<&str> = starts.map(|(n, _)| &tag[n..]).filter(|rest| newer(rest, "0.0.0-0")).collect();
    // In mc2-1.0.0 the first number belongs to the name, so the one with the most parts counts.
    let parts = |v: &str| v.split(['-', '+']).next().unwrap_or_default().matches('.').count();
    let most = found.iter().map(|v| parts(v)).max();
    found.into_iter().find(|v| Some(parts(v)) == most).unwrap_or_else(|| tag.trim_start_matches('v')).to_string()
}

/// What is new, out of the page of a release: the part under "What is in" or "What is new", or else everything without its pictures.
fn news(page: &str) -> String {
    let title = |l: &str| l.trim_start_matches('#').trim().to_lowercase();
    let mut lines = page.lines().map(str::trim_end).skip_while(|l| !l.starts_with('#') || !["what is in", "what is new", "what's new"].iter().any(|t| title(l).starts_with(t)));
    let part: Vec<&str> = match lines.next() {
        Some(_) => lines.take_while(|l| !l.starts_with('#')).collect(),
        None => page.lines().map(str::trim_end).filter(|l| !l.trim_start().starts_with("![")).collect(),
    };
    part.join("\n").trim().to_string()
}

const UNCLEAR: &str = "GitHub gave an answer byp does not understand. Download the .byp file and install that.";

/// Where to ask. Tests put a pretended GitHub on this machine, nothing else is accepted for it.
fn base() -> (String, bool) {
    std::env::var("BYP_GITHUB").ok().filter(|base| is_here(base)).map_or(("https://api.github.com".into(), false), |base| (base, true))
}

fn ask(address: &str, missing: &str) -> Result<Vec<u8>, String> {
    read(address, MAX_ANSWER).map_err(|why| {
        if why.contains("404") {
            missing.into()
        } else if why.contains("403") || why.contains("429") {
            "GitHub was asked too often from this address. What is in the list installs by its name without that question, such as byp install saves. Or try again in an hour.".into()
        } else {
            why
        }
    })
}

/// A browser writes some characters of a tag as %2F. Nothing when that hides something that is no plain character.
fn unescaped(path: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = path;
    while let Some((before, after)) = rest.split_once('%') {
        let c = u8::from_str_radix(after.get(..2)?, 16).ok().map(char::from).filter(char::is_ascii_graphic)?;
        out.push_str(before);
        out.push(c);
        rest = &after[2..];
    }
    Some(out + rest)
}

/// Is this a link to GitHub at all?
pub fn is(what: &str) -> bool {
    let what = what.strip_prefix("https://").or_else(|| what.strip_prefix("http://")).unwrap_or(what);
    what.starts_with("github.com/") || what.starts_with("www.github.com/")
}

impl Place {
    /// One file of one release of that project. GitHub does not tell big letters from small ones in a name.
    pub fn is_file_of(&self, project: &str) -> bool {
        self.tag.is_some() && self.file.is_some() && self.project.eq_ignore_ascii_case(project)
    }

    pub fn new(link: &str) -> Result<Self, String> {
        let wrong = || format!("{} is not a project on GitHub. It looks like https://github.com/name/project", plain(link));
        let path = link.split_once("github.com/").ok_or_else(wrong)?.1;
        let path = unescaped(path.split(['?', '#']).next().unwrap_or_default()).ok_or_else(wrong)?;
        let path = path.trim_end_matches('/');
        let parts: Vec<&str> = path.split('/').collect();
        let [owner, project, rest @ ..] = parts.as_slice() else { return Err(wrong()) };
        let project = project.strip_suffix(".git").unwrap_or(project);
        if !word(owner) || !word(project) || !rest.iter().all(|p| word(&p.replace('@', "-"))) {
            return Err(wrong());
        }
        // A tag may have slashes in it: release/1.2.0. In a download the file is always last.
        let (tag, file) = match rest {
            [] | ["releases"] | ["releases", "latest"] => (None, None),
            ["releases", "latest", "download", file] => (None, Some((*file).to_string())),
            ["releases", "tag", tag @ ..] if !tag.is_empty() => (Some(tag.join("/")), None),
            ["releases", "download", tag @ .., file] if !tag.is_empty() => (Some(tag.join("/")), Some((*file).to_string())),
            // Anything else may mean one version. The newest instead of it would be a surprise.
            _ => return Err(format!("byp does not know what {} stands for, so nothing was installed. Use the address of the project, of one release, or of a .byp file of a release.", plain(link))),
        };
        Ok(Place { project: format!("{owner}/{project}"), tag, file })
    }

    /// Which project that is right now: its number, and the name it has today.
    pub fn origin(&self) -> Result<Origin, String> {
        #[derive(Deserialize)]
        struct Project {
            id: u64,
            full_name: String,
        }
        let (base, _) = base();
        let answer = ask(&format!("{base}/repos/{}", self.project), &format!("There is no project {} on GitHub, or it is private.", self.project))?;
        let found: Project = serde_json::from_slice(&answer).map_err(|_| UNCLEAR.to_string())?;
        let good = found.full_name.split_once('/').is_some_and(|(owner, name)| word(owner) && word(name));
        if good { Ok(Origin { project: found.full_name, number: Some(found.id) }) } else { Err(UNCLEAR.into()) }
    }

    /// `id` is known when it is installed already. Then a release with several extensions is no riddle.
    pub fn find(&self, id: Option<&str>) -> Result<Found, String> {
        let (base, pretended) = base();
        let which = self.tag.as_ref().map_or("latest".to_string(), |tag| format!("tags/{tag}"));
        let none = format!("{} has no finished release on GitHub{}, or it is private. Its maker has to publish one with a .byp file.", self.project, self.tag.as_ref().map_or(String::new(), |t| format!(" called {t}")));
        let answer = ask(&format!("{base}/repos/{}/releases/{which}", self.project), &none)?;
        let release: Release = serde_json::from_slice(&answer).map_err(|_| UNCLEAR.to_string())?;
        self.pick(release, id, pretended)
    }

    fn pick(&self, release: Release, id: Option<&str>, pretended: bool) -> Result<Found, String> {
        let tag = plain(&release.tag_name);
        let mut files: Vec<Asset> = release.assets.into_iter().filter(|a| self.file.as_ref().map_or(a.name.ends_with(".byp"), |f| *f == a.name)).collect();
        if let Some(id) = id.filter(|_| files.len() > 1) {
            let own = |a: &Asset| a.name.strip_prefix(id).is_some_and(|rest| rest == ".byp" || rest.strip_prefix('-').is_some_and(|r| r.trim_start_matches('v').starts_with(|c: char| c.is_ascii_digit())));
            if files.iter().filter(|a| own(a)).count() == 1 {
                files.retain(own);
            }
        }
        if files.len() > 1 {
            let names: Vec<String> = files.iter().map(|a| plain(&a.name)).collect();
            return Err(format!("Release {tag} of {} holds several extensions: {}. Copy the link of the one you want.", self.project, names.join(", ")));
        }
        let Some(asset) = files.pop() else {
            return Err(format!("Release {tag} of {} has no .byp file. Is it made for v2? An extension for v1 can be brought over with byp convert.", self.project));
        };
        if !pretended && !asset.browser_download_url.starts_with("https://github.com/") {
            return Err("GitHub named a file somewhere else. Nothing was installed.".into());
        }
        let sha256 = asset.digest.as_deref().and_then(|d| d.strip_prefix("sha256:")).ok_or("GitHub gave no checksum for this file. Download it and install it from there.")?;
        Ok(Found {
            version: version(&tag),
            file: asset.browser_download_url.clone(),
            sha256: sha256.to_string(),
            notes: release.body.map(|b| news(&b)).filter(|b| !b.is_empty()),
            date: release.published_at.and_then(|d| d.get(..10).map(str::to_string)),
        })
    }
}

impl Found {
    fn entry(&self, id: &str, project: &str) -> Value {
        json!({"id": id, "name": id, "version": self.version, "file": self.file, "sha256": self.sha256, "notes": self.notes, "date": self.date, "source": format!("https://github.com/{project}")})
    }

    pub fn download(&self) -> Result<Vec<u8>, String> {
        let list = Directory::parse(json!({"format": 1, "extensions": [self.entry("download", "x/x")]}).to_string().as_bytes(), "")?;
        list.fetch(list.need("download")?).map_err(|e| e.replace("The file for download is not the listed one", "The file is not the one GitHub names"))
    }
}

/// A list, which project each entry really comes from today, and what could not be asked with the reason.
type Newest = (Directory, BTreeMap<String, Origin>, Vec<(String, String)>);

/// The newest release of everything that came from GitHub, as an extension list.
pub fn newest<'a>(from: impl Iterator<Item = (&'a String, &'a Origin)>) -> Result<Newest, String> {
    type Answer = Result<(Origin, Found), String>;
    let asked: Vec<(String, Answer)> = std::thread::scope(|scope| {
        let all: Vec<_> = from
            .filter(|(id, _)| valid_id(id))
            .map(|(id, from)| (id, scope.spawn(move || {
                let place = Place::new(&format!("https://github.com/{}", from.project))?;
                Ok((place.origin()?, place.find(Some(id))?))
            })))
            .collect();
        all.into_iter().map(|(id, answer)| (id.clone(), answer.join().unwrap_or_else(|_| Err("no answer".into())))).collect()
    });
    let (mut entries, mut origins, mut silent) = (Vec::new(), BTreeMap::new(), Vec::new());
    for (id, answer) in asked {
        match answer {
            Ok((origin, found)) => {
                entries.push(found.entry(&id, &origin.project));
                origins.insert(id, origin);
            }
            Err(why) => silent.push((id, why)),
        }
    }
    Ok((Directory::parse(json!({"format": 1, "extensions": entries}).to_string().as_bytes(), "")?, origins, silent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_news_of_a_page() {
        let page = "Saves for games.\r\n\r\n![Saves](https://x/page.webp)\r\n\r\n## Install\r\n\r\n    byp install x\r\n\r\n## What is in 1.0.0\r\n\r\n- One\r\n- Two\r\n\r\n## More\r\n\r\n[All](x)\r\n";
        assert_eq!(news(page), "- One\n- Two");
        assert_eq!(news("![a](b)\nFixes a crash.\n# Thanks\nto all"), "Fixes a crash.\n# Thanks\nto all");
        assert_eq!(news("## What is new in 2\n"), "");
    }

    #[test]
    fn links() {
        let project = |link: &str| Place::new(link).map(|p| p.project).unwrap_or_default();
        for link in ["https://github.com/zrzur/roost", "github.com/zrzur/roost/", "https://github.com/zrzur/roost.git", "https://github.com/zrzur/roost?tab=readme#x", "https://github.com/zrzur/roost/releases", "https://github.com/zrzur/roost/releases/latest"] {
            assert!(is(link), "{link}");
            assert_eq!(project(link), "zrzur/roost");
        }
        assert!(!is("https://evil.test/github.com/a/b") && !is("roost") && !is("https://github.com.evil.test/a/b"));
        for bad in ["https://github.com/zrzur", "https://github.com/../roost", "https://github.com/a/b%2f..", "https://github.com/a/b/releases/tag/../../x", "https://github.com/a/b/releases/tag/%2e%2e/x", "https://github.com/a/b/releases/tag/%", "https://github.com/a/b/releases/tag",
            // Each of these may mean one version, so the newest is no answer to it.
            "https://github.com/a/b/tree/v1.0.0", "https://github.com/a/b/blob/main/b.byp", "https://github.com/a/b/raw/main/b.byp", "https://github.com/a/b/commit/abc", "https://github.com/a/b/releases/v1.0.0", "https://github.com/a/b/archive/refs/tags/v1.zip", "https://github.com/a/b/releases/download/b.byp"] {
            assert!(Place::new(bad).is_err(), "{bad}");
        }
        let one = Place::new("https://github.com/a/b/releases/download/v1.2.0/b-1.2.0.byp").unwrap();
        assert_eq!((one.tag.as_deref(), one.file.as_deref()), (Some("v1.2.0"), Some("b-1.2.0.byp")));
        for (link, tag, file) in [
            ("https://github.com/a/b/releases/tag/release/1.2.0", Some("release/1.2.0"), None),
            ("https://github.com/a/b/releases/tag/release%2F1.2.0", Some("release/1.2.0"), None),
            ("https://github.com/a/b/releases/tag/b%401.2.0", Some("b@1.2.0"), None),
            ("https://github.com/a/b/releases/download/release/1.2.0/b.byp", Some("release/1.2.0"), Some("b.byp")),
            ("https://github.com/a/b/releases/latest/download/b.byp", None, Some("b.byp")),
        ] {
            let place = Place::new(link).unwrap();
            assert_eq!((place.tag.as_deref(), place.file.as_deref()), (tag, file), "{link}");
        }
    }

    fn release(assets: &str) -> Release {
        serde_json::from_str(&format!(r#"{{"tag_name":"v1.2.0","body":" ","published_at":"2026-12-22T10:00:00Z","assets":[{assets}]}}"#)).unwrap()
    }

    #[test]
    fn versions_in_tags() {
        for (tag, want) in [("v1.2.0", "1.2.0"), ("1.2.0-beta.1", "1.2.0-beta.1"), ("roost-v1.2.0", "1.2.0"), ("release/1.2", "1.2"), ("mc2-1.0.0", "1.0.0"), ("latest", "latest")] {
            assert_eq!(version(tag), want, "{tag}");
        }
    }

    #[test]
    fn several_extensions_in_one_release() {
        let place = Place::new("github.com/a/b").unwrap();
        let asset = |name: &str| format!(r#"{{"name":"{name}","browser_download_url":"https://github.com/{name}","digest":"sha256:ab"}}"#);
        let all = || release(&["chat-1.2.0.byp", "chat-more-1.2.0.byp", "votes.byp"].map(asset).join(","));
        assert!(place.pick(all(), None, false).err().unwrap().contains("several"));
        for (id, file) in [("chat", "chat-1.2.0.byp"), ("chat-more", "chat-more-1.2.0.byp"), ("votes", "votes.byp")] {
            assert!(place.pick(all(), Some(id), false).unwrap().file.ends_with(file), "{id}");
        }
        assert!(place.pick(all(), Some("other"), false).is_err());
    }

    #[test]
    fn picking() {
        let place = Place::new("github.com/a/b").unwrap();
        let asset = |name: &str, host: &str| format!(r#"{{"name":"{name}","browser_download_url":"https://{host}/a/b/releases/download/v1.2.0/{name}","digest":"sha256:ab"}}"#);
        let good = place.pick(release(&format!("{},{}", asset("b.byp", "github.com"), asset("b.pteroext", "github.com"))), None, false).unwrap();
        assert_eq!((good.version.as_str(), good.sha256.as_str(), good.notes.is_none(), good.date.as_deref()), ("1.2.0", "ab", true, Some("2026-12-22")));
        let why = |assets: String| place.pick(release(&assets), None, false).err().unwrap();
        assert!(why(String::new()).contains("no .byp file"));
        assert!(why(format!("{},{}", asset("a.byp", "github.com"), asset("b.byp", "github.com"))).contains("a.byp, b.byp"));
        assert!(why(asset("b.byp", "evil.test")).contains("somewhere else"));
        assert!(why(r#"{"name":"b.byp","browser_download_url":"https://github.com/a/b/x","digest":null}"#.into()).contains("checksum"));
    }
}
