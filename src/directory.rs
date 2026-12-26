//! The list of extensions that can be installed by name: one JSON file and the packages it points to.

use crate::package::{hex, plain, valid_id};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::time::{Duration, Instant};

/// The most a list and a package may weigh.
pub const MAX_LIST: u64 = 5 << 20;
const MAX_PACKAGE: u64 = 50 << 20;

#[derive(Debug, Deserialize)]
pub struct Directory {
    pub format: u32,
    pub extensions: Vec<Entry>,
    #[serde(default)]
    pub kits: Vec<Kit>,
    #[serde(skip)]
    base: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Kit {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    /// The panel versions it works with, as in extension.json.
    #[serde(default)]
    pub panel: Option<String>,
    pub version: String,
    /// A full address, or a file next to the list.
    pub file: String,
    pub sha256: String,
    // From here on everything only informs. A mistake in it leaves it out and never stops the list.
    #[serde(default, deserialize_with = "words")]
    pub author: Option<String>,
    #[serde(default, deserialize_with = "words")]
    pub website: Option<String>,
    #[serde(default, deserialize_with = "words")]
    pub source: Option<String>,
    #[serde(default, deserialize_with = "words")]
    pub license: Option<String>,
    #[serde(default, deserialize_with = "several")]
    pub keywords: Vec<String>,
    /// A picture next to the list, or an https address.
    #[serde(default, deserialize_with = "words")]
    pub icon: Option<String>,
    /// The day this version came out, such as 2026-12-22.
    #[serde(default, deserialize_with = "words")]
    pub date: Option<String>,
    /// What is new in this version. May have several lines.
    #[serde(default, deserialize_with = "words")]
    pub notes: Option<String>,
    /// Why nobody should have this version any more.
    #[serde(default, deserialize_with = "reason")]
    pub withdrawn: Option<String>,
}

impl Entry {
    /// Whether its file belongs to a release of that project on GitHub: owner and name, not only the beginning of them.
    pub fn is_from(&self, project: &str) -> bool {
        self.file.starts_with("https://github.com/") && crate::github::Place::new(&self.file).is_ok_and(|place| place.is_file_of(project))
    }

    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.id)
    }

    pub fn is_theme(&self) -> bool {
        self.kind.as_deref() == Some("theme")
    }

    /// Everything in here is shown in a terminal at some point.
    fn clean(&mut self, base: &str) {
        self.version = plain(&self.version);
        for text in [&mut self.name, &mut self.description, &mut self.panel, &mut self.author, &mut self.license, &mut self.withdrawn] {
            *text = text.take().map(|t| short(&plain(&t), 300));
        }
        // The reason stands inside sentences that bring their own full stop.
        self.withdrawn = self.withdrawn.take().map(|t| t.trim_end_matches('.').to_string());
        self.kind = self.kind.take().map(|t| plain(&t));
        self.website = self.website.take().and_then(|t| link(&t));
        self.source = self.source.take().and_then(|t| link(&t));
        self.icon = self.icon.take().and_then(|t| if beside(&t) { Some(format!("{base}{t}")) } else { link(&t).filter(|t| t.starts_with("https://")) });
        self.date = self.date.take().filter(|t| is_date(t));
        self.notes = self.notes.take().map(|t| lines(&t)).filter(|t| !t.is_empty());
        self.keywords.truncate(20);
        for word in &mut self.keywords {
            *word = short(plain(word).trim(), 40);
        }
        self.keywords.retain(|w| !w.is_empty());
    }
}

fn words<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    })
}

fn several<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::Array(all) => all.into_iter().filter_map(|v| v.as_str().map(str::to_string)).collect(),
        Value::String(text) => text.split(',').map(str::to_string).collect(),
        _ => Vec::new(),
    })
}

/// Here a mistake counts as withdrawn: it was written to stop people from installing it.
fn reason<'de, D: Deserializer<'de>>(from: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(from)? {
        Value::Null | Value::Bool(false) => None,
        Value::String(text) if !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => Some("no reason given".into()),
    })
}

fn short(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.to_string() } else { text.chars().take(most - 1).collect::<String>() + "…" }
}

