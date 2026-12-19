use tempfile::tempdir;
use zerocode::ledger::{Claim, DispatchState, Ledger, RunStore, StoreError};

fn reservation_contract(store: &mut dyn RunStore) {
    let run = store.create_run().unwrap();
    assert_eq!(store.writer_state(run), Ok(DispatchState::Ready));
    assert_eq!(store.claim_writer(run), Ok(Claim::Reserved));
    assert_eq!(store.claim_writer(run), Ok(Claim::AlreadyReserved));
    assert_eq!(
        store.writer_state(run),
        Ok(DispatchState::NeedsReconciliation)
    );
    let other = store.create_run().unwrap();
    assert_eq!(store.writer_state(other), Ok(DispatchState::Ready));
}

#[test]
fn sqlite_obeys_the_reservation_contract() {
    let dir = tempdir().unwrap();
    let mut ledger = Ledger::open(&dir.path().join("ledger.db")).unwrap();
    reservation_contract(&mut ledger);
}

#[test]
fn a_missing_run_is_never_a_duplicate_reservation() {
    let dir = tempdir().unwrap();
    let source = Ledger::open(&dir.path().join("source.db")).unwrap();
    let missing = source.create_run().unwrap();
    let mut empty = Ledger::open(&dir.path().join("empty.db")).unwrap();
    let store: &mut dyn RunStore = &mut empty;
    assert_eq!(store.writer_state(missing), Err(StoreError::RunNotFound));
    assert_eq!(store.claim_writer(missing), Err(StoreError::RunNotFound));
}
