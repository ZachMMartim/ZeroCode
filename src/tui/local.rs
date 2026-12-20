//! Offline workspace. Only explicit keyboard actions change saved preferences.
mod form;
mod overlay;
mod thread;
use super::{Event, KeyCode, KeyEventKind, KeyModifiers};
use overlay::Overlay;
use ratatui::{
    Frame,
    style::{Color, Style, Stylize},
    text::{Line, Span},
    widgets::Paragraph,
};
use std::io::{self, Write};
use zerocode::{project::WorkspaceStore, recovery::Binding};
use zerocode::{
    provider::Role,
    session::{NewItem, Profile, ProfileId, ProjectId, SessionError, Sessions, ThreadId},
};

#[derive(Clone, Copy)]
enum Field {
    Project,
    Rename,
    Thread,
    Agent,
}

struct Local<'a> {
    store: &'a mut dyn WorkspaceStore,
    data: Sessions,
    visible: std::cell::Cell<bool>,
    overlay: Overlay,
    interrupt: Option<Binding>,
    edit: Option<Field>,
    name: String,
    notice: &'static str,
}

fn cycle<T: Copy + Eq>(ids: impl Iterator<Item = T>, current: Option<T>, back: bool) -> Option<T> {
    let items: Vec<_> = ids.collect();
    let i = items.iter().position(|&id| Some(id) == current);
    match i {
        None => items.first().copied(),
        Some(i) => Some(
            items[if back {
                (i + items.len() - 1) % items.len()
            } else {
                (i + 1) % items.len()
            }],
        ),
    }
}

fn safe(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(64)
        .collect()
}

