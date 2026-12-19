use tempfile::tempdir;
use zerocode::{
    ledger::{Claim, DispatchState, Ledger, RunStore, StoreError},
    provider::Role,
    workflow::{Event, Revision, State},
};

fn reply_contract(store: &mut dyn RunStore, role: Role) {
    let run = store.create_run().unwrap();
    assert_eq!(
        store.claim_initial(run, Role::Reviewer),
        Err(StoreError::InvalidTransition)
    );
    assert_eq!(store.claim_initial(run, role), Ok(Claim::Reserved));
    assert_eq!(store.claim_writer(run), Ok(Claim::AlreadyReserved));
    assert_eq!(store.writer_state(run), Ok(DispatchState::NotAssigned));
    assert_eq!(
        store.record(run, 1, Event::Proposed(Revision(1))),
        Err(StoreError::InvalidTransition)
    );
    assert_eq!(
        store.record(run, 1, Event::TransferAllowed(Revision(1))),
        Err(StoreError::InvalidTransition)
    );
    assert_eq!(store.history(run).unwrap().state(), Some(State::Responding));
    store.record(run, 1, Event::ReplyReceived).unwrap();
    assert_eq!(
        store.record(run, 2, Event::ReplyReceived),
        Err(StoreError::InvalidTransition)
    );
}

#[test]
fn non_writing_roles_reopen_without_a_writer_or_review() {
    for role in [Role::Coordinator, Role::Consultant] {
        let dir = tempdir().unwrap();
        let path = dir.path().join("roles.db");
        let mut db = Ledger::open(&path).unwrap();
        reply_contract(&mut db, role);
        drop(db);
        let mut db = Ledger::open(&path).unwrap();
        let run = "1".parse().unwrap();
        let history = db.history(run).unwrap();
        assert_eq!(history.initial_role(), Some(role));
        assert_eq!(history.events(), &[Event::ReplyReceived]);
        assert_eq!(history.state(), Some(State::Answered));
        assert_eq!(history.reviewer(), None);
        assert_eq!(db.claim_initial(run, role), Ok(Claim::AlreadyReserved));
    }
}

#[test]
fn writer_and_consultant_compete_for_one_initial_turn() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("roles.db");
    let mut a = Ledger::open(&path).unwrap();
    let mut b = Ledger::open(&path).unwrap();
    let run = a.create_run().unwrap();
    let writer = std::thread::spawn(move || a.claim_writer(run).unwrap());
    let consultant = b.claim_initial(run, Role::Consultant).unwrap();
    let role = match (writer.join().unwrap(), consultant) {
        (Claim::Reserved, Claim::AlreadyReserved) => Role::Worker,
        (Claim::AlreadyReserved, Claim::Reserved) => Role::Consultant,
        _ => panic!("expected one reservation"),
    };
    drop(b);
    let mut db = Ledger::open(&path).unwrap();
    assert_eq!(db.history(run).unwrap().initial_role(), Some(role));
    db.record(run, 1, Event::Cancel).unwrap();
    assert_eq!(db.history(run).unwrap().initial_role(), Some(role));
    assert_eq!(db.claim_writer(run), Ok(Claim::AlreadyReserved));
}

#[test]
fn upgrade_preserves_both_schema_three_reservations() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old.db");
    let sql = rusqlite::Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_dispatch.sql"),
        include_str!("../migrations/002_history.sql"),
        include_str!("../migrations/003_review.sql"),
    ] {
        sql.execute_batch(migration).unwrap();
    }
    sql.execute_batch(
        "INSERT INTO runs(id,revision) VALUES(1,3);
         INSERT INTO attempts(id,run_id,role,reserved_turns) VALUES
         (4,1,'writer',1),(7,1,'reviewer',1);
         INSERT INTO events(run_id,sequence,attempt_id,kind,patch_revision) VALUES
         (1,1,4,'dispatch_intent',NULL),
         (1,2,NULL,'proposed',X'0000000000000009'),
         (1,3,7,'review_reserved',X'0000000000000009');",
    )
    .unwrap();
    let run = "1".parse().unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let old = Ledger::open_existing(&path).unwrap().history(run).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let history = Ledger::open(&path).unwrap().history(run).unwrap();
    assert_eq!(history.initial_role(), Some(Role::Worker));
    assert_eq!(history.state(), Some(State::Reviewing(Revision(9))));
    assert_eq!(history.events(), old.events());
    assert!(history.reviewer().is_some());
    assert_eq!(history.reviewer(), old.reviewer());
    let ids: (i64, i64) = sql
        .query_row(
            "SELECT min(attempt_id),max(attempt_id) FROM events",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(ids, (4, 7));
}
