//! Durable writer admission. A recorded intent survives a crash before launch.
//! No process, provider payload, or secret enters this module.

use rusqlite::{Connection, Result, TransactionBehavior};
use std::{path::Path, time::Duration};

pub struct Ledger(Connection);

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("SQLite could not open or initialize the ledger")]
    Database(#[from] rusqlite::Error),
    #[error("SQLite foreign key enforcement is unavailable")]
    ForeignKeysDisabled,
    #[error("unsupported ledger schema version {0}")]
    UnsupportedVersion(i64),
    #[error("the selected database is not a ZeroCode ledger")]
    WrongDatabase,
}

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

impl Ledger {
    /// Open or create the database in a caller-provided private state directory.
    /// The CLI does not yet select or provision that directory.
    pub fn open(path: &Path) -> Result<Self, OpenError> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(3))?;
        db.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")?;
        let enabled: bool = db.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
        if !enabled {
            return Err(OpenError::ForeignKeysDisabled);
        }
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let app_id: i64 = tx.query_row("PRAGMA application_id", [], |r| r.get(0))?;
        match (version, app_id) {
            (0, 0) => {
                let occupied: bool =
                    tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                        r.get(0)
                    })?;
                if occupied {
                    return Err(OpenError::WrongDatabase);
                }
                tx.execute_batch(include_str!("../migrations/001_dispatch.sql"))?;
            }
            (1, 0x5A434F44) => (),
            (0 | 1, _) => return Err(OpenError::WrongDatabase),
            _ => return Err(OpenError::UnsupportedVersion(version)),
        }
        tx.commit()?;
        Ok(Self(db))
    }

    pub fn create_run(&self) -> Result<RunId> {
        self.0.execute("INSERT INTO runs DEFAULT VALUES", [])?;
        Ok(RunId(self.0.last_insert_rowid()))
    }

    pub fn writer_state(&self, run: RunId) -> Result<DispatchState> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM attempts WHERE run_id = runs.id AND role = 'writer')
             FROM runs WHERE id = ?1",
            [run.0],
            |row| {
                Ok(if row.get::<_, bool>(0)? {
                    DispatchState::NeedsReconciliation
                } else {
                    DispatchState::Ready
                })
            },
        )
    }

    /// The first transition reserves the writer and records intent atomically.
    /// Only return a fresh claim after a successful commit.
    pub fn claim_writer(&mut self, run: RunId) -> Result<Claim> {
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
                "SELECT id FROM attempts WHERE run_id = ?1 AND role = 'writer'",
                [run.0],
                |_| Ok(()),
            )?;
            return Ok(Claim::AlreadyReserved);
        }
        tx.execute(
            "INSERT INTO attempts (run_id, role, reserved_turns) VALUES (?1, 'writer', 1)",
            [run.0],
        )?;
        tx.execute(
            "INSERT INTO events (run_id, sequence, attempt_id, kind)
             VALUES (?1, 1, ?2, 'dispatch_intent')",
            [run.0, tx.last_insert_rowid()],
        )?;
        tx.commit()?;
        Ok(Claim::Reserved)
    }
}