impl Local<'_> {
    fn focus(&self) -> Option<(ProjectId, Option<ThreadId>)> {
        self.data.focus().or_else(|| {
            let p = self.data.project_ids().next()?;
            Some((p, self.data.thread_ids(p).next()))
        })
    }

    fn labels(&self) -> [String; 3] {
        let mut names = [
            "No projects".into(),
            "No threads".into(),
            "Unassigned".into(),
        ];
        if let Some((p, t)) = self.focus() {
            names[0] = format!(
                "{}  #{}",
                safe(self.data.project_name(p).unwrap_or_default()),
                p.0
            );
            if let Some(t) = t
                && let Ok(thread) = self.data.thread(p, t)
            {
                names[1] = format!("{}  #{}", safe(&thread.title), t.0);
                if let Some(a) = thread.active
                    && let Ok(agent) = self.data.profile(p, a)
                {
                    names[2] = format!("{}  #{}", safe(&agent.name), a.0);
                }
            }
        }
        names
    }

    fn create(&mut self, field: Field) -> Result<(), SessionError> {
        let name = self.name.trim();
        if name.is_empty() {
            self.notice = "Enter a name";
            return Ok(());
        }
        if matches!(field, Field::Rename) {
            let (p, _) = self.focus().ok_or(SessionError::MissingProject)?;
            self.store.rename_project(p, name)?;
            self.edit = None;
            return Ok(());
        }
        let id = self.data.next_id()?;
        let item = match field {
            Field::Rename => unreachable!(),
            Field::Project => NewItem::Project(ProjectId(id), name),
            Field::Thread => {
                let (p, _) = self.focus().ok_or(SessionError::MissingProject)?;
                NewItem::Thread(p, ThreadId(id), name)
            }
            Field::Agent => {
                let (p, Some(t)) = self.focus().ok_or(SessionError::MissingProject)? else {
                    return Err(SessionError::MissingThread);
                };
                NewItem::Agent(
                    p,
                    t,
                    ProfileId(id),
                    Profile {
                        name: name.into(),
                        provider: "offline".into(),
                        model: "none".into(),
                        role: Role::Worker,
                    },
                )
            }
        };
        self.store.create_selected(item)?;
        self.edit = None;
        self.notice = "";
        Ok(())
    }

    fn change(&mut self, key: KeyCode) -> Result<(), SessionError> {
        use KeyCode::*;
        if let Some(field) = self.edit {
            self.notice = "";
            match key {
                Esc => self.edit = None,
                Enter => return self.create(field),
                Backspace => {
                    self.name.pop();
                }
                Char(c)
                    if !c.is_control()
                        && Span::raw(&self.name).width() + Span::raw(c.to_string()).width()
                            <= 24
                        && self.name.len() < 96 =>
                {
                    self.name.push(c);
                    self.name = safe(&self.name);
                }
                Char(_) => self.notice = "Use at most 24 columns",
                _ => {}
            }
            return Ok(());
        }
        if self.overlay_key(key)? {
            return Ok(());
        }
        let focus = self.focus();
        match key {
            Char('p') => self.edit = Some(Field::Project),
            Char('t') if focus.is_some() => self.edit = Some(Field::Thread),
            Char('a') if matches!(focus, Some((_, Some(_)))) => self.edit = Some(Field::Agent),
            Left | Right => {
                if let Some(p) = cycle(self.data.project_ids(), focus.map(|f| f.0), key == Left)
                    && Some(p) != focus.map(|f| f.0)
                {
                    self.store.set_focus(p, self.data.thread_ids(p).next())?;
                }
            }
            Up | Down => {
                if let Some((p, t)) = focus
                    && let Some(next) = cycle(self.data.thread_ids(p), t, key == Up)
                {
                    self.store.set_focus(p, Some(next))?;
                }
            }
            Tab => {
                if let Some((p, Some(t))) = focus {
                    let current = self.data.thread(p, t)?.active;
                    if let Some(a) = cycle(self.data.profile_ids(p), current, false) {
                        self.store.select_agent(p, t, a)?;
                    } else {
                        self.notice = "Press a to add an offline agent";
                    }
                }
            }
            _ => {}
        }
        self.name.clear();
        Ok(())
    }

    fn update(&mut self, event: Event) -> bool {
        let Event::Key(key) = event else { return true };
        if key.kind != KeyEventKind::Press {
            return true;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            return key.code != KeyCode::Char('c');
        }
        if !matches!(self.overlay, Overlay::Form(_))
            && self.edit.is_none()
            && key.code == KeyCode::Char('q')
            && !matches!(&self.overlay,Overlay::Thread(r) if r.editing())
        {
            return false;
        }
        if !self.visible.get() {
            return true;
        }
        self.notice = "";
        let result = self.change(key.code);
        if let Overlay::Thread(reader) = &mut self.overlay {
            if result.is_err() {
                reader.error();
            }
            return true;
        }
        if result.is_ok() && (self.edit.is_some() || !matches!(self.overlay, Overlay::Home)) {
            return true;
        }
        if let Err(e) = result {
            self.edit = None;
            self.overlay = Overlay::Home;
            self.notice = match e {
                SessionError::Interrupted => "Resolve interrupted turn first",
                SessionError::InvalidWorktree => "Start at a Git root, then press w",
                _ => "Storage error. Reopen to check.",
            }
        }
        if self
            .store
            .sessions()
            .and_then(|data| {
                self.data = data;
                self.load_interrupt()
            })
            .is_err()
        {
            self.notice = "Read failed. Quit and reopen.";
        }
        true
    }
    fn draw(&self, f: &mut Frame, color: bool) {
        let mut area = f.area();
        self.visible.set(area.width >= 40 && area.height >= 10);
        if !self.visible.get() {
            f.render_widget(Paragraph::new("Resize to 40x10"), area);
            return;
        }
        let accent = if color {
            Style::new().fg(Color::Cyan)
        } else {
            Style::new()
        };
        area.x += (area.width.saturating_sub(76) / 2) + 1;
        area.width = area.width.min(76) - 2;
        let rows = if matches!(self.overlay, Overlay::Thread(_)) {
            area.height.min(24)
        } else {
            10
        };
        area.y += area.height.saturating_sub(rows) / 3;
        area.height = rows;
        if let Some(lines) = self.overlay_lines(area.width.into(), rows.into()) {
            f.render_widget(Paragraph::new(lines), area);
            return;
        }
        let [p, t, a] = self.labels();
        let mut lines = vec![
            Line::from("ZeroCode   /   Local workspace")
                .style(accent)
                .bold(),
            Line::raw(if self.focus().is_some() {
                "i Info   e Rename   w Link   x Delete"
            } else {
                ""
            }),
            Line::from(vec!["Project   ".into(), p.bold()]),
            Line::from(vec!["Thread    ".into(), t.bold()]),
            Line::from(vec!["Agent     ".into(), a.bold()]),
        ];
        if let Some(field) = self.edit {
            let label = match field {
                Field::Project => "Project",
                Field::Rename => "Rename",
                Field::Thread => "Thread",
                Field::Agent => "Agent",
            };
            lines.push(Line::raw(""));
            lines.push(Line::from(format!("{label} > {}_", self.name)).style(accent));
            lines.push(Line::raw("Enter  Save    Esc  Cancel"));
            lines.push(Line::raw(self.notice));
        } else {
            lines.push(Line::raw(self.status()));
            lines.push(Line::raw(if matches!(self.focus(), Some((_, Some(_)))) {
                "Enter  Conversation    f  New profile"
            } else {
                ""
            }));
            let hints = match self.focus() {
                None => ("p  New project", ""),
                Some((_, None)) => ("p  New project    t  New thread", "Left/Right  Project"),
                Some((_, Some(_))) => (
                    "p Project    t Thread    a New agent",
                    "Left/Right  Project   Up/Down  Thread",
                ),
            };
            lines.push(Line::raw(hints.0).style(accent));
            lines.push(Line::raw(hints.1));
            lines.push(Line::raw(if matches!(self.focus(), Some((_, Some(_)))) {
                "Tab  Switch agent            q  Quit"
            } else {
                "q  Quit"
            }));
        }

        f.render_widget(Paragraph::new(lines), area);
    }
}

