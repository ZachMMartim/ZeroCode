use super::{Pane, Workspace};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Margin, Rect},
    style::{Style, Stylize},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph},
};

pub(super) fn render(frame: &mut Frame, state: &Workspace, color: bool) {
    let area = frame.area();
    if area.width < 40 || area.height < 10 {
        frame.render_widget(
            Paragraph::new("q Quit\nOffline demo\nResize to 40x10"),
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
    let keys = if state.help {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("Keyboard shortcuts").style(accent),
                "Tab         Threads / agents".into(),
                "Up / Down   Select previous / next".into(),
                "Enter       Inspect selection".into(),
                "Esc         Back".into(),
                "q / Ctrl+C  Quit demo".into(),
            ]),
            body,
        );
        "Esc  Back    ?  Close help    q  Quit"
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

        match (state.inspecting, footer.width >= 70) {
            (true, true) => "Esc  Back    Up/Down  Browse    Tab  Switch    ?  Help    q  Quit",
            (true, false) => "Esc Back   Up/Down   ? Help   q Quit",
            (false, true) => {
                "Tab  Switch    Up/Down  Select    Enter  Inspect    ?  Help    q  Quit"
            }
            (false, false) => "Tab Pane  Up/Down  Enter View  ?  q",
        }
    };
    frame.render_widget(
        Paragraph::new(keys).block(Block::new().borders(Borders::TOP)),
        footer,
    );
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
            "Browse only. No agents are running.".into(),
        ]);
    }
    frame.render_widget(Paragraph::new(lines), area);
}
