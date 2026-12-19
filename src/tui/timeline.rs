//! Inspect one immutable ledger snapshot. The viewer has no store or dispatcher.
use super::{Event, KeyCode, KeyEventKind, KeyModifiers};
use crate::saved::{initial_label, outcome, step_label};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin},
    style::{Style, Stylize},
    text::Line,
    widgets::Paragraph,
};
use zerocode::{
    ledger::{History, RunId},
    workflow::Event as Step,
};

pub(super) struct Timeline {
    id: RunId,
    history: History,
    selected: usize,
}

impl Timeline {
    pub(super) fn new(id: RunId, history: History) -> Self {
        let selected = history.events().len();
        Self {
            id,
            history,
            selected,
        }
    }

    pub(super) fn update(&mut self, event: Event) -> bool {
        let Event::Key(key) = event else { return true };
        if key.kind != KeyEventKind::Press {
            return true;
        }
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Up => self.selected = self.selected.saturating_sub(1),
            KeyCode::Down => self.selected = (self.selected + 1).min(self.history.events().len()),
            _ => {}
        }
        true
    }

    fn detail(&self) -> String {
        if self.history.state().is_none() {
            return "No recorded steps.".into();
        }
        if self.selected == 0 {
            return "Turn reserved. Usage unknown.".into();
        }
        match self.history.events()[self.selected - 1] {
            Step::Proposed(id) => format!("Proposed patch r{}", id.0),
            Step::TransferAllowed(id) => format!("Transfer for r{}", id.0),
            Step::Reported(id, _) => format!("Review of patch r{}", id.0),
            Step::ReplyReceived => "Reply text was not saved.".into(),
            Step::Cancel => "Cleanup remains unconfirmed.".into(),
        }
    }

    pub(super) fn render(&self, frame: &mut Frame, color: bool) {
        let area = frame.area();
        if area.width < 40 || area.height < 10 {
            frame.render_widget(
                Paragraph::new("q Quit\nOffline demo\nResize to 40x10"),
                area,
            );
            return;
        }
        let wide = area.width >= 100;
        let accent = if color {
            Style::new().cyan().bold()
        } else {
            Style::new().bold()
        };
        let area = area.inner(Margin::new(
            if wide { 3 } else { 1 },
            u16::from(area.height >= 14),
        ));
        let [header, body, footer] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .areas(area);
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(format!("Offline demo / run {}", self.id)),
                Line::from(outcome(&self.history)).bold(),
            ]),
            header,
        );

        let [list, detail] = if wide {
            Layout::horizontal([Constraint::Length(42), Constraint::Min(38)]).areas(body)
        } else {
            Layout::vertical([Constraint::Min(4), Constraint::Length(1)]).areas(body)
        };
        if let Some(role) = self.history.initial_role() {
            let labels = std::iter::once(initial_label(role))
                .chain(self.history.events().iter().map(step_label));
            let rows = labels
                .enumerate()
                .map(|(i, label)| {
                    let active = i == self.selected;
                    let marker = if active { '>' } else { ' ' };
                    let line = Line::from(format!("{marker} {:02}  {label}", i + 1));
                    if active { line.style(accent) } else { line }
                })
                .collect::<Vec<_>>();
            frame.render_widget(Paragraph::new(rows), list);
        }
        let mut detail = detail;
        if wide {
            detail.y += self.selected as u16;
            detail.height = 1;
        }
        frame.render_widget(Line::from(self.detail()).style(accent), detail);
        let keys = if self.history.events().is_empty() {
            "Esc or q  Quit"
        } else {
            "Up/Down  Inspect step   Esc or q  Quit"
        };
        frame.render_widget(
            Paragraph::new(vec!["Read-only. No automatic retry.".into(), keys.into()]),
            footer,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend, crossterm::event::KeyEvent};
    use tempfile::tempdir;
    use zerocode::{
        demo,
        ledger::{Claim, Ledger, RunStore},
        workflow::Verdict,
    };

    fn screen(timeline: &Timeline, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal
            .draw(|frame| timeline.render(frame, false))
            .unwrap();
        let text = terminal
            .backend()
            .buffer()
            .content
            .chunks(w.into())
            .map(|line| {
                line.iter()
                    .map(|c| c.symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n");
        println!("{w}x{h}\n{text}");
        text
    }

    #[test]
    fn selection_survives_resize_and_shortcuts_cannot_change_the_review() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("saved.db");
        let mut db = Ledger::open(&path).unwrap();
        let id = demo::save(&mut db, Verdict::NoFindings).unwrap();
        drop(db);
        let before = std::fs::read(&path).unwrap();
        let history = Ledger::open_existing(&path).unwrap().history(id).unwrap();
        let mut view = Timeline::new(id, history);
        let key = |code| Event::Key(KeyEvent::from(code));
        assert!(screen(&view, 40, 10).contains("> 04  Reviewer found no issues"));
        assert!(view.update(key(KeyCode::Up)));
        for (w, h) in [(40, 10), (60, 12), (80, 24), (120, 32)] {
            assert!(view.update(Event::Resize(w, h)));
            for code in [KeyCode::Enter, KeyCode::Char('s'), KeyCode::Char('n')] {
                assert!(view.update(key(code)));
            }
            let text = screen(&view, w, h);
            for part in [
                "Offline demo / run 1",
                "Awaiting human review",
                "> 03  Simulated transfer allowed",
                "Transfer for r1",
                "No automatic retry",
                "Esc or q  Quit",
            ] {
                assert!(text.contains(part), "{part}");
            }
        }
        assert!(view.update(key(KeyCode::Down)));
        assert!(screen(&view, 40, 10).contains("Review of patch r1"));
        assert!(!view.update(key(KeyCode::Esc)));
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }

    #[test]
    fn consultant_reply_never_shows_a_writer_or_review() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("demo.db");
        let mut db = Ledger::open(&path).unwrap();
        let id = db.create_run().unwrap();
        assert_eq!(
            db.claim_initial(id, zerocode::provider::Role::Consultant),
            Ok(Claim::Reserved)
        );
        let waiting = Timeline::new(id, db.history(id).unwrap());
        assert!(screen(&waiting, 40, 10).contains("Interrupted. Usage unknown."));
        db.record(id, 1, Step::ReplyReceived).unwrap();
        drop(db);
        let history = Ledger::open_existing(&path).unwrap().history(id).unwrap();
        let mut view = Timeline::new(id, history);
        for (w, h) in [(40, 10), (60, 12), (80, 24), (120, 32)] {
            let text = screen(&view, w, h);
            assert!(text.contains("01  Consultant reserved"));
            assert!(text.contains("> 02  Reply received"));
            assert!(!text.contains("Writer") && !text.contains("Reviewer"));
        }
        assert!(view.update(Event::Key(KeyEvent::from(KeyCode::Up))));
        assert!(screen(&view, 40, 10).contains("> 01  Consultant reserved"));
    }

    #[test]
    fn unresolved_reservation_is_not_a_completed_review() {
        let dir = tempdir().unwrap();
        let mut db = Ledger::open(&dir.path().join("demo.db")).unwrap();
        let id = db.create_run().unwrap();
        assert_eq!(db.claim_writer(id), Ok(Claim::Reserved));
        let mut view = Timeline::new(id, db.history(id).unwrap());
        let text = screen(&view, 40, 10);
        assert!(text.contains("Interrupted. Usage unknown."));
        assert!(text.contains("No automatic retry"));
        assert!(!text.contains("Reviewer"));
        assert!(!view.update(Event::Key(KeyEvent::from(KeyCode::Char('q')))));
    }
}
