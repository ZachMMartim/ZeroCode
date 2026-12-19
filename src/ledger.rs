//! Durable turn reservations. A recorded intent survives a crash before launch.
//! No process, provider payload, or secret enters this module.

use crate::provider::Role;
use crate::workflow::{Event, State};
mod sqlite;

pub use sqlite::{Ledger, OpenError};

/// Local to one ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(i64);

#[derive(Debug, thiserror::Error)]
#[error("expected a positive decimal run ID without leading zeros")]
pub struct InvalidRunId;

impl std::str::FromStr for RunId {
    type Err = InvalidRunId;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if !matches!(text.as_bytes().first(), Some(b'1'..=b'9')) {
            return Err(InvalidRunId);
        }
        text.parse().map(Self).map_err(|_| InvalidRunId)
    }
}

impl std::fmt::Display for RunId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DispatchState {
    Ready,
    /// The child may or may not have started. Never retry automatically.
    NeedsReconciliation,
    ProposalRecorded,
    NotAssigned,
}

#[derive(Debug, PartialEq, Eq)]
#[must_use = "only a fresh reservation permits dispatch"]
pub enum Claim {
    Reserved,
    AlreadyReserved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("run not found")]
    RunNotFound,
    #[error("the run changed since the last read")]
    StaleRevision,
    #[error("the event does not match the workflow state or patch")]
    InvalidTransition,
    #[error("the ledger operation failed")]
    Storage,
}

/// The controller decides whether to launch a writer. The store records intent.
pub trait RunStore {
    fn history(&self, run: RunId) -> Result<History, StoreError>;
    /// Recording an allowed transfer reserves one reviewer turn in the same commit.
    /// The caller supplies the decision. This operation never starts a process.
    fn record(&mut self, run: RunId, expected: i64, event: Event) -> Result<(), StoreError>;
    fn create_run(&self) -> Result<RunId, StoreError>;
    fn writer_state(&self, run: RunId) -> Result<DispatchState, StoreError>;

    /// Reserve the first turn once. Reviewers enter only through a transfer.
    fn claim_initial(&mut self, run: RunId, role: Role) -> Result<Claim, StoreError>;

    /// Commit the reservation and its event together before returning Reserved.
    /// A duplicate or an error never authorizes a launch.
    fn claim_writer(&mut self, run: RunId) -> Result<Claim, StoreError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewReservation {
    NeedsReconciliation,
    Reported,
}

/// Revision one records dispatch intent. Later revisions record workflow events.
/// Replaying a transfer decision never grants permission to send another request.
#[derive(Default)]
pub struct History {
    initial: Option<Role>,
    reviewer_reserved: bool,
    state: Option<State>,
    events: Vec<Event>,
}

impl History {
    pub fn revision(&self) -> i64 {
        i64::from(self.state.is_some()) + self.events.len() as i64
    }

    /// Older histories can include a transfer without a reviewer reservation.
    pub fn reviewer(&self) -> Option<ReviewReservation> {
        self.reviewer_reserved.then_some(match self.state {
            Some(State::Reviewed(_, _)) => ReviewReservation::Reported,
            _ => ReviewReservation::NeedsReconciliation,
        })
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn initial_role(&self) -> Option<Role> {
        self.initial
    }

    /// None means no initial reservation exists.
    pub fn state(&self) -> Option<State> {
        self.state
    }

    fn advance(&mut self, event: Event) -> Result<(), StoreError> {
        let state = self.state.ok_or(StoreError::InvalidTransition)?;
        self.state = Some(
            state
                .apply(event)
                .map_err(|_| StoreError::InvalidTransition)?,
        );
        self.events.push(event);
        Ok(())
    }

    fn writer_state(&self) -> DispatchState {
        if matches!(self.initial, Some(Role::Consultant | Role::Coordinator)) {
            return DispatchState::NotAssigned;
        }
        match (self.state, self.events.first()) {
            (None, _) => DispatchState::Ready,
            (_, Some(Event::Proposed(_))) => DispatchState::ProposalRecorded,
            _ => DispatchState::NeedsReconciliation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_reviewer_reservation_stays_uncertain_after_cancellation() {
        use crate::provider::Role;
        use crate::workflow::Revision;
        let mut history = History {
            state: Some(State::Reviewing(Revision(1))),
            initial: Some(Role::Worker),
            reviewer_reserved: true,
            events: vec![
                Event::Proposed(Revision(1)),
                Event::TransferAllowed(Revision(1)),
            ],
        };
        history.advance(Event::Cancel).unwrap();
        assert_eq!(
            history.reviewer(),
            Some(ReviewReservation::NeedsReconciliation)
        );
        assert_eq!(history.writer_state(), DispatchState::ProposalRecorded);
    }

    #[test]
    fn cancellation_alone_cannot_confirm_a_writer_stopped() {
        let mut history = History {
            state: Some(State::Writing),
            initial: Some(Role::Worker),
            reviewer_reserved: false,
            events: vec![],
        };
        history.advance(Event::Cancel).unwrap();
        assert_eq!(history.writer_state(), DispatchState::NeedsReconciliation);
        assert_eq!(history.state(), Some(State::Cancelled));
    }
}
