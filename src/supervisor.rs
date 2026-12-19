//! Validate one child output stream. Only the host can report completion.

use crate::provider::{AdapterError, MAX_RECORD_BYTES, PreparedTurn, ProviderEvent};

const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completion {
    /// Both readers reached EOF, the child exited successfully, and cleanup finished.
    CleanExit,
    ExitFailure,
    Cancelled,
    Incomplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum OutputError {
    #[error("combined child output exceeds 8 MiB")]
    TotalLimit,
    #[error(transparent)]
    Record(#[from] AdapterError),
    #[error("provider reported failure")]
    ProviderFailed,
    #[error("provider sent multiple replies")]
    DuplicateReply,
    #[error("provider sent no reply")]
    MissingReply,
    #[error("the child did not finish normally")]
    UncleanExit,
}

/// Feed both pipes to one owner. After an error, drain or stop the child separately.
/// The first error invalidates the whole turn, including any earlier reply.
pub struct TurnOutput {
    turn: PreparedTurn,
    remaining: usize,
    record: Vec<u8>,
    reply: Option<String>,
    status: Result<(), OutputError>,
}

impl TurnOutput {
    pub fn new(turn: PreparedTurn) -> Self {
        Self {
            turn,
            remaining: MAX_OUTPUT_BYTES,
            record: Vec::new(),
            reply: None,
            status: Ok(()),
        }
    }

    fn charge(&mut self, size: usize) -> Result<(), OutputError> {
        self.status?;
        let Some(remaining) = self.remaining.checked_sub(size) else {
            self.status = Err(OutputError::TotalLimit);
            return self.status;
        };
        self.remaining = remaining;
        Ok(())
    }

    /// Count diagnostics without retaining or decoding their contents.
    pub fn stderr(&mut self, bytes: &[u8]) -> Result<(), OutputError> {
        self.charge(bytes.len())
    }

    pub fn stdout(&mut self, bytes: &[u8]) -> Result<(), OutputError> {
        self.charge(bytes.len())?;
        self.status = self.feed(bytes);
        self.status
    }

    fn feed(&mut self, bytes: &[u8]) -> Result<(), OutputError> {
        for &byte in bytes {
            if byte == b'\n' {
                if self.record.last() == Some(&b'\r') {
                    self.record.pop();
                }
                self.decode_record()?;
            } else {
                // Allow one pending CR after a full record in case LF arrives next.
                if self.record.len() > MAX_RECORD_BYTES
                    || (self.record.len() == MAX_RECORD_BYTES && byte != b'\r')
                {
                    return Err(AdapterError::FrameTooLarge.into());
                }
                self.record.push(byte);
            }
        }
        Ok(())
    }

    fn decode_record(&mut self) -> Result<(), OutputError> {
        let event = self.turn.decode(&self.record)?;
        self.record.clear();
        match event {
            ProviderEvent::Ignored | ProviderEvent::Progress => Ok(()),
            ProviderEvent::Failed => Err(OutputError::ProviderFailed),
            ProviderEvent::Reply(_) if self.reply.is_some() => Err(OutputError::DuplicateReply),
            ProviderEvent::Reply(text) => {
                self.reply = Some(text);
                Ok(())
            }
        }
    }

    /// A final record can end at EOF. The adapter must still validate it.
    /// The returned text is untrusted and grants no permissions.
    pub fn finish(mut self, end: Completion) -> Result<String, OutputError> {
        self.status?;
        if end != Completion::CleanExit {
            return Err(OutputError::UncleanExit);
        }
        if !self.record.is_empty() {
            self.decode_record()?;
        }
        self.reply.ok_or(OutputError::MissingReply)
    }
}
