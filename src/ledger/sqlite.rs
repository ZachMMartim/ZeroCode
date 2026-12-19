mod conversation;
mod history;
mod project;
mod recovery;
mod sessions;
use super::{Claim, DispatchState, Event, History, Role, RunId, RunStore, State, StoreError};
use rusqlite::{Connection, OpenFlags, Result, TransactionBehavior};
use std::{path::Path, time::Duration};

pub struct Ledger(Connection);

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("could not open or initialize the ledger")]
    Database(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("SQLite foreign key enforcement is unavailable")]
    ForeignKeysDisabled,
    #[error("unsupported ledger schema version {0}")]
    UnsupportedVersion(i64),
    #[error("the selected database is not a ZeroCode ledger")]
    WrongDatabase,
}

impl From<rusqlite::Error> for OpenError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Database(Box::new(error))
    }
}

impl Ledger {
    /// Open or create the database in a caller-provided private state directory.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let db = Connection::open(path)?;
        Self::configure(db, true)
    }

    /// Inspect a saved run without creating a file or applying migrations.
    /// Accept a literal path from the host, never a SQLite URI.
    pub fn open_existing(path: &Path) -> Result<Self, OpenError> {
        let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Self::configure(db, false)
    }

    fn configure(mut db: Connection, initialize: bool) -> Result<Self, OpenError> {
        db.busy_timeout(Duration::from_secs(3))?;
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")?;
        let enabled: bool = db.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if !enabled {
            return Err(OpenError::ForeignKeysDisabled);
        }
        let behavior = if initialize {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        };
        let tx = db.transaction_with_behavior(behavior)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app_id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        match (version, app_id) {
            (0, 0) if initialize => {
                let occupied: bool =
                    tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                        r.get(0)
                    })?;
                if occupied {
                    return Err(OpenError::WrongDatabase);
                }
                tx.execute_batch(include_str!("../../migrations/001_dispatch.sql"))?;
            }
            (1..=7, 0x5A434F44) => (),
            (0..=7, _) => return Err(OpenError::WrongDatabase),
            _ => return Err(OpenError::UnsupportedVersion(version)),
        }
        if initialize && version < 2 {
            tx.execute_batch(include_str!("../../migrations/002_history.sql"))?;
        }
        if initialize && version < 3 {
            tx.execute_batch(include_str!("../../migrations/003_review.sql"))?;
        }
        if initialize && version < 4 {
            tx.execute_batch(include_str!("../../migrations/004_initial_role.sql"))?;
        }
        if initialize && version < 5 {
            tx.execute_batch(include_str!("../../migrations/005_sessions.sql"))?;
        }
        if initialize && version < 6 {
            tx.execute_batch(include_str!("../../migrations/006_focus.sql"))?;
        }
        if initialize && version < 7 {
            tx.execute_batch(include_str!("../../migrations/007_conversation.sql"))?;
            tx.execute_batch(include_str!("../../migrations/007_recovery.sql"))?;
            tx.execute_batch(include_str!("../../migrations/007_projects.sql"))?;
        }
        tx.commit()?;
        Ok(Self(db))
    }

    pub fn create_run(&self) -> Result<RunId, StoreError> {
        self.0.execute("INSERT INTO runs DEFAULT VALUES", [])?;
        Ok(RunId(self.0.last_insert_rowid()))
    }

    pub fn writer_state(&self, run: RunId) -> Result<DispatchState, StoreError> {
        Ok(self.history(run)?.writer_state())
    }

    /// The first transition reserves the writer and records intent atomically.
    /// Only return a fresh claim after a successful commit.
    pub fn claim_writer(&mut self, run: RunId) -> Result<Claim, StoreError> {
        self.claim_initial(run, Role::Worker)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        match error {
            rusqlite::Error::QueryReturnedNoRows => Self::RunNotFound,
            _ => Self::Storage,
        }
    }
}

impl RunStore for Ledger {
    fn history(&self, run: RunId) -> Result<History, StoreError> {
        let tx = self.0.unchecked_transaction()?;
        let snapshot = history::load(&tx, run)?;
        tx.commit()?;
        Ok(snapshot)
    }

    fn record(&mut self, run: RunId, expected: i64, event: Event) -> Result<(), StoreError> {
        history::append(&mut self.0, run, expected, event)
    }

    fn create_run(&self) -> Result<RunId, StoreError> {
        Ledger::create_run(self)
    }

    fn writer_state(&self, run: RunId) -> Result<DispatchState, StoreError> {
        Ledger::writer_state(self, run)
    }

    fn claim_initial(&mut self, run: RunId, role: Role) -> Result<Claim, StoreError> {
        let role = match role {
            Role::Worker => "writer",
            Role::Consultant => "consultant",
            Role::Coordinator => "coordinator",
            Role::Reviewer => return Err(StoreError::InvalidTransition),
        };
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let changed = tx.execute(
            "UPDATE runs SET revision = 1 WHERE id = ?1 AND revision = 0",
            [run.0],
        )?;
        if changed == 0 {
            // A missing run is an error, not a duplicate claim.
            tx.query_row(
                "SELECT id FROM attempts WHERE run_id = ?1 AND role <> 'reviewer'",
                [run.0],
                |_| Ok(()),
            )?;
            return Ok(Claim::AlreadyReserved);
        }
        tx.execute(
            "INSERT INTO attempts (run_id, role, reserved_turns) VALUES (?1, ?2, 1)",
            rusqlite::params![run.0, role],
        )?;
        tx.execute(
            "INSERT INTO events (run_id, sequence, attempt_id, kind)
             VALUES (?1, 1, ?2, 'dispatch_intent')",
            [run.0, tx.last_insert_rowid()],
        )?;
        tx.commit()?;
        Ok(Claim::Reserved)
    }

    fn claim_writer(&mut self, run: RunId) -> Result<Claim, StoreError> {
        Ledger::claim_writer(self, run)
    }
}
