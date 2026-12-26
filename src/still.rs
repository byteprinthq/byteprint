//! byp is never silent for long. When nothing has moved for a minute, no step and no byte, it says what it waits for and how long already.
use std::io::{IsTerminal, Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant};

/// Silent for this long, it is said; and again after each of the longer spans.
const FIRST: u64 = 60;
const AGAIN: u64 = 180;
/// A call that only reads or hands something over ends after this long without a byte.
const MOST: u64 = 600;

struct Now {
    /// What byp does. Nothing while it waits for the person at the keyboard.
    doing: Option<String>,
    /// How to go on after a crash, while byp keeps the panel closed.
    closed: Option<&'static str>,
}

static NOW: Mutex<Now> = Mutex::new(Now { doing: None, closed: None });
static MOVED: AtomicU64 = AtomicU64::new(0);
static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Seconds, or what a trial sets in their place.
fn span(seconds: u64) -> Duration {
    #[cfg(feature = "stops")]
    if let Some(minute) = std::env::var("BYP_MINUTE").ok().and_then(|m| m.parse::<u64>().ok()) {
        return Duration::from_secs(seconds * minute / 60);
    }
    Duration::from_secs(seconds)
}

pub fn most() -> Duration {
    span(MOST)
}

fn clock() -> u64 {
    static BEGUN: OnceLock<Instant> = OnceLock::new();
    u64::try_from(BEGUN.get_or_init(Instant::now).elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// A byte came or went, or somebody answered.
pub fn moved() {
    MOVED.store(clock(), Ordering::Relaxed);
    ASKING.store(false, Ordering::Relaxed);
}

/// The person at the keyboard is asked, and may take as long as they like.
pub fn asking() {
    ASKING.store(true, Ordering::Relaxed);
}

pub fn closed(after_a_crash: Option<&'static str>) {
    if let Ok(mut now) = NOW.lock() {
        now.closed = after_a_crash;
    }
}

pub fn doing(what: &str) {
    static WATCH: Once = Once::new();
    moved();
    if let Ok(mut now) = NOW.lock() {
        now.doing = Some(what.to_string());
    }
    WATCH.call_once(|| {
        std::thread::spawn(watch);
    });
}

fn watch() {
    let (mut seen, mut next) = (0, span(FIRST));
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let last = MOVED.load(Ordering::Relaxed);
        if last != seen || ASKING.load(Ordering::Relaxed) {
            (seen, next) = (last, span(FIRST));
        }
        let still = Duration::from_millis(clock().saturating_sub(last));
        if still < next || ASKING.load(Ordering::Relaxed) {
            continue;
        }
        next += span(AGAIN);
        let Ok(now) = NOW.lock() else { return };
        if let Some(doing) = &now.doing {
            say(&words(doing, still, now.closed));
        }
    }
}

fn words(doing: &str, still: Duration, closed: Option<&str>) -> String {
    let minutes = still.as_secs() / 60;
    let long = match minutes { 0 => format!("{} seconds", still.as_secs()), 1 => "a minute".into(), n => format!("{n} minutes") };
    let closed = closed.map(|how| format!(" The panel is closed meanwhile. Do not close this window. After a crash: {how}")).unwrap_or_default();
    format!("Still waiting. {}: nothing has moved for {long}.{closed}", doing.trim_end_matches('.'))
}

/// On a terminal it takes the place of the line that moves, which comes back below it.
fn say(text: &str) {
    if std::io::stdout().is_terminal() {
        let _ = std::io::stdout().write_all(format!("\r\x1b[2K{text}\n").as_bytes());
    } else {
        let _ = writeln!(std::io::stderr(), "{text}");
    }
}

/// Tells of every byte that is read through it.
pub struct Heard<'a, R> {
    pub from: R,
    pub at: &'a AtomicU64,
}

impl<R: Read> Read for Heard<'_, R> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let n = self.from.read(into)?;
        self.at.store(clock(), Ordering::Relaxed);
        MOVED.store(clock(), Ordering::Relaxed);
        Ok(n)
    }
}

/// How long nothing was heard.
pub fn silent(at: &AtomicU64) -> Duration {
    Duration::from_millis(clock().saturating_sub(at.load(Ordering::Relaxed)))
}

pub fn from_now() -> AtomicU64 {
    AtomicU64::new(clock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_it_waits_for_and_what_to_do() {
        assert_eq!(words("Copying the database", Duration::from_secs(61), None), "Still waiting. Copying the database: nothing has moved for a minute.");
        let closed = words("Moving the database", Duration::from_secs(245), Some("byp move back"));
        assert_eq!(closed, "Still waiting. Moving the database: nothing has moved for 4 minutes. The panel is closed meanwhile. Do not close this window. After a crash: byp move back");
    }
}
