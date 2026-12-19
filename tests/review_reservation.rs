use rusqlite::Connection;
use tempfile::tempdir;
use zerocode::{
    ledger::{Claim, Ledger, ReviewReservation, RunStore, StoreError},
    workflow::{Event::*, Revision, State},
};

const PATCH: Revision = Revision(9);

#[test]
fn a_transfer_reserves_exactly_one_reviewer_even_after_restart() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("run.db");
    let mut db = Ledger::open(&path).unwrap();
    let run = db.create_run().unwrap();
    assert_eq!(db.claim_writer(run), Ok(Claim::Reserved));
    db.record(run, 1, Proposed(PATCH)).unwrap();
    let mut other = Ledger::open(&path).unwrap();
    let first = std::thread::spawn(move || db.record(run, 2, TransferAllowed(PATCH)));
    let second = other.record(run, 2, TransferAllowed(PATCH));
    let results = [first.join().unwrap(), second];
    assert!(results.contains(&Ok(())));
    assert!(results.contains(&Err(StoreError::StaleRevision)));
    drop(other);
    let mut db = Ledger::open(&path).unwrap();
    assert_eq!(
        db.history(run).unwrap().state(),
        Some(State::Reviewing(PATCH))
    );
    assert_eq!(
        db.record(run, 3, TransferAllowed(PATCH)),
        Err(StoreError::InvalidTransition)
    );
    let sql = Connection::open(&path).unwrap();
    let count: i64 = sql
        .query_row(
            "SELECT count(*) FROM attempts a JOIN events e
        ON a.run_id=e.run_id AND a.id=e.attempt_id WHERE a.role='reviewer'
        AND a.reserved_turns=1 AND a.measured_usage IS NULL AND e.sequence=3",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
    assert_eq!(
        db.history(run).unwrap().reviewer(),
        Some(ReviewReservation::NeedsReconciliation)
    );
    db.record(run, 3, Cancel).unwrap();
    assert_eq!(
        db.history(run).unwrap().reviewer(),
        Some(ReviewReservation::NeedsReconciliation)
    );
    sql.execute_batch("UPDATE events SET attempt_id=(SELECT id FROM attempts WHERE role='writer') WHERE sequence=3").unwrap();
    assert!(matches!(db.history(run), Err(StoreError::Storage)));
}

#[test]
fn failed_transfer_rolls_back_the_review_reservation() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("run.db");
    let mut db = Ledger::open(&path).unwrap();
    let run = db.create_run().unwrap();
    assert_eq!(db.claim_writer(run), Ok(Claim::Reserved));
    db.record(run, 1, Proposed(PATCH)).unwrap();
    let sql = Connection::open(&path).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER reject_transfer BEFORE INSERT ON events
        BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
    )
    .unwrap();
    assert_eq!(
        db.record(run, 2, TransferAllowed(PATCH)),
        Err(StoreError::Storage)
    );
    assert_eq!(db.history(run).unwrap().revision(), 2);
    assert_eq!(
        sql.query_row("SELECT count(*) FROM attempts", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    sql.execute_batch("DROP TRIGGER reject_transfer").unwrap();
    db.record(run, 2, TransferAllowed(PATCH)).unwrap();
}

#[test]
fn upgrade_keeps_legacy_transfers_without_inventing_a_reservation() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("legacy.db");
    let sql = Connection::open(&path).unwrap();
    sql.execute_batch(include_str!("../migrations/001_dispatch.sql"))
        .unwrap();
    sql.execute_batch(include_str!("../migrations/002_history.sql"))
        .unwrap();
    sql.execute_batch(
        "INSERT INTO runs(id, revision) VALUES(1,3);
        INSERT INTO attempts(id,run_id,role,reserved_turns) VALUES(4,1,'writer',1);
        INSERT INTO events(run_id, sequence, attempt_id, kind, patch_revision) VALUES
        (1,1,4,'dispatch_intent',NULL),
        (1,2,NULL,'proposed',X'0000000000000009'),
        (1,3,NULL,'transfer_allowed',X'0000000000000009');",
    )
    .unwrap();
    let run = "1".parse().unwrap();
    let before = std::fs::read(&path).unwrap();
    let history = Ledger::open_existing(&path).unwrap().history(run).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), before);
    assert_eq!(history.reviewer(), None);
    let mut db = Ledger::open(&path).unwrap();
    let upgraded = db.history(run).unwrap();
    assert_eq!(upgraded.events(), history.events());
    assert_eq!(upgraded.reviewer(), None);
    assert_eq!(upgraded.state(), Some(State::Reviewing(PATCH)));
    assert_eq!(
        db.record(run, 3, TransferAllowed(PATCH)),
        Err(StoreError::InvalidTransition)
    );
    assert_eq!(
        sql.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        7
    );
    assert_eq!(
        sql.query_row("SELECT count(*) FROM attempts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}
