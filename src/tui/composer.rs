//! Session-only drafts. Previewing a task cannot schedule a turn.
use super::{AGENTS, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::text::Span;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Edit,
    Preview,
    Handoff,
    Diff,
}

// Leave room for the prefix, cursor and a wide glyph at the 40-column minimum.
const MAX_CELLS: usize = 64;
const MAX_BYTES: usize = 256;

#[derive(Default)]
pub(super) struct Draft {
    pub title: String,
    pub recipient: usize,
    pub warning: Option<&'static str>,
}

impl Draft {
    pub fn sample_participants(&self) -> (&'static str, &'static str) {
        // Claude reviews for the team. When Claude writes, Gemini reviews.
        let peer = if self.recipient == 0 { 2 } else { 0 };
        (AGENTS[self.recipient].name, AGENTS[peer].name)
    }

    pub fn open(&mut self, agent: usize) {
        if self.title.is_empty() {
            self.recipient = agent;
        }
        self.warning = None;
    }

    pub fn handle(&mut self, mode: Mode, key: KeyEvent) -> Option<Mode> {
        use KeyCode::*;
        if key.kind == KeyEventKind::Release {
            return Some(mode);
        }
        if key.kind != KeyEventKind::Press && mode != Mode::Edit {
            return Some(mode);
        }
        match (mode, key.code) {
            (Mode::Handoff | Mode::Diff, Esc) => return Some(Mode::Preview),
            (Mode::Handoff, Tab | BackTab) => return Some(Mode::Diff),
            (Mode::Diff, Tab | BackTab) => return Some(Mode::Handoff),
            (Mode::Preview, Char('s')) if key.modifiers.is_empty() => return Some(Mode::Handoff),
            (Mode::Preview, Enter) => return Some(Mode::Edit),
            (_, Esc) if key.kind == KeyEventKind::Press => return None,
            (Mode::Edit, _) => {}
            _ => return Some(mode),
        }
        match key.code {
            Enter if key.kind == KeyEventKind::Press => {
                if self.title.trim().is_empty() || Span::raw(self.title.trim()).width() == 0 {
                    self.warning = Some("Type a task before previewing.");
                } else {
                    self.warning = None;
                    return Some(Mode::Preview);
                }
            }
            Tab if key.kind == KeyEventKind::Press => {
                self.recipient = (self.recipient + 1) % AGENTS.len();
            }
            Backspace => {
                if let Some((start, _)) = self.title.grapheme_indices(true).next_back() {
                    self.title.truncate(start);
                }
                self.warning = None;
            }
            Char('u') if key.modifiers == KeyModifiers::CONTROL => {
                self.title.clear();
                self.warning = None;
            }
            Char(c) if (key.modifiers - KeyModifiers::SHIFT).is_empty() => self.append(c),
            _ => {}
        }
        Some(mode)
    }

    fn append(&mut self, c: char) {
        if c.is_control()
            || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        {
            self.warning = Some("Use single-line text.");
            return;
        }
        self.title.push(c);
        let cells: usize = self
            .title
            .graphemes(true)
            .map(|g| Span::raw(g).width())
            .sum();
        if self.title.len() > MAX_BYTES || cells > MAX_CELLS {
            self.title.pop();
            self.warning = Some("Task too long. Shorten the text.");
        } else {
            self.warning = None;
        }
    }
}
