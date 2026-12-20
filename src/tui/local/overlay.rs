use super::*;
use zerocode::{
    project::Worktree,
    recovery::{Binding, Capability, ResumeError},
};

#[derive(Default)]
pub(super) enum Overlay {
    #[default]
    Home,
    Thread(thread::Reader),
    Info(Vec<String>),
    Form(form::Form),
    Delete(ProjectId),
    Resolve,
}

impl Local<'_> {
    pub(super) fn load_interrupt(&mut self) -> Result<(), SessionError> {
        self.interrupt = match self.focus() {
            Some((p, Some(t))) => self.store.interruption(p, t)?,
            _ => None,
        };
        Ok(())
    }

    // No provider is registered for live use. A saved observation cannot enable it.
    fn blocked(&self, saved: &Binding) -> ResumeError {
        let candidate = (|| {
            let (p, Some(t)) = self.focus()? else {
                return None;
            };
            let a = self.data.thread(p, t).ok()?.active?;
            let profile = self.data.profile(p, a).ok()?;
            Some(Binding {
                project: p,
                thread: t,
                profile: a,
                provider: profile.provider.clone(),
                model: profile.model.clone(),
                role: profile.role,
                session_id: saved.session_id.clone(),
            })
        })();
        candidate
            .and_then(|other| saved.validate(&other, Capability::Unavailable).err())
            .unwrap_or(ResumeError::Mismatch)
    }

    pub(super) fn status(&self) -> &'static str {
        if !self.notice.is_empty() {
            return self.notice;
        }
        match &self.interrupt {
            Some(saved) if self.blocked(saved) == ResumeError::Mismatch => {
                "Session mismatch. No retry. i Details"
            }
            Some(_) => "Interrupted. No retry. i Details",
            None => "Offline   /   No provider connected",
        }
    }

    fn details(&self, p: ProjectId, t: Option<ThreadId>) -> Result<Vec<String>, SessionError> {
        let mut lines = vec![self.labels()[0].clone()];
        lines.push(
            match self.store.worktree(p)? {
                None => "Not linked. w links current checkout",
                Some(root) if root.available() => "Worktree ready",
                _ => "Worktree missing. Reopen at Git root",
            }
            .into(),
        );
        if let Some(t) = t
            && let Some(a) = self.data.thread(p, t)?.active
        {
            let agent = self.data.profile(p, a)?;
            lines.push(format!("Provider {}", safe(&agent.provider)));
            lines.push(format!("Model {}  /  {:?}", safe(&agent.model), agent.role));
            lines.push(
                match self.store.capability(p, a)? {
                    Capability::Available => "Last check available. Now offline.",
                    Capability::Unavailable => "Last check unavailable.",
                }
                .into(),
            );
        } else {
            lines.push("No agent. Add one with a.".into())
        }
        lines.push("No live adapter. Use local notes.".into());
        if let Some(saved) = &self.interrupt {
            match self.blocked(saved) {
                ResumeError::Mismatch => {
                    lines.push("Session mismatch. No retry.".into());
                    lines.push("Select original agent with Tab.".into());
                }
                ResumeError::Unavailable => {
                    lines.push("Unavailable. Check original provider.".into());
                    lines.push("c  Record that turn ended".into());
                }
            }
        }
        lines.push("Esc  Back".into());
        Ok(lines)
    }

    pub(super) fn overlay_key(&mut self, key: KeyCode) -> Result<bool, SessionError> {
        use KeyCode::*;
        match &mut self.overlay {
            Overlay::Home => {
                let Some((p, t)) = self.focus() else {
                    return Ok(false);
                };
                match key {
                    Char('f') if t.is_some() => self.overlay = Overlay::Form(form::Form::default()),
                    Char('e') => {
                        self.name.clear();
                        self.edit = Some(Field::Rename);
                    }
                    Char('w') => {
                        let path =
                            std::env::current_dir().map_err(|_| SessionError::InvalidWorktree)?;
                        self.store.link_worktree(p, &Worktree::open(&path)?)?;
                        self.notice = "Linked current checkout";
                    }
                    Char('i') => self.overlay = Overlay::Info(self.details(p, t)?),
                    Char('x') => self.overlay = Overlay::Delete(p),
                    Enter if t.is_some() => {
                        let t = t.unwrap();
                        self.overlay = Overlay::Thread(thread::Reader::new(
                            p,
                            t,
                            self.store.conversation(p, t)?,
                        ));
                    }
                    _ => return Ok(false),
                }
            }
            Overlay::Form(form) => {
                if key == Esc {
                    self.overlay = Overlay::Home;
                } else if let Some(profile) = form.key(key) {
                    let (p, Some(t)) = self.focus().ok_or(SessionError::MissingProject)? else {
                        return Err(SessionError::MissingThread);
                    };
                    self.store.create_selected(NewItem::Agent(
                        p,
                        t,
                        ProfileId(self.data.next_id()?),
                        profile,
                    ))?;
                    self.overlay = Overlay::Home;
                }
            }
            Overlay::Thread(reader) => {
                if !reader.key(key, self.store, &self.data)? {
                    self.overlay = Overlay::Home;
                }
            }
            Overlay::Info(_) => {
                if key == Esc {
                    self.overlay = Overlay::Home;
                } else if key == Char('c')
                    && self
                        .interrupt
                        .as_ref()
                        .is_some_and(|b| self.blocked(b) == ResumeError::Unavailable)
                {
                    self.overlay = Overlay::Resolve;
                }
            }
            Overlay::Delete(p) => {
                if key == Char('y') {
                    self.store.purge_project(*p)?;
                    self.notice = "Project deleted";
                    self.overlay = Overlay::Home;
                } else if key == Esc {
                    self.overlay = Overlay::Home;
                }
            }
            Overlay::Resolve => {
                if key == Char('y') {
                    let expected = self.interrupt.as_ref().ok_or(SessionError::Interrupted)?;
                    self.store.clear_interruption(expected)?;
                    self.notice = "Turn resolved. No retry.";
                    self.overlay = Overlay::Home;
                } else if key == Esc {
                    self.overlay = Overlay::Home;
                }
            }
        }
        Ok(true)
    }

    pub(super) fn overlay_lines(&self, w: usize, h: usize) -> Option<Vec<Line<'static>>> {
        let text = match &self.overlay {
            Overlay::Home => return None,
            Overlay::Thread(reader) => return Some(reader.lines(&self.data, w, h)),
            Overlay::Info(text) => text.clone(),
            Overlay::Form(form) => form.lines(),
            Overlay::Delete(_) => vec![
                "Delete project?".into(),
                self.labels()[0].clone(),
                String::new(),
                "Removes all threads, messages, tasks,".into(),
                "drafts, agents and checkout link.".into(),
                "The checkout will stay on disk.".into(),
                "This cannot be undone.".into(),
                String::new(),
                "y  Delete project      Esc  Cancel".into(),
            ],
            Overlay::Resolve => vec![
                "Confirm turn ended".into(),
                self.labels()[1].clone(),
                self.labels()[2].clone(),
                "Check the original provider first.".into(),
                "Only confirm if the turn has ended.".into(),
                "Usage remains unknown. No retry.".into(),
                "y  Confirm    Esc  Cancel".into(),
            ],
        };
        Some(text.into_iter().map(Line::raw).collect())
    }
}
