//! Pure transitions for a proposal, review, or standalone reply.
//! The host assigns revisions and supplies consent. Provider text never enters this API.

use serde::Serialize;

/// Identifies a particular snapshot within one task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Revision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    NoFindings,
    ChangesRequested,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Writing,
    Responding,
    Answered,
    AwaitingConsent(Revision),
    Reviewing(Revision),
    Reviewed(Revision, Verdict),
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    Proposed(Revision),
    TransferAllowed(Revision),
    Reported(Revision, Verdict),
    Cancel,
    ReplyReceived,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    WrongStage,
    StaleRevision,
}

impl State {
    pub fn initial(role: crate::provider::Role) -> Option<Self> {
        use crate::provider::Role;
        match role {
            Role::Worker => Some(Self::Writing),
            Role::Consultant | Role::Coordinator => Some(Self::Responding),
            Role::Reviewer => None,
        }
    }

    /// The caller checks the source of each event before applying these ordering rules.
    pub fn apply(self, event: Event) -> Result<Self, Rejection> {
        use Event::*;
        use State::*;

        match (self, event) {
            (Responding, ReplyReceived) => Ok(Answered),
            (Writing, Proposed(id)) => Ok(AwaitingConsent(id)),
            (AwaitingConsent(id), TransferAllowed(seen)) if id == seen => Ok(Reviewing(id)),
            (Reviewing(id), Reported(seen, verdict)) if id == seen => Ok(Reviewed(id, verdict)),
            (AwaitingConsent(_), TransferAllowed(_)) | (Reviewing(_), Reported(_, _)) => {
                Err(Rejection::StaleRevision)
            }
            (Responding | Writing | AwaitingConsent(_) | Reviewing(_), Cancel) => Ok(Cancelled),
            _ => Err(Rejection::WrongStage),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Event::*, Rejection::*, State::*, Verdict::*, *};

    const PATCH: Revision = Revision(1);
    const OTHER: Revision = Revision(2);

    #[test]
    fn a_standalone_reply_cannot_propose_edits_or_authorize_review() {
        assert_eq!(Responding.apply(Proposed(PATCH)), Err(WrongStage));
        assert_eq!(Responding.apply(TransferAllowed(PATCH)), Err(WrongStage));
        assert_eq!(Writing.apply(ReplyReceived), Err(WrongStage));
        assert_eq!(Responding.apply(ReplyReceived), Ok(Answered));
        assert_eq!(Answered.apply(ReplyReceived), Err(WrongStage));
        assert_eq!(Responding.apply(Cancel), Ok(Cancelled));
        assert_eq!(Cancelled.apply(ReplyReceived), Err(WrongStage));
    }

    #[test]
    fn review_cannot_skip_or_reuse_transfer_consent() {
        let waiting = Writing.apply(Proposed(PATCH)).unwrap();
        assert_eq!(waiting.apply(Reported(PATCH, NoFindings)), Err(WrongStage));
        assert_eq!(waiting.apply(TransferAllowed(OTHER)), Err(StaleRevision));
        let active = waiting.apply(TransferAllowed(PATCH)).unwrap();
        assert_eq!(active.apply(TransferAllowed(PATCH)), Err(WrongStage));
        assert_eq!(
            active.apply(Reported(OTHER, NoFindings)),
            Err(StaleRevision)
        );
    }

    #[test]
    fn cancellation_prevents_late_delivery() {
        for state in [Writing, AwaitingConsent(PATCH), Reviewing(PATCH)] {
            assert_eq!(state.apply(Cancel), Ok(Cancelled));
        }
        assert_eq!(
            Cancelled.apply(Reported(PATCH, NoFindings)),
            Err(WrongStage)
        );
    }

    #[test]
    fn neither_verdict_can_trigger_another_turn() {
        for verdict in [NoFindings, ChangesRequested] {
            let done = Reviewing(PATCH).apply(Reported(PATCH, verdict)).unwrap();
            assert_eq!(done, Reviewed(PATCH, verdict));
            for event in [
                Proposed(OTHER),
                TransferAllowed(PATCH),
                Reported(PATCH, verdict),
                Cancel,
                ReplyReceived,
            ] {
                assert_eq!(done.apply(event), Err(WrongStage));
            }
        }
    }
}