/// Text with several lines, each safe to show, and never more than a screen of it.
pub fn lines(text: &str) -> String {
    const MOST: usize = 40;
    let text = text.replace("\r\n", "\n");
    let all: Vec<String> = text.trim().lines().map(|l| short(plain(l).trim_end(), 300)).collect();
    if all.len() <= MOST { all.join("\n") } else { all[..MOST - 1].join("\n") + "\n…" }
}

/// An address that is safe to show: http or https, nothing hidden in it, and no name in front of the real host.
pub fn link(text: &str) -> Option<String> {
    let rest = text.strip_prefix("https://").or_else(|| text.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let good = !host.is_empty() && !host.contains(['@', '\\']) && text.len() <= 300 && text.chars().all(|c| c.is_ascii_graphic() && !"<>\"'`\\".contains(c));
    good.then(|| text.to_string())
}

/// The name of a file next to the list, which cannot lead anywhere else.
pub fn beside(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.len() <= 200 && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-+".contains(c))
}

pub fn is_date(text: &str) -> bool {
    text.len() == 10 && text.bytes().enumerate().all(|(n, b)| if n == 4 || n == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn is_web(place: &str) -> bool {
    place.starts_with("https://") || is_here(place)
}

/// Plain http is fine when it never leaves this machine.
pub fn is_here(place: &str) -> bool {
    place.strip_prefix("http://").and_then(|p| p.split('/').next()).is_some_and(|host| {
        let (name, port) = host.split_once(':').unwrap_or((host, "80"));
        matches!(name, "127.0.0.1" | "localhost") && port.parse::<u16>().is_ok()
    })
}

/// The slowest a download may be: 150 kB in 30 seconds. A server that sends a few bytes now and then would hold byp, and with it the
/// lock on the panel, for days.
const WINDOW: Duration = Duration::from_secs(30);
const LEAST: u64 = 150 << 10;

/// Reads on as long as enough arrives in every stretch of time.
struct Steady<R> {
    from: R,
    window: Duration,
    least: u64,
    begun: Instant,
    got: u64,
}

impl<R: Read> Read for Steady<R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(into)?;
        crate::still::moved();
        self.got += n as u64;
        if n > 0 && self.begun.elapsed() >= self.window {
            if self.got < self.least {
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "the server sends too slowly"));
            }
            (self.begun, self.got) = (Instant::now(), 0);
        }
        Ok(n)
    }
}

pub fn read(place: &str, most: u64) -> Result<Vec<u8>, String> {
    if place.starts_with("http://") && !is_here(place) {
        return Err("The address must use https.".into());
    }
    let shown = plain(place);
    let mut bytes = Vec::new();
    if is_web(place) {
        // A server may send us on, but never to plain http. One on this machine has no reason to.
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(!is_here(place))
            .max_redirects(if is_here(place) { 0 } else { 5 })
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build().into();
        let answer = agent.get(place).call().map_err(|e| format!("{shown} could not be downloaded: {}.", plain(&e.to_string())))?;
        if !answer.status().is_success() {
            return Err(format!("{shown} could not be downloaded: the server answered {}.", answer.status().as_u16()));
        }
        let body = Steady { from: answer.into_body().into_reader(), window: WINDOW, least: LEAST, begun: Instant::now(), got: 0 };
        body.take(most + 1).read_to_end(&mut bytes).map_err(|e| format!("The download stopped: {}. Try again.", plain(&e.to_string())))?;
    } else {
        std::fs::File::open(place).and_then(|f| f.take(most + 1).read_to_end(&mut bytes)).map_err(|e| format!("{shown} cannot be read: {e}."))?;
    }
    if bytes.len() as u64 > most { Err(format!("{shown} is too large. The most is {} MB.", most >> 20)) } else { Ok(bytes) }
}

impl Directory {
    pub fn load(place: Option<&str>) -> Result<Self, String> {
        let place = place.ok_or("No extension list was chosen yet. The one of Byteprint: add --directory https://raw.githubusercontent.com/byteprinthq/list/main/list.json --remember. A file or a link to GitHub works without a list.")?;
        let cut = place.rfind(['/', '\\']).map_or(0, |n| n + 1);
        Self::parse(&read(place, MAX_LIST)?, &place[..cut])
    }

