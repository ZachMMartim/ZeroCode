use super::{AGENTS, Pane, SAMPLES, THREADS, Workspace, composer::Mode};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};
use unicode_segmentation::UnicodeSegmentation;

pub(super) fn render(frame: &mut Frame, state: &Workspace, color: bool) {
    let area = frame.area();
    if area.width < 40 || area.height < 10 {
        frame.render_widget(
            Paragraph::new("Ctrl+C Quit\nOffline demo\nResize to 40x10"),
            area,
        );
        return;
    }
    let accent = if color {
        Style::new().cyan().bold()
    } else {
        Style::new().bold()
    };
    let inset = if area.width >= 100 { 3 } else { 1 };
    let area = area.inner(Margin::new(inset, u16::from(area.height >= 16)));
    let [header, body, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(6),
        Constraint::Length(2),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            "ZeroCode".bold(),
            "   /   atlas     ".into(),
            Span::styled("Offline demo", accent),
        ]))
        .block(Block::new().borders(Borders::BOTTOM)),
        header,
    );

    let wide = body.width >= 94 && body.height >= 11;
    let keys: Line = if let Some(mode) = state.composer {
        match mode {
            Mode::Edit | Mode::Preview => {
                compose(frame, body, state, mode, accent);
                if mode == Mode::Edit {
                    "Tab Agent  Enter Preview  Esc Back".into()
                } else {
                    "s Simulate    Enter Edit    Esc Back".into()
                }
            }
            Mode::Handoff | Mode::Diff => {
                sample(frame, body, state, mode, accent);
                if mode == Mode::Handoff {
                    "Tab Diff     Esc Preview   Ctrl+C Quit".into()
                } else {
                    "Tab Handoff  Esc Preview   Ctrl+C Quit".into()
                }
            }
        }
    } else if state.help {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("Keyboard shortcuts").style(accent),
                "Tab         Threads / agents".into(),
                "Up / Down   Select previous / next".into(),
                "Enter       Inspect selection".into(),
                "n           New task or resume draft".into(),
                "q / Ctrl+C  Quit demo".into(),
            ]),
            body,
        );
        "Esc  Back    ?  Close help    q  Quit".into()
    } else {
        if wide {
            let [rail, content] =
                Layout::horizontal([Constraint::Length(28), Constraint::Min(1)]).areas(body);
            frame.render_widget(Block::new().borders(Borders::RIGHT), rail);
            let [threads, agents] = Layout::vertical([Constraint::Length(5), Constraint::Min(5)])
                .areas(rail.inner(Margin::new(0, 1)));
            list(frame, threads, state, Pane::Threads, accent);
            list(frame, agents, state, Pane::Agents, accent);
            details(frame, content.inner(Margin::new(3, 1)), state, accent);
        } else if state.inspecting {
            details(frame, body, state, accent);
        } else if body.height >= 12 {
            let [choices, preview] =
                Layout::vertical([Constraint::Length(6), Constraint::Min(6)]).areas(body);
            list(frame, choices, state, state.pane, accent);
            let divider = Block::new().borders(Borders::TOP);
            details(frame, divider.inner(preview), state, accent);
            frame.render_widget(divider, preview);
        } else {
            list(frame, body, state, state.pane, accent);
        }

        let action = if state.drafts[state.thread].title.is_empty() {
            "n New"
        } else {
            "n Draft"
        };
        let navigation = if state.inspecting {
            "Esc Back"
        } else {
            "Enter View"
        };
        if footer.width >= 70 {
            format!("Tab Switch  Up/Down Select  {navigation}  {action}  ? Help  q Quit").into()
        } else {
            format!("Tab  Up/Down  {navigation}  {action}  ? q").into()
        }
    };
    frame.render_widget(
        Paragraph::new(keys).block(Block::new().borders(Borders::TOP)),
        footer,
    );
}

fn compose(frame: &mut Frame, area: Rect, state: &Workspace, mode: Mode, accent: Style) {
    let draft = &state.drafts[state.thread];
    let editing = mode == Mode::Edit;
    let heading = if editing { "New task" } else { "Task preview" };
    let hint = if editing {
        draft
            .warning
            .unwrap_or("Ctrl+U Clear   Quit discards drafts.")
    } else {
        "Nothing sent. The diff is preset."
    };
    let thread = THREADS[state.thread].name;
    let recipient = &AGENTS[draft.recipient];
    let [title, input, status] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(2),
        Constraint::Min(1),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(format!("{heading}   /   {thread}")).style(accent),
            format!("To  {}   /   {}", recipient.name, recipient.status).into(),
        ]),
        title,
    );

    render_title(frame, input, &draft.title, editing);
    frame.render_widget(Paragraph::new(hint), status);
}

