use super::*;
use ratatui::{Terminal, backend::TestBackend};

fn screen(state: &Workspace, width: u16, height: u16) -> String {
    let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
    term.draw(|frame| view::render(frame, state, false))
        .unwrap();
    let text = term
        .backend()
        .buffer()
        .content
        .chunks(width.into())
        .map(|row| {
            row.iter()
                .map(|cell| cell.symbol())
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n");
    println!("{width}x{height}\n{text}");
    text
}

fn press(state: &mut Workspace, code: KeyCode) {
    assert!(state.handle(KeyEvent::from(code)));
}

fn type_text(state: &mut Workspace, text: &str) {
    for c in text.chars() {
        press(state, KeyCode::Char(c));
    }
}

#[test]
fn draft_captures_shortcuts_and_survives_resize() {
    use KeyCode::*;
    let mut state = Workspace::default();
    press(&mut state, Tab);
    press(&mut state, Down);
    press(&mut state, Char('n'));
    assert!(screen(&state, 40, 10).contains("New task"));
    type_text(&mut state, "Why q? Try n");
    for (w, h) in [(120, 32), (80, 24), (60, 12), (40, 10)] {
        let text = screen(&state, w, h);
        for expected in [
            "Offline demo",
            "Validation",
            "Codex",
            "Why q? Try n",
            "Preview",
        ] {
            assert!(text.contains(expected), "missing {expected}");
        }
    }
    press(&mut state, Enter);
    let preview = screen(&state, 40, 10);
    assert!(preview.contains("Task preview"));
    assert!(preview.contains("Nothing sent"));
    press(&mut state, Esc);
    assert!(screen(&state, 40, 10).contains("> Codex"));
}

#[test]
fn selection_and_inspector_survive_resize_and_help() {
    use KeyCode::*;
    let mut state = Workspace::default();
    press(&mut state, Down);
    for (w, h) in [(120, 32), (80, 24), (60, 12), (40, 10)] {
        let text = screen(&state, w, h);
        assert!(text.contains("Offline demo"));
        assert!(text.contains("> #41  Changelog"));
        assert!(text.contains("Interrupted"));
        assert!(text.contains("Enter"));
        if h >= 24 {
            assert!(text.contains("Usage unknown. No automatic retry."));
        }
    }
    press(&mut state, Enter);
    press(&mut state, Char('?'));
    assert!(screen(&state, 40, 10).contains("Keyboard shortcuts"));
    press(&mut state, Up);
    press(&mut state, Esc);
    for (w, h) in [(40, 10), (120, 32)] {
        let text = screen(&state, w, h);
        assert!(text.contains("> #41  Changelog"));
        assert!(text.contains("Usage unknown. No automatic retry."));
    }
    press(&mut state, Esc);
    assert!(screen(&state, 40, 10).contains("> #41  Changelog"));
}

#[test]
fn focus_wraps_independently_and_only_presses_act() {
    use KeyCode::*;
    let mut state = Workspace::default();
    press(&mut state, Tab);
    press(&mut state, Up);
    assert!(state.handle(KeyEvent::new_with_kind(
        Up,
        KeyModifiers::NONE,
        KeyEventKind::Release
    )));
    assert!(screen(&state, 100, 17).contains("> Gemini"));
    press(&mut state, BackTab);
    assert!(screen(&state, 72, 12).contains("> #42  Validation"));
    press(&mut state, Tab);
    assert!(screen(&state, 40, 10).contains("> Gemini"));
    press(&mut state, Down);
    assert!(screen(&state, 40, 10).contains("> Claude"));
}

#[test]
fn quit_works_from_help_details_and_tiny_terminals() {
    let mut state = Workspace::default();
    press(&mut state, KeyCode::Enter);
    assert!(screen(&state, 32, 5).contains("Ctrl+C Quit"));
    assert!(!state.handle(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    press(&mut state, KeyCode::Char('?'));
    assert!(!state.handle(KeyEvent::from(KeyCode::Char('q'))));
}

#[test]
fn drafts_keep_their_thread_and_recipient_until_exit() {
    use KeyCode::*;
    let mut state = Workspace::default();
    press(&mut state, Char('n'));
    press(&mut state, Tab);
    type_text(&mut state, "Trim titles");
    press(&mut state, Esc);
    assert!(screen(&state, 40, 10).contains("n Draft"));
    press(&mut state, Down);
    press(&mut state, Char('n'));
    let second = screen(&state, 40, 10);
    assert!(second.contains("Changelog"));
    assert!(second.contains("Claude"));
    assert!(!second.contains("Trim titles"));
    type_text(&mut state, "Summarize changes");
    press(&mut state, Esc);
    press(&mut state, Up);
    press(&mut state, Char('n'));
    let first = screen(&state, 40, 10);
    assert!(first.contains("Codex") && first.contains("Trim titles"));
    assert!(!state.handle(KeyEvent::new(Char('c'), KeyModifiers::CONTROL)));
    let mut fresh = Workspace::default();
    press(&mut fresh, Char('n'));
    assert!(!screen(&fresh, 40, 10).contains("Trim titles"));
}

#[test]
fn edit_rejects_blank_and_control_text_and_wraps_wide_graphemes() {
    use KeyCode::*;
    let mut state = Workspace::default();
    press(&mut state, Char('n'));
    type_text(&mut state, "   ");
    press(&mut state, Enter);
    assert!(screen(&state, 40, 10).contains("Type a task"));
    assert!(state.handle(KeyEvent::new(Char('u'), KeyModifiers::CONTROL)));
    type_text(&mut state, "e\u{301}");
    press(&mut state, Backspace);
    type_text(&mut state, "\n\u{1b}\u{202e}");
    assert!(state.drafts[0].title.is_empty());
    assert!(screen(&state, 40, 10).contains("single-line"));
    type_text(&mut state, &"界".repeat(33));
    let narrow = screen(&state, 40, 10);
    assert!(narrow.contains("too long"));
    assert_eq!(narrow.matches('界').count(), 32);
    press(&mut state, Backspace);
    press(&mut state, Enter);
    assert_eq!(screen(&state, 40, 10).matches('界').count(), 31);
    press(&mut state, Enter);
    assert!(screen(&state, 40, 10).contains("New task"));
}
