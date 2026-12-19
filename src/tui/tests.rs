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
    assert!(screen(&state, 32, 5).contains("q Quit"));
    assert!(!state.handle(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL)));
    press(&mut state, KeyCode::Char('?'));
    assert!(!state.handle(KeyEvent::from(KeyCode::Char('q'))));
}
