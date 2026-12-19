//! Local workspace, static demo and read-only run inspection.
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::{self, IsTerminal, Write};

mod composer;
pub(crate) mod local;
mod timeline;
mod view;

#[cfg(test)]
mod tests;

struct Entry {
    name: &'static str,
    status: &'static str,
    detail: &'static str,
    context: &'static str,
}

const THREADS: &[Entry] = &[
    Entry {
        name: "#42  Validation",
        status: "Changes requested",
        detail: "Reject empty task titles",
        context: "Claude found a whitespace bug.",
    },
    Entry {
        name: "#41  Changelog",
        status: "Interrupted",
        detail: "Summarize the latest changes",
        context: "Usage unknown. No automatic retry.",
    },
];

const AGENTS: &[Entry] = &[
    Entry {
        name: "Claude",
        status: "Coordinator",
        detail: "Plan the validation fix",
        context: "Requested changes on #42.",
    },
    Entry {
        name: "Codex",
        status: "Worker",
        detail: "Implement title validation",
        context: "Proposed a change to src/task.rs.",
    },
    Entry {
        name: "Gemini",
        status: "Consultant",
        detail: "Check the edge cases",
        context: "Suggested testing spaces and tabs.",
    },
];

struct Sample {
    file: &'static str,
    before: &'static str,
    after: &'static str,
    finding: &'static str,
    suggestion: &'static str,
}

// One fixed proposal per thread. Draft text never determines the review.
const SAMPLES: [Sample; THREADS.len()] = [
    Sample {
        file: "src/task.rs",
        before: "true",
        after: "!title.is_empty()",
        finding: "Three spaces still pass.",
        suggestion: "Trim before checking.",
    },
    Sample {
        file: "CHANGELOG.md",
        before: "## Unreleased",
        after: "## 1.0.0",
        finding: "No release date yet.",
        suggestion: "Keep it under Unreleased.",
    },
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Pane {
    #[default]
    Threads,
    Agents,
}

impl Pane {
    fn entries(self) -> &'static [Entry] {
        match self {
            Self::Threads => THREADS,
            Self::Agents => AGENTS,
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Threads => "Threads",
            Self::Agents => "Agents",
        }
    }
}

#[derive(Default)]
struct Workspace {
    pane: Pane,
    thread: usize,
    agent: usize,
    inspecting: bool,
    help: bool,
    composer: Option<composer::Mode>,
    drafts: [composer::Draft; THREADS.len()],
}

impl Workspace {
    fn update(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) => self.handle(key),
            _ => true,
        }
    }

    fn selection(&self, pane: Pane) -> usize {
        match pane {
            Pane::Threads => self.thread,
            Pane::Agents => self.agent,
        }
    }

    /// Return false only for a deliberate exit. Resize never changes selection.
    fn handle(&mut self, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Press
            && key.code == KeyCode::Char('c')
            && key.modifiers.contains(KeyModifiers::CONTROL)
        {
            return false;
        }
        if let Some(mode) = self.composer {
            self.composer = self.drafts[self.thread].handle(mode, key);
            return true;
        }
        if key.kind != KeyEventKind::Press {
            return true;
        }
        if key.code == KeyCode::Char('q') {
            return false;
        }
        if self.help {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('?')) {
                self.help = false;
            }
            return true;
        }

        if key.code == KeyCode::Char('n') {
            self.drafts[self.thread].open(self.agent);
            self.composer = Some(composer::Mode::Edit);
            return true;
        }
        let selected = match self.pane {
            Pane::Threads => &mut self.thread,
            Pane::Agents => &mut self.agent,
        };
        match key.code {
            KeyCode::Char('?') => self.help = true,
            KeyCode::Tab | KeyCode::BackTab => {
                self.inspecting = false;
                self.pane = match self.pane {
                    Pane::Threads => Pane::Agents,
                    Pane::Agents => Pane::Threads,
                };
            }
            KeyCode::Down => *selected = (*selected + 1) % self.pane.entries().len(),
            KeyCode::Up => {
                *selected = selected
                    .checked_sub(1)
                    .unwrap_or(self.pane.entries().len() - 1)
            }
            KeyCode::Enter => self.inspecting = true,
            KeyCode::Esc => self.inspecting = false,
            _ => {}
        }
        true
    }
}

fn plain(mut out: impl Write) -> io::Result<()> {
    writeln!(out, "ZeroCode / atlas / Offline demo")?;
    for pane in [Pane::Threads, Pane::Agents] {
        writeln!(out, "\n{}", pane.title())?;
        for entry in pane.entries() {
            writeln!(out, "  {} / {}", entry.name, entry.status)?;
            writeln!(out, "    {}. {}", entry.detail, entry.context)?;
        }
    }
    writeln!(out, "\nSample handoff / {}", THREADS[0].name)?;
    writeln!(
        out,
        "{}",
        zerocode::demo::simulate(zerocode::workflow::Verdict::ChangesRequested)
    )
}

pub fn interactive() -> bool {
    io::stdin().is_terminal()
        && io::stdout().is_terminal()
        && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
}

pub fn run() -> io::Result<()> {
    if !interactive() {
        return plain(io::stdout().lock());
    }
    screen(Workspace::default(), view::render, Workspace::update)
}

pub fn inspect(id: zerocode::ledger::RunId, history: zerocode::ledger::History) -> io::Result<()> {
    screen(
        timeline::Timeline::new(id, history),
        |frame, view, color| view.render(frame, color),
        timeline::Timeline::update,
    )
}

fn screen<T>(
    mut state: T,
    draw: impl Fn(&mut ratatui::Frame, &T, bool),
    update: impl Fn(&mut T, Event) -> bool,
) -> io::Result<()> {
    let color = std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
    // try_init installs the panic hook. Restore on I/O errors and partial setup too.
    let result = ratatui::try_init().and_then(|mut terminal| {
        loop {
            terminal.draw(|frame| draw(frame, &state, color))?;
            if !update(&mut state, event::read()?) {
                break Ok(());
            }
        }
    });
    result.and(ratatui::try_restore())
}
