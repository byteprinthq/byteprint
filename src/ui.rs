//! Everything the terminal shows.

use crate::print;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::io::{IsTerminal, Write};
use std::sync::mpsc::{Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

pub enum Dot {
    Good,
    Care,
    Bad,
    Off,
}

pub struct Ui {
    color: bool,
    json: bool,
    steps: Vec<Value>,
    busy: RefCell<Option<(Sender<()>, JoinHandle<()>)>>,
}

const PINK: &str = "255;122;168";
const RASPBERRY: &str = "224;25;95";
const BLUSH: &str = "255;196;218";
const MINT: &str = "85;220;200";
const APRICOT: &str = "243;185;107";
const CORAL: &str = "242;116;136";
const GREY: &str = "139;142;168";

impl Ui {
    pub fn new(json: bool, no_color: bool) -> Self {
        let color = !json && !no_color && std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal();
        Ui { color, json, steps: Vec::new(), busy: RefCell::new(None) }
    }

    fn paint(&self, rgb: &str, text: &str) -> String {
        if self.color { format!("\x1b[38;2;{rgb}m{text}\x1b[0m") } else { text.to_string() }
    }

    pub fn bold(&self, text: &str) -> String {
        if self.color { format!("\x1b[1m{text}\x1b[0m") } else { text.to_string() }
    }

    pub fn soft(&self, text: &str) -> String {
        self.paint(GREY, text)
    }

    pub fn cmd(&self, text: &str) -> String {
        self.paint(PINK, text)
    }

    /// Shows that something is going on until the next line is written.
    pub fn busy(&self, text: &str) {
        crate::still::doing(text);
        self.quiet();
        if self.json || !self.color {
            return;
        }
        let (stop, stopped) = channel();
        let text = self.soft(text);
        let worker = std::thread::spawn(move || {
            // Three squares, then the last piece drops into place.
            for sign in ["▖ ", "▄ ", "▙ ", "▙▘", "█ ", "█ "].iter().cycle() {
                print!("\r\x1b[2K\x1b[38;2;{RASPBERRY}m{sign}\x1b[0m{text}");
                let _ = std::io::stdout().flush();
                if stopped.recv_timeout(Duration::from_millis(130)) != Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                    break;
                }
            }
            print!("\r\x1b[2K");
            let _ = std::io::stdout().flush();
        });
        *self.busy.borrow_mut() = Some((stop, worker));
    }

    pub fn quiet(&self) {
        if let Some((stop, worker)) = self.busy.borrow_mut().take() {
            drop(stop);
            let _ = worker.join();
        }
    }

    pub fn line(&self, text: &str) {
        self.quiet();
        if !self.json {
            // A closed pipe (`byp list | head`) is not an error worth a crash.
            let _ = writeln!(std::io::stdout(), "{text}");
        }
    }

    pub fn dot(&self, dot: &Dot) -> String {
        match dot {
            Dot::Good => self.paint(MINT, "●"),
            Dot::Care => self.paint(APRICOT, "●"),
            Dot::Bad => self.paint(CORAL, "●"),
            Dot::Off => self.paint(GREY, "●"),
        }
    }

    pub fn step(&mut self, dot: Dot, label: &str, value: &str) {
        crate::still::doing(&format!("What comes after \"{label}\""));
        self.line(&format!("{} {} {value}", self.dot(&dot), self.soft(&format!("{label:<10}"))));
        let state = match dot {
            Dot::Good => "ok",
            Dot::Care => "care",
            Dot::Bad => "problem",
            Dot::Off => "off",
        };
        self.steps.push(json!({"step": label, "state": state, "text": value}));
    }

    /// How many steps so far somebody should look at.
    pub fn cares(&self) -> usize {
        self.steps.iter().filter(|s| s["state"] == "care").count()
    }

    /// A strip of colours; their values where colours cannot be shown.
    pub fn swatch(&self, colours: &[[f64; 3]]) -> String {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let bytes = colours.iter().map(|c| c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        if self.color {
            bytes.map(|[r, g, b]| self.paint(&format!("{r};{g};{b}"), "███")).collect()
        } else {
            bytes.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}")).collect::<Vec<_>>().join(" ")
        }
    }

    /// The print on the left, a few lines on the right.
    pub fn card(&self, content: &str, lines: &[String]) {
        let grid = print::grid(content);
        for (y, row) in grid.iter().enumerate() {
            let mut art = String::new();
            for cell in row {
                art += &match cell {
                    0 => "  ".to_string(),
                    1 => self.paint(MINT, "██"),
                    _ => self.paint(BLUSH, if self.color { "██" } else { "▓▓" }),
                };
            }
            let text = y.checked_sub(1).and_then(|n| lines.get(n)).map_or("", String::as_str);
            self.line(format!("{art}   {text}").trim_end());
        }
        self.line("");
    }

    pub fn logo(&self, lines: &[String]) {
        let r = |s: &str| self.paint(RASPBERRY, s);
        let b = |s: &str| self.paint(BLUSH, s);
        let art = [
            format!("{}{}", " ".repeat(7), b("█████")),
            format!("{}  {}", r("▄▄▄▄▄"), b("█████")),
            format!("{}  {}", r("█████"), b("▀▀▀▀▀")),
            format!("{}       ", r("▀▀▀▀▀")),
            format!("{} {} ", r("█████"), r("█████")),
            format!("{} {} ", r("█████"), r("█████")),
        ];
        for n in 0..art.len().max(lines.len()) {
            let left = art.get(n).cloned().unwrap_or_else(|| " ".repeat(12));
            self.line(format!("{left}   {}", lines.get(n).map_or("", String::as_str)).trim_end());
        }
    }

    /// Whether somebody is there to answer.
    pub fn can_ask(&self) -> bool {
        !self.json && std::io::stdin().is_terminal()
    }

    /// A yes or no question. Without a terminal the answer is no.
    pub fn ask(&self, question: &str) -> bool {
        self.quiet();
        if !self.can_ask() {
            return false;
        }
        print!("{question} {} ", self.soft("[y/N]"));
        let _ = std::io::stdout().flush();
        let mut answer = String::new();
        crate::still::asking();
        let read = std::io::stdin().read_line(&mut answer);
        crate::still::moved();
        read.is_ok() && matches!(answer.trim().to_lowercase().as_str(), "y" | "yes")
    }

    pub fn finish(&mut self, command: &str, result: &Result<Value, String>) {
        self.quiet();
        if self.json {
            let mut out = json!({"command": command, "ok": result.is_ok(), "steps": self.steps});
            match result {
                Ok(data) => out["data"] = data.clone(),
                Err(error) => out["error"] = json!(error),
            }
            println!("{out}");
        } else if let Err(error) = result {
            eprintln!("{} {error}", self.dot(&Dot::Bad));
        }
    }
}
