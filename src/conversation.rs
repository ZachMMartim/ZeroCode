use crate::session::{ProfileId, ProjectId, SessionError, ThreadId};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Conversation {
    pub entries: Vec<Entry>,
    pub draft: String,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub sequence: u64,
    pub text: String,
    /// A task keeps its original owner even when the selected agent changes.
    pub owner: Option<ProfileId>,
    pub unread: bool,
}

impl Conversation {
    pub fn unread(&self) -> usize {
        self.entries.iter().filter(|e| e.unread).count()
    }
}

/// Store only visible text that the user chose to keep.
pub trait ConversationStore {
    fn conversation(
        &self,
        project: ProjectId,
        thread: ThreadId,
    ) -> Result<Conversation, SessionError>;
    /// Pass an empty string to clear the draft.
    fn save_draft(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        text: &str,
    ) -> Result<(), SessionError>;
    fn append_message(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        text: &str,
    ) -> Result<(), SessionError>;
    fn append_task(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        owner: ProfileId,
        text: &str,
    ) -> Result<(), SessionError>;
    /// Mark only the entries through the last sequence the reader saw.
    fn mark_read(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        through: u64,
    ) -> Result<(), SessionError>;
}

pub(crate) fn check_text(text: &str) -> Result<(), SessionError> {
    if text.len() > 4096
        || text.trim().is_empty()
        || text
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err(SessionError::Storage);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_text_is_bounded_and_single_line() {
        for text in [
            "",
            "  ",
            "\x1b[2J",
            "a\nb",
            "\u{202e}spoof",
            &"é".repeat(2049),
        ] {
            assert!(check_text(text).is_err());
        }
        assert!(check_text(&"é".repeat(2048)).is_ok());
    }
}
