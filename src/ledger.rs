//! Durable writer admission. A recorded intent survives a crash before launch.
//! No process, provider payload, or secret enters this module.

mod sqlite;

pub use sqlite::{Ledger, OpenError};

/// Local to one ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunId(i64);

#[derive(Debug, PartialEq, Eq)]
pub enum DispatchState {
    Ready,
    /// The child may or may not have started. Never retry automatically.
    NeedsReconciliation,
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
    #[error("the ledger operation failed")]
    Storage,
}

/// The controller decides whether to launch a writer. The store records intent.
pub trait RunStore {
    fn create_run(&self) -> Result<RunId, StoreError>;
    fn writer_state(&self, run: RunId) -> Result<DispatchState, StoreError>;

    /// Commit the reservation and its event together before returning Reserved.
    /// A duplicate or an error never authorizes a launch.
    fn claim_writer(&mut self, run: RunId) -> Result<Claim, StoreError>;
}
