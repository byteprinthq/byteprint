//! Choosing with the arrow keys.

use crate::still;
use crate::ui::Ui;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};
use std::io::{IsTerminal, Write, stdin, stdout};

pub struct Row {
    pub dot: String,
    pub label: String,
    pub note: String,
}

impl Row {
    pub fn new(label: &str, note: &str) -> Self {
        Row { dot: String::new(), label: label.into(), note: note.into() }
    }
}

pub fn possible() -> bool {
    stdin().is_terminal() && stdout().is_terminal()
}

/// Gives the terminal back even when something goes wrong.
struct Raw;

impl Raw {
    fn on() -> Option<Self> {
        terminal::enable_raw_mode().ok()?;
        let _ = queue!(stdout(), cursor::Hide);
        Some(Raw)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = queue!(stdout(), cursor::Show);
        let _ = stdout().flush();
        let _ = terminal::disable_raw_mode();
    }
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most { text.to_string() } else { text.chars().take(most.saturating_sub(1)).collect::<String>() + "…" }
}

/// Returns the chosen row, or nothing after Escape, `q` or Ctrl C.
pub fn pick(ui: &Ui, title: &str, rows: &[Row], start: usize) -> Option<usize> {
    if rows.is_empty() || !possible() {
        return None;
    }
    still::asking();
    let _raw = Raw::on()?;
    let mut at = start.min(rows.len() - 1);
    let mut top = 0;
    let mut drawn = 0u16;
    let mut out = stdout();
    loop {
        let (wide, high) = terminal::size().map_or((80, 24), |(w, h)| (usize::from(w), usize::from(h)));
        let shown = rows.len().min(high.saturating_sub(4).max(1));
        top = top.min(at).max((at + 1).saturating_sub(shown));
        if drawn > 0 {
            let _ = queue!(out, cursor::MoveUp(drawn));
        }
        let _ = queue!(out, cursor::MoveToColumn(0), terminal::Clear(terminal::ClearType::FromCursorDown));
        let _ = write!(out, "{}\r\n", ui.bold(&shorten(title, wide - 1)));
        let label = rows.iter().map(|r| r.label.chars().count()).max().unwrap_or(0).min(wide / 2);
        for (n, row) in rows.iter().enumerate().skip(top).take(shown) {
            let text = format!("{:<label$}", shorten(&row.label, label));
            let text = if n == at { ui.cmd(&text) } else { text };
            let mark = if n == at { ui.cmd("❯") } else { " ".into() };
            let dot = if row.dot.is_empty() { String::new() } else { format!("{} ", row.dot) };
            let note = shorten(&row.note, wide.saturating_sub(label + 7));
            let _ = write!(out, "{mark} {dot}{text}  {}\r\n", ui.soft(&note));
        }
        let _ = write!(out, "{}", ui.soft(&shorten("↑ ↓ move   Enter choose   Esc back", wide - 1)));
        let _ = out.flush();
        drawn = u16::try_from(shown + 1).unwrap_or(u16::MAX);
        let Ok(Event::Key(key)) = event::read() else { continue };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        let chosen = match key.code {
            KeyCode::Up | KeyCode::Char('k') => {
                at = at.checked_sub(1).unwrap_or(rows.len() - 1);
                continue;
            }
            // Enter pressed before the menu was drawn arrives as Ctrl J.
            KeyCode::Char('j') if key.modifiers.contains(KeyModifiers::CONTROL) => Some(at),
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Tab => {
                at = (at + 1) % rows.len();
                continue;
            }
            KeyCode::Enter | KeyCode::Char(' ') => Some(at),
            KeyCode::Esc | KeyCode::Char('q') => None,
            KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => None,
            _ => continue,
        };
        let _ = queue!(out, cursor::MoveUp(drawn), cursor::MoveToColumn(0), terminal::Clear(terminal::ClearType::FromCursorDown));
        let _ = out.flush();
        still::moved();
        return chosen;
    }
}

/// One line of text; nothing when it is left empty.
pub fn ask(ui: &Ui, question: &str) -> Option<String> {
    if !possible() {
        return None;
    }
    print!("{} {} ", ui.bold(question), ui.cmd("❯"));
    let _ = stdout().flush();
    let mut answer = String::new();
    still::asking();
    let read = stdin().read_line(&mut answer);
    still::moved();
    read.ok()?;
    let answer = answer.trim().trim_matches(['"', '\'']).to_string();
    (!answer.is_empty()).then_some(answer)
}

pub fn wait(ui: &Ui) {
    if !possible() {
        return;
    }
    print!("\n{}", ui.soft("Press any key to go back."));
    let _ = stdout().flush();
    still::asking();
    let raw = Raw::on();
    while !matches!(event::read(), Ok(Event::Key(key)) if key.kind != KeyEventKind::Release) {}
    drop(raw);
    println!("\r{}\r", " ".repeat(26));
}