fn render_title(frame: &mut Frame, input: Rect, title: &str, editing: bool) {
    // Break at a grapheme boundary even for a title with no spaces.
    let mut rows = vec![Line::from("| ")];
    let mut column = 2;
    for glyph in title.graphemes(true) {
        let span = Span::raw(glyph);
        let width = span.width() as u16;
        if column + width >= input.width {
            rows.push(Line::from("| "));
            column = 2;
        }
        rows.last_mut().unwrap().push_span(span);
        column += width;
    }
    if editing {
        frame.set_cursor_position((input.x + column, input.y + rows.len() as u16 - 1));
    }
    frame.render_widget(Paragraph::new(rows), input);
}

fn sample(frame: &mut Frame, area: Rect, state: &Workspace, mode: Mode, accent: Style) {
    let draft = &state.drafts[state.thread];
    let proposal = &SAMPLES[state.thread];
    let thread = THREADS[state.thread].name;
    let (writer, reviewer) = draft.sample_participants();
    let heading = |pane, label| {
        let active = mode == pane;
        let marker = if active { "> " } else { "  " };
        let line = Line::from(format!("{marker}Sample {label} / {thread}"));
        if active {
            line.style(accent)
        } else {
            line.bold()
        }
    };
    let finding = Line::from(format!("{reviewer}  | {}", proposal.finding));
    let wide = frame.area().width >= 100;
    let [left, right] = if wide {
        let [left, right] = Layout::horizontal([Constraint::Percentage(50); 2]).areas(area);
        frame.render_widget(Block::new().borders(Borders::RIGHT), left);
        [
            left.inner(Margin::new(1, 0)),
            right.inner(Margin::new(2, 0)),
        ]
    } else {
        [area, area]
    };
    if wide || mode == Mode::Handoff {
        let [header, title, messages] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(2),
            Constraint::Min(3),
        ])
        .areas(left);
        frame.render_widget(heading(Mode::Handoff, "handoff"), header);
        render_title(frame, title, &draft.title, false);
        frame.render_widget(
            Paragraph::new(vec![
                format!("{writer} asks {reviewer} to review r1.").into(),
                finding.clone(),
                format!("        | {}", proposal.suggestion).into(),
            ]),
            messages,
        );
    }
    if wide || mode == Mode::Diff {
        frame.render_widget(
            Paragraph::new(vec![
                heading(Mode::Diff, "diff"),
                format!("{writer}   {}   r1", proposal.file).into(),
                format!("- {}", proposal.before).into(),
                format!("+ {}", proposal.after).into(),
                if wide {
                    "No tests run.".into()
                } else {
                    finding
                },
                Line::from("Changes requested. No files changed.").bold(),
            ]),
            right,
        );
    }
}

fn list(frame: &mut Frame, area: Rect, state: &Workspace, pane: Pane, accent: Style) {
    let active = state.pane == pane && !state.inspecting;
    let mut lines = vec![Line::from(pane.title()).bold()];
    for (index, entry) in pane.entries().iter().enumerate() {
        let selected = active && index == state.selection(pane);
        let prefix = if selected { "> " } else { "  " };
        let line = if area.width >= 38 {
            Line::from(format!("{prefix}{:<18}{}", entry.name, entry.status))
        } else {
            Line::from(vec![prefix.into(), entry.name.into()])
        };
        lines.push(if selected { line.style(accent) } else { line });
    }
    frame.render_widget(Paragraph::new(lines), area);
}

fn details(frame: &mut Frame, area: Rect, state: &Workspace, accent: Style) {
    let entry = &state.pane.entries()[state.selection(state.pane)];
    let marker = if state.inspecting { "> " } else { "" };
    let mut lines = vec![
        Line::from(vec![marker.into(), entry.name.into()]).style(accent),
        Line::from(entry.status).bold(),
        Line::default(),
        entry.detail.into(),
        entry.context.into(),
    ];
    if area.height >= 8 {
        lines.extend([
            Line::default(),
            Line::from("In this demo").bold(),
            "No agents are running.".into(),
        ]);
    }
    frame.render_widget(Paragraph::new(lines), area);
}