    /// `base` is where the files next to the list are.
    pub fn parse(bytes: &[u8], base: &str) -> Result<Self, String> {
        if crate::package::is_later(bytes) {
            return Err("The extension list was made for a newer byp. Yours is brought up to date with: byp self-update".into());
        }
        let mut list: Directory = serde_json::from_slice(bytes).map_err(|e| format!("The extension list cannot be read: {}.", plain(&e.to_string())))?;
        if list.format != 1 {
            return Err("This is not an extension list byp knows.".into());
        }
        // No panel can have an extension with such a name.
        list.extensions.retain(|e| valid_id(&e.id));
        list.extensions.iter_mut().for_each(|e| e.clean(base));
        // Listed twice and withdrawn once is withdrawn.
        let key = |e: &Entry| (e.id.clone(), number(bare(&e.version)).map_or_else(|| bare(&e.version).to_string(), |v| v.to_string()));
        let gone: BTreeMap<_, _> = list.extensions.iter().filter_map(|e| Some((key(e), e.withdrawn.clone()?))).collect();
        for e in list.extensions.iter_mut().filter(|e| e.withdrawn.is_none()) {
            e.withdrawn = gone.get(&key(e)).cloned();
        }
        for k in &mut list.kits {
            (k.id, k.name, k.description) = (plain(&k.id), plain(&k.name), plain(&k.description));
            k.extensions.iter_mut().for_each(|e| *e = plain(e));
        }
        list.base = base.to_string();
        Ok(list)
    }

    /// Takes over what another list says about these extensions, in place of this one's word. Only what was withdrawn stays:
    /// a warning counts, wherever the version comes from.
    pub fn prefer(&mut self, mut other: Directory, ids: &[String]) {
        for e in &mut other.extensions {
            e.withdrawn = self.withdrawn(&e.id, &e.version).map(str::to_string).or(e.withdrawn.take());
        }
        self.extensions.retain(|e| e.withdrawn.is_some() || !(ids.contains(&e.id) || other.extensions.iter().any(|o| o.id == e.id)));
        self.extensions.extend(other.extensions);
    }

    /// The newest listed version that was not withdrawn.
    pub fn get(&self, id: &str) -> Option<&Entry> {
        self.extensions.iter().filter(|e| e.id == id && e.withdrawn.is_none()).reduce(newest)
    }

    /// The same for somebody who asked for it by name, with the reason when there is none.
    pub fn need(&self, id: &str) -> Result<&Entry, String> {
        self.get(id).ok_or_else(|| match self.versions(id).first() {
            Some(e) => format!("{id} was withdrawn from the extension list: {}. Nothing was changed.", e.withdrawn.as_deref().unwrap_or_default()),
            None => format!("{} is not in the extension list. See what is there with byp search.", plain(id)),
        })
    }

    /// Why this version should not be used, if the list says so. What follows a + does not make another version of it.
    pub fn withdrawn(&self, id: &str, version: &str) -> Option<&str> {
        self.extensions.iter().filter(|e| e.id == id && same(bare(&e.version), bare(version))).find_map(|e| e.withdrawn.as_deref())
    }

    /// Every listed version of one extension, the newest first.
    pub fn versions(&self, id: &str) -> Vec<&Entry> {
        let mut all: Vec<&Entry> = self.extensions.iter().filter(|e| e.id == id).collect();
        all.sort_by(|a, b| order(&b.version, &a.version));
        all
    }

    /// The versions with notes somebody gets who goes from one version to another, the newest first.
    pub fn news(&self, id: &str, from: &str, to: &str) -> Vec<&Entry> {
        self.versions(id).into_iter().filter(|e| e.notes.is_some() && newer(&e.version, from) && !newer(&e.version, to) && e.withdrawn.is_none()).collect()
    }

    /// Every extension once, newest version, by name.
    pub fn newest(&self) -> Vec<&Entry> {
        let mut all: BTreeMap<&str, &Entry> = BTreeMap::new();
        for e in self.extensions.iter().filter(|e| e.withdrawn.is_none()) {
            all.entry(&e.id).and_modify(|old| *old = newest(old, e)).or_insert(e);
        }
        all.into_values().collect()
    }