pub(crate) fn run(store: &mut dyn WorkspaceStore, interactive: bool) -> io::Result<()> {
    let data = store.sessions().map_err(io::Error::other)?;
    let mut state = Local {
        store,
        data,
        visible: std::cell::Cell::new(false),
        overlay: Overlay::Home,
        interrupt: None,
        edit: None,
        name: String::new(),
        notice: "",
    };
    if !interactive {
        let [p, t, a] = state.labels();
        return writeln!(
            io::stdout().lock(),
            "Local workspace / Offline\nProject  {p}\nThread   {t}\nAgent    {a}"
        );
    }
    state.load_interrupt().map_err(io::Error::other)?;
    super::screen(state, |f, s, c| s.draw(f, c), Local::update)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use zerocode::{ledger::Ledger, session::SessionStore};

    #[test]
    fn resizing_keeps_the_selected_thread_and_offline_status() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Ledger::open(&dir.path().join("test.db")).unwrap();
        db.create_selected(NewItem::Project(ProjectId(1), "Atlas"))
            .unwrap();
        db.create_selected(NewItem::Thread(ProjectId(1), ThreadId(2), "Docs"))
            .unwrap();
        let data = db.sessions().unwrap();
        let mut view = Local {
            store: &mut db,
            data,
            visible: std::cell::Cell::new(false),
            overlay: Overlay::Home,
            interrupt: None,
            edit: None,
            name: String::new(),
            notice: "",
        };
        for (w, h) in [(40, 10), (60, 12), (80, 24), (120, 32), (30, 6)] {
            view.update(Event::Resize(w, h));
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            term.draw(|f| view.draw(f, false)).unwrap();
            let text = term
                .backend()
                .buffer()
                .content
                .iter()
                .map(|c| c.symbol())
                .collect::<String>();
            if w < 40 {
                assert!(text.contains("Resize"));
                view.overlay = Overlay::Delete(ProjectId(1));
                view.update(Event::Key(ratatui::crossterm::event::KeyEvent::from(
                    KeyCode::Char('y'),
                )));
                assert!(
                    view.store
                        .sessions()
                        .unwrap()
                        .project_name(ProjectId(1))
                        .is_some()
                );
                continue;
            }
            for label in [
                "Atlas  #1",
                "Docs  #2",
                "Unassigned",
                "No provider connected",
                "New agent",
                "q  Quit",
            ] {
                assert!(text.contains(label), "{w}x{h} missing {label}");
            }
        }
    }
}
