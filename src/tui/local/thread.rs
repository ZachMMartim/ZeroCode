//! Browse only deliberately saved text. No provider can receive these keystrokes.
use super::{
    KeyCode, ProfileId, ProjectId, SessionError, Sessions, ThreadId, WorkspaceStore, safe,
};
use ratatui::{
    style::Stylize,
    text::{Line, Span},
};
use unicode_segmentation::UnicodeSegmentation;
use zerocode::conversation::Conversation;

#[derive(Clone, Copy)]
enum Edit {
    Message,
    Task(ProfileId),
    Draft,
}

pub(super) struct Reader {
    project: ProjectId,
    thread: ThreadId,
    history: Conversation,
    index: usize,
    offset: std::cell::Cell<usize>,
    edit: Option<Edit>,
    input: String,
    notice: &'static str,
}

fn chunks(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![];
    let mut line = String::new();
    let mut used = 0;
    for g in text.graphemes(true) {
        let w = Span::raw(g).width();
        if used + w > width {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        line.push_str(g);
        used += w;
    }
    lines.push(line);
    lines
}

impl Reader {
    pub(super) fn new(project: ProjectId, thread: ThreadId, history: Conversation) -> Self {
        Self {
            project,
            thread,
            index: history.entries.len().saturating_sub(1),
            history,
            offset: std::cell::Cell::new(0),
            edit: None,
            input: String::new(),
            notice: "",
        }
    }

    pub(super) fn editing(&self) -> bool {
        self.edit.is_some()
    }

    fn save(&mut self, store: &mut dyn WorkspaceStore, edit: Edit) -> Result<(), SessionError> {
        let (p, t) = (self.project, self.thread);
        if self.input.trim().is_empty() && !matches!(edit, Edit::Draft) {
            self.notice = "Enter text or press Esc";
            return Ok(());
        }
        match edit {
            Edit::Message => store.append_message(p, t, &self.input)?,
            Edit::Task(a) => store.append_task(p, t, a, &self.input)?,
            Edit::Draft => store.save_draft(
                p,
                t,
                if self.input.trim().is_empty() {
                    ""
                } else {
                    &self.input
                },
            )?,
        }
        self.edit = None;
        self.input.clear();
        self.history = store.conversation(p, t)?;
        self.index = self.history.entries.len().saturating_sub(1);
        self.offset.set(0);
        Ok(())
    }

    pub(super) fn key(
        &mut self,
        key: KeyCode,
        store: &mut dyn WorkspaceStore,
        data: &Sessions,
    ) -> Result<bool, SessionError> {
        use KeyCode::*;
        self.notice = "";
        if let Some(edit) = self.edit {
            match key {
                Esc => {
                    self.edit = None;
                    self.input.clear();
                }
                Enter => self.save(store, edit)?,
                Backspace => {
                    if let Some((i, _)) = self.input.grapheme_indices(true).next_back() {
                        self.input.truncate(i)
                    }
                }
                Char(c)
                    if c.is_control()
                        || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}') =>
                {
                    self.notice = "Control characters are blocked"
                }
                Char(c) if self.input.len() + c.len_utf8() <= 4096 => self.input.push(c),
                Char(_) => self.notice = "Limit reached (4096 bytes)",
                _ => {}
            }
            return Ok(true);
        }
        match key {
            Esc => return Ok(false),
            Up => {
                self.index = self.index.saturating_sub(1);
                self.offset.set(0);
            }
            Down => {
                self.index = (self.index + 1).min(self.history.entries.len().saturating_sub(1));
                self.offset.set(0);
            }
            Left => self.offset.set(self.offset.get().saturating_sub(1)),
            Right => self.offset.set(self.offset.get().saturating_add(1)),
            Char('m') => self.edit = Some(Edit::Message),
            Char('k') => match data.thread(self.project, self.thread)?.active {
                Some(a) => self.edit = Some(Edit::Task(a)),
                None => self.notice = "Esc then a to add an agent",
            },
            Char('d') => {
                self.input.clone_from(&self.history.draft);
                self.edit = Some(Edit::Draft);
            }
            Char('r') => {
                if let Some(last) = self.history.entries.last() {
                    store.mark_read(self.project, self.thread, last.sequence)?;
                    self.history = store.conversation(self.project, self.thread)?;
                }
            }
            _ => {}
        }
        Ok(true)
    }

    pub(super) fn error(&mut self) {
        self.notice = "Storage error. Reopen to check.";
    }

    pub(super) fn lines(&self, data: &Sessions, width: usize, height: usize) -> Vec<Line<'static>> {
        let thread = data
            .thread(self.project, self.thread)
            .expect("loaded thread");
        let label = |id| {
            data.profile(self.project, id)
                .map(|a| safe(&a.name))
                .unwrap_or_else(|_| "Unknown".into())
        };
        let mut lines = vec![Line::raw(format!("Thread  {}", safe(&thread.title))).bold()];
        if let Some(edit) = self.edit {
            lines.push(Line::raw(match edit {
                Edit::Message => "Local message".to_owned(),
                Edit::Task(id) => format!("Local task for {}", label(id)),
                Edit::Draft => "Draft (empty clears)".to_owned(),
            }));
            let rows = chunks(&format!("{}_", self.input), width - 2);
            for row in rows.iter().skip(rows.len().saturating_sub(height - 5)) {
                lines.push(Line::raw(format!("> {row}")));
            }
            lines.push(Line::raw(self.notice));
            lines.push(Line::raw("Enter  Save locally    Esc  Cancel"));
            lines.push(Line::raw("No send. Keep secrets out."));
            return lines;
        }
        let unread = self.history.unread();
        let body = if let Some(item) = self.history.entries.get(self.index) {
            let kind = if item.owner.is_some() {
                "Task"
            } else {
                "Message"
            };
            lines.push(Line::raw(format!("{kind} #{}    Unread  {unread}", item.sequence)).bold());
            lines.push(Line::raw(
                item.owner
                    .map(|a| format!("Owner  {}", label(a)))
                    .unwrap_or_else(|| "Local note".into()),
            ));
            chunks(&item.text, width - 2)
        } else {
            lines.push(Line::raw(format!("No entries    Unread  {unread}")));
            lines.push(Line::raw(""));
            vec![]
        };
        let available = height - 8;
        let start = self.offset.get().min(body.len().saturating_sub(available));
        self.offset.set(start);
        for row in body.iter().skip(start).take(available) {
            lines.push(Line::raw(format!("| {row}")));
        }
        lines.resize(height - 5, Line::raw(""));
        let draft = &self.history.draft;
        let preview = chunks(draft, width - 9);
        lines.push(Line::raw(if draft.is_empty() {
            "Draft  -".to_owned()
        } else {
            format!(
                "Draft  {}{}",
                preview[0],
                if preview.len() > 1 { "…" } else { "" }
            )
        }));
        lines.push(if self.notice.is_empty() && body.len() > available {
            Line::raw(format!(
                "Lines {}-{} of {}",
                start + 1,
                start + available,
                body.len()
            ))
        } else {
            Line::raw(self.notice)
        });
        lines.push(Line::raw("m Message   k Task   d Draft"));
        lines.push(Line::raw("Up/Down Entry   r Mark all read"));
        lines.push(Line::raw("Left/Right Scroll   Esc Back   q Quit"));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_messages_wrap_on_graphemes_without_losing_text() {
        let text = "e\u{301}ab語".repeat(100);
        let rows = chunks(&text, 36);
        assert_eq!(rows.concat(), text);
        assert!(rows.iter().all(|row| Span::raw(row).width() <= 36));
    }
}