    /// Whether the list itself has this extension from that project on GitHub.
    pub fn offers(&self, id: &str, project: &str) -> bool {
        self.get(id).is_some_and(|e| e.is_from(project))
    }

    /// What the list has for somebody with that version. An older one is never an update.
    pub fn after(&self, id: &str, version: &str) -> Option<&Entry> {
        self.get(id).filter(|e| newer(&e.version, version))
    }

    /// Every theme once.
    pub fn themes(&self) -> Vec<&Entry> {
        self.newest().into_iter().filter(|e| e.is_theme()).collect()
    }

    pub fn fetch(&self, entry: &Entry) -> Result<Vec<u8>, String> {
        // A list from the internet has no business asking programs on this machine.
        let place = if entry.file.starts_with("https://") || is_here(&entry.file) && !self.base.starts_with("https://") {
            entry.file.clone()
        } else if entry.file.contains(['/', '\\', ':']) || entry.file.starts_with('.') {
            return Err("The extension list points to a file it may not use.".into());
        } else {
            format!("{}{}", self.base, entry.file)
        };
        let bytes = read(&place, MAX_PACKAGE)?;
        if hex(&Sha256::digest(&bytes)) != entry.sha256.to_lowercase() {
            return Err(format!("The file for {} is not the listed one. Nothing was installed.", entry.id));
        }
        Ok(bytes)
    }
}

fn newest<'a>(a: &'a Entry, b: &'a Entry) -> &'a Entry {
    if newer(&b.version, &a.version) { b } else { a }
}

fn number(version: &str) -> Option<semver::Version> {
    let v = version.trim_start_matches('v');
    let (core, tail) = v.find(['-', '+']).map_or((v, ""), |n| v.split_at(n));
    let core = core.to_string() + &".0".repeat(2usize.saturating_sub(core.matches('.').count()));
    semver::Version::parse(&(core + tail)).ok()
}

pub fn newer(a: &str, b: &str) -> bool {
    matches!((number(a), number(b)), (Some(a), Some(b)) if a > b)
}

/// Without what a maker may write behind a +.
fn bare(version: &str) -> &str {
    version.split('+').next().unwrap_or_default()
}

/// 1.0 and 1.0.0 are the same version.
pub fn same(a: &str, b: &str) -> bool {
    a == b || matches!((number(a), number(b)), (Some(a), Some(b)) if a == b)
}

