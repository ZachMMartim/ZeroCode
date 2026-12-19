use tempfile::tempdir;
use zerocode::{
    ledger::{Claim, DispatchState, Ledger, ReviewReservation, RunStore, StoreError},
    workflow::{Event::*, Revision, State, Verdict::*},
};

#[test]
fn reopen_each_step_without_repeating_or_approving_the_review() {
    for verdict in [ChangesRequested, NoFindings] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("run.db");
        let mut db = Ledger::open(&path).unwrap();
        let run = db.create_run().unwrap();
        let patch = Revision(u64::MAX);
        let steps = [
            Proposed(patch),
            TransferAllowed(patch),
            Reported(patch, verdict),
        ];
        assert_eq!(db.history(run).unwrap().revision(), 0);
        assert_eq!(db.claim_writer(run).unwrap(), Claim::Reserved);
        drop(db);
        for (index, step) in steps.into_iter().enumerate() {
            let mut db = Ledger::open(&path).unwrap();
            let store: &mut dyn RunStore = &mut db;
            let revision = index as i64 + 1;
            store.record(run, revision, step).unwrap();
            assert_eq!(
                store.record(run, revision, step),
                Err(StoreError::StaleRevision)
            );
            drop(db);
            let reader = Ledger::open_existing(&path).unwrap();
            let history = reader.history(run).unwrap();
            assert_eq!(history.revision(), revision + 1);
            assert_eq!(history.events(), &steps[..=index]);
            assert_eq!(
                history.reviewer(),
                match index {
                    0 => None,
                    1 => Some(ReviewReservation::NeedsReconciliation),
                    _ => Some(ReviewReservation::Reported),
                }
            );
            assert_eq!(
                reader.writer_state(run),
                Ok(DispatchState::ProposalRecorded)
            );
        }
        let mut db = Ledger::open(&path).unwrap();
        assert_eq!(
            db.history(run).unwrap().state(),
            Some(State::Reviewed(patch, verdict))
        );
        assert_eq!(db.claim_writer(run), Ok(Claim::AlreadyReserved));
    }
}

#[test]
fn reject_out_of_order_and_mismatched_steps_without_advancing() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("run.db");
    let mut db = Ledger::open(&path).unwrap();
    let run = db.create_run().unwrap();
    assert_eq!(
        db.record(run, 0, Proposed(Revision(1))),
        Err(StoreError::InvalidTransition)
    );
    assert_eq!(db.claim_writer(run), Ok(Claim::Reserved));
    assert_eq!(
        db.record(run, 1, Reported(Revision(1), NoFindings)),
        Err(StoreError::InvalidTransition)
    );
    db.record(run, 1, Proposed(Revision(1))).unwrap();
    assert_eq!(
        db.record(run, 2, TransferAllowed(Revision(2))),
        Err(StoreError::InvalidTransition)
    );
    db.record(run, 2, Cancel).unwrap();
    assert_eq!(db.history(run).unwrap().state(), Some(State::Cancelled));
}

#[test]
fn migration_keeps_old_dispatch_uncertain_and_read_only_open_skips_upgrade() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old.db");
    let old = rusqlite::Connection::open(&path).unwrap();
    old.execute_batch(include_str!("../migrations/001_dispatch.sql"))
        .unwrap();
    old.execute_batch(
        "INSERT INTO runs(id,revision) VALUES (42,1);
        INSERT INTO attempts(id,run_id,role,reserved_turns) VALUES (8,42,'writer',1);
        INSERT INTO events(run_id,sequence,attempt_id,kind) VALUES (42,1,8,'dispatch_intent');",
    )
    .unwrap();
    drop(old);
    let id = "42".parse().unwrap();
    let before = std::fs::read(&path).unwrap();
    assert_eq!(
        Ledger::open_existing(&path)
            .unwrap()
            .history(id)
            .unwrap()
            .revision(),
        1
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    let mut db = Ledger::open(&path).unwrap();
    assert_eq!(db.writer_state(id), Ok(DispatchState::NeedsReconciliation));
    assert_eq!(db.claim_writer(id), Ok(Claim::AlreadyReserved));
    db.record(id, 1, Proposed(Revision(11))).unwrap();
    assert_eq!(db.history(id).unwrap().revision(), 2);
}

#[test]
fn failed_append_rolls_back_and_missing_events_block_recovery() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("run.db");
    let mut db = Ledger::open(&path).unwrap();
    let run = db.create_run().unwrap();
    assert_eq!(db.claim_writer(run), Ok(Claim::Reserved));
    let fault = rusqlite::Connection::open(&path).unwrap();
    fault
        .execute_batch(
            "CREATE TRIGGER reject_step BEFORE INSERT ON events
        BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    assert_eq!(
        db.record(run, 1, Proposed(Revision(1))),
        Err(StoreError::Storage)
    );
    assert_eq!(db.history(run).unwrap().revision(), 1);
    fault.execute_batch("DROP TRIGGER reject_step").unwrap();
    db.record(run, 1, Proposed(Revision(1))).unwrap();
    fault
        .execute_batch("DELETE FROM events WHERE sequence=1")
        .unwrap();
    assert_eq!(db.writer_state(run), Err(StoreError::Storage));
    assert_eq!(db.record(run, 2, Cancel), Err(StoreError::Storage));
}
