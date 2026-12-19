use std::sync::{Arc, Barrier};
use std::thread;

use rusqlite::Connection;
use tempfile::tempdir;
use zerocode::ledger::{Claim, DispatchState, Ledger, OpenError};

#[test]
fn committed_intent_blocks_a_second_dispatch_after_restart() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let mut ledger = Ledger::open(&path).unwrap();
    let run = ledger.create_run().unwrap();
    assert_eq!(ledger.writer_state(run).unwrap(), DispatchState::Ready);
    assert_eq!(ledger.claim_writer(run).unwrap(), Claim::Reserved);
    drop(ledger); // The process disappears before recording a child.

    let mut reopened = Ledger::open(&path).unwrap();
    assert_eq!(
        reopened.writer_state(run).unwrap(),
        DispatchState::NeedsReconciliation
    );
    assert_eq!(reopened.claim_writer(run).unwrap(), Claim::AlreadyReserved);
    drop(reopened);
    let db = Connection::open(path).unwrap();
    let counts: (i64, i64, i64) = db
        .query_row(
            "SELECT reserved_turns, measured_usage IS NULL, (SELECT count(*) FROM events)
         FROM attempts",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(counts, (1, 1, 1));
}

#[test]
fn failed_event_insert_rolls_back_the_entire_claim() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let mut ledger = Ledger::open(&path).unwrap();
    let run = ledger.create_run().unwrap();
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER reject_event BEFORE INSERT ON events
        BEGIN SELECT RAISE(ABORT, 'injected failure'); END;",
    )
    .unwrap();
    assert!(ledger.claim_writer(run).is_err());
    drop(ledger);
    db.execute_batch("DROP TRIGGER reject_event").unwrap();
    let mut reopened = Ledger::open(&path).unwrap();
    assert_eq!(reopened.writer_state(run).unwrap(), DispatchState::Ready);
    assert_eq!(reopened.claim_writer(run).unwrap(), Claim::Reserved);
}

#[test]
fn exactly_one_connection_can_reserve_the_turn() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let first = Ledger::open(&path).unwrap();
    let run = first.create_run().unwrap();
    let other = Ledger::open(&path).unwrap();
    let start = Arc::new(Barrier::new(2));
    let threads = [first, other].map(|mut ledger| {
        let start = start.clone();
        thread::spawn(move || {
            start.wait();
            ledger.claim_writer(run).unwrap()
        })
    });
    let results = threads.map(|t| t.join().unwrap());
    assert!(results.contains(&Claim::Reserved));
    assert!(results.contains(&Claim::AlreadyReserved));
}

#[test]
fn opening_a_newer_schema_preserves_its_version() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("PRAGMA user_version = 99").unwrap();
    assert!(matches!(
        Ledger::open(&path),
        Err(OpenError::UnsupportedVersion(99))
    ));
    assert!(matches!(
        Ledger::open_existing(&path),
        Err(OpenError::UnsupportedVersion(99))
    ));
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 99);
}

#[test]
fn unrelated_databases_are_not_migrated() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("other.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE unrelated(id INTEGER)")
        .unwrap();
    assert!(matches!(Ledger::open(&path), Err(OpenError::WrongDatabase)));
    assert!(matches!(
        Ledger::open_existing(&path),
        Err(OpenError::WrongDatabase)
    ));
    let count: i64 = db
        .query_row("SELECT count(*) FROM sqlite_schema", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 1);
}