/// For sorting: versions that are no numbers come first.
pub fn order(a: &str, b: &str) -> std::cmp::Ordering {
    number(a).cmp(&number(b)).then_with(|| a.cmp(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &str) -> Directory {
        Directory::parse(format!(r#"{{"format":1,"extensions":[{entries}]}}"#).as_bytes(), "https://example.com/").unwrap()
    }

    fn entry(version: &str, more: &str) -> String {
        format!(r#"{{"id":"a","version":"{version}","file":"a.byp","sha256":"00"{more}}}"#)
    }

    #[test]
    fn only_the_very_same_project_is_the_same_place() {
        let from = |file: &str| list(&entry("1.0.0", "").replace("a.byp", file));
        let good = "https://github.com/byteprinthq/eggs/releases/download/v1.0.0/eggs-1.0.0.byp";
        assert!(from(good).offers("a", "byteprinthq/eggs") && from(good).offers("a", "Byteprinthq/Eggs"));
        for other in ["byteprinthq/eggs-x", "byteprinthq/egg", "byteprinthq-x/eggs", "x-byteprinthq/eggs", "byteprinthq/", "byteprinthq", ""] {
            assert!(!from(good).offers("a", other), "{other}");
        }
        for file in [
            "http://github.com/byteprinthq/eggs/releases/download/v1/e.byp", "https://github.com.evil.example/byteprinthq/eggs/releases/download/v1/e.byp",
            "https://evil.example/github.com/byteprinthq/eggs/releases/download/v1/e.byp", "https://x@evil.example/https://github.com/byteprinthq/eggs/releases/download/v1/e.byp",
            "https://github.com/byteprinthq/eggs-x/releases/download/v1/e.byp", "https://github.com/byteprinthq/eggs/../../evil/x/releases/download/v1/e.byp",
            "https://github.com/byteprinthq/eggs/releases/download/../../../../evil/x/e.byp", "https://github.com/byteprinthq/eggs/releases/download/%2e%2e/%2e%2e/e.byp",
            "https://github.com/byteprinthq/eggs/raw/main/e.byp", "https://github.com/byteprinthq/eggs", "eggs.byp",
        ] {
            assert!(!from(file).offers("a", "byteprinthq/eggs"), "{file}");
        }
    }

    #[test]
    fn an_older_list_brings_nobody_back() {
        let mine = list(&[entry("1.2.0", ""), entry("1.3.0", r#","withdrawn":"broken""#)].join(","));
        assert_eq!(mine.after("a", "1.1.0").unwrap().version, "1.2.0");
        assert!(["1.2.0", "1.2.1", "2.0.0"].iter().all(|have| mine.after("a", have).is_none()) && mine.after("b", "1.0.0").is_none());
    }

    #[test]
    fn a_withdrawn_version_stays_withdrawn_behind_a_plus() {
        let mine = list(&[entry("1.1.0", r#","withdrawn":"steals keys""#), entry("1.1.0+2", "")].join(","));
        for version in ["1.1.0", "1.1", "1.1.0+2", "1.1.0+zzz.9"] {
            assert_eq!(mine.withdrawn("a", version), Some("steals keys"), "{version}");
        }
        assert!(mine.get("a").is_none());
        let mut mine = list(&entry("1.1.0+1", r#","withdrawn":"steals keys""#));
        mine.prefer(list(&entry("1.1.0+7", "")), &["a".into()]);
        assert!(mine.get("a").is_none());
        assert!(mine.withdrawn("a", "1.1.1").is_none() && mine.withdrawn("a", "1.1.0-beta.1").is_none());
    }

    #[test]
    fn a_download_that_drips_is_given_up() {
        struct Drip(u32, usize);
        impl Read for Drip {
            fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(Duration::from_millis(10));
                self.0 -= u32::from(self.0 > 0);
                Ok(if self.0 == 0 { 0 } else { self.1.min(into.len()) })
            }
        }
        let read = |bytes| Steady { from: Drip(30, bytes), window: Duration::from_millis(80), least: 500, begun: Instant::now(), got: 0 }.read_to_end(&mut Vec::new());
        assert!(read(1).unwrap_err().to_string().contains("too slowly"));
        assert!(read(1000).unwrap() > 10_000);
        // A small file is there before the first look at the speed.
        assert_eq!(Steady { from: &b"ab"[..], window: Duration::from_secs(9), least: 500, begun: Instant::now(), got: 0 }.read_to_end(&mut Vec::new()).unwrap(), 2);
    }

    #[test]
    fn old_lists_still_work() {
        let list = list(&entry("1.0.0", ""));
        let e = list.get("a").unwrap();
        assert!(e.withdrawn.is_none() && e.notes.is_none() && e.keywords.is_empty() && !e.is_theme());
    }

    #[test]
    fn a_mistake_in_a_new_field_only_loses_that_field() {
        let list = list(&entry("1.0.0", r#","author":{"name":"x"},"keywords":7,"notes":[1],"date":"soon","license":null"#));
        let e = list.get("a").unwrap();
        assert!(e.author.is_none() && e.keywords.is_empty() && e.notes.is_none() && e.date.is_none() && e.license.is_none());
    }

    #[test]
    fn a_warning_counts_wherever_the_version_comes_from() {
        let mut mine = list(&[entry("1.0.0", ""), entry("1.1.0", r#","withdrawn":"loses data""#), entry("1.3.0", "")].join(","));
        let theirs = list(&entry("1.1", ""));
        mine.prefer(theirs, &["a".into()]);
        assert!(mine.get("a").is_none(), "neither the withdrawn one nor the one of the list");
        assert_eq!(mine.withdrawn("a", "1.1.0"), Some("loses data"));
        // GitHub did not answer: the list does not take its place.
        let mut mine = list(&[entry("1.1.0", r#","withdrawn":"loses data""#), entry("1.3.0", "")].join(","));
        mine.prefer(list(""), &["a".into()]);
        assert!(mine.get("a").is_none() && mine.withdrawn("a", "1.1.0").is_some());
    }

    #[test]
    fn a_withdrawn_version_is_never_the_newest() {
        let two = [entry("1.0.0", ""), entry("1.1", r#","withdrawn":"loses data","notes":"x""#), entry("1.1.0", "")].join(",");
        let two = list(&two);
        assert_eq!(two.get("a").unwrap().version, "1.0.0");
        assert_eq!(two.withdrawn("a", "1.1.0"), Some("loses data"));
        assert!(two.news("a", "1.0.0", "1.1.0").is_empty());
        for mistake in ["true", "\"\"", "{}"] {
            let one = list(&entry("1.0.0", &format!(r#","withdrawn":{mistake}"#)));
            assert!(one.get("a").is_none() && one.newest().is_empty(), "{mistake}");
            assert!(one.need("a").unwrap_err().contains("no reason given"));
        }
        assert!(list(&entry("1.0.0", r#","withdrawn":false"#)).get("a").is_some());
    }

    #[test]
    fn news_covers_every_version_on_the_way() {
        let all = ["1.0.0", "1.1.0", "1.2.0", "2.0.0"].map(|v| entry(v, &format!(r#","notes":"{v}""#))).join(",");
        let list = list(&all);
        let news: Vec<_> = list.news("a", "1.0.0", "1.2.0").iter().map(|e| e.version.clone()).collect();
        assert_eq!(news, ["1.2.0", "1.1.0"]);
    }

    #[test]
    fn shows_nothing_hidden() {
        let list = list(&(entry("1.0.0", r#","author":"A\u001b[31mnn\u202e","notes":"one\u001b]0;x\u0007\r\ntwo","keywords":["a\u001bb"," "],"website":"javascript:alert(1)","source":"https://example.com/x","icon":"../x.png""#)
            + r#",{"id":"../x\u001b","version":"1","file":"x","sha256":"0"}"#));
        assert_eq!(list.extensions.len(), 1);
        let e = &list.extensions[0];
        assert_eq!(e.author.as_deref(), Some("Ann"));
        assert_eq!(e.notes.as_deref(), Some("one ]0;x\ntwo"));
        assert_eq!(e.keywords, ["a b"]);
        assert!(e.website.is_none() && e.icon.is_none() && e.source.is_some());
    }

    #[test]
    fn only_real_links() {
        assert!(link("https://example.com/a?b=c#d").is_some() && link("http://example.com").is_some());
        for bad in ["javascript:alert(1)", "data:text/html,x", "https://", "https://example.com@evil.test/", "https://a b", "https://exa\u{202e}mple.com", "file:///etc/passwd", "//example.com", "https://example.com/\u{1b}[0m"] {
            assert!(link(bad).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn a_list_only_reaches_files_it_may_use() {
        for bad in ["../a.byp", "..", "/etc/passwd", "C:\\\\x", "file:///x", "http://example.com/a.byp", "http://127.0.0.1:9/a.byp"] {
            let list = list(&entry("1.0.0", "").replace("a.byp", bad));
            assert!(list.fetch(&list.extensions[0]).unwrap_err().contains("may not use"), "{bad}");
        }
    }

    #[test]
    fn plain_http_only_on_this_machine() {
        assert!(is_here("http://127.0.0.1:9000/list.json") && is_here("http://localhost/x"));
        for bad in ["http://example.test/", "http://localhost.example.test/", "http://127.0.0.1:80@example.test/", "http://127.0.0.1@example.test/"] {
            assert!(!is_here(bad), "{bad}");
        }
    }

    #[test]
    fn compares_versions() {
        assert!(newer("1.10.0", "1.9.0") && newer("v2", "1.9.9") && newer("1.0.0", "1.0.0-beta.2"));
        assert!(!newer("1.0", "1.0.0") && !newer("dev", "1.0.0"));
        assert!(same("1.0", "1.0.0") && same("dev", "dev") && !same("dev", "other"));
    }
}
