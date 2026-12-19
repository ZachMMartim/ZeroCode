use std::fs;

use tempfile::tempdir;
use zerocode::ledger::{Claim, DispatchState, Ledger, OpenError, RunId, RunStore, StoreError};

#[test]
fn inspecting_a_missing_ledger_never_creates_it() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("missing.db");
    assert!(Ledger::open_existing(&path).is_err());
    assert!(!path.exists());
    fs::write(&path, []).unwrap();
    assert!(matches!(
        Ledger::open_existing(&path),
        Err(OpenError::WrongDatabase)
    ));
    assert_eq!(fs::metadata(path).unwrap().len(), 0);
}

#[test]
fn inspect_a_saved_id_without_initializing_or_claiming_work() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("ledger.db");
    let (ready, reserved) = {
        let mut ledger = Ledger::open(&path).unwrap();
        let ready = ledger.create_run().unwrap();
        let reserved = ledger.create_run().unwrap();
        assert_eq!(ledger.claim_writer(reserved), Ok(Claim::Reserved));
        (ready.to_string(), reserved.to_string())
    };
    let before = fs::read(&path).unwrap();
    let mut reader = Ledger::open_existing(&path).unwrap();
    let store: &mut dyn RunStore = &mut reader;
    let ready = ready.parse().unwrap();
    let reserved = reserved.parse().unwrap();
    assert_eq!(store.writer_state(ready), Ok(DispatchState::Ready));
    assert_eq!(
        store.writer_state(reserved),
        Ok(DispatchState::NeedsReconciliation)
    );
    assert_eq!(
        store.writer_state("999".parse().unwrap()),
        Err(StoreError::RunNotFound)
    );
    assert!(store.create_run().is_err());
    assert!(store.claim_writer(ready).is_err());
    drop(reader);
    assert_eq!(fs::read(&path).unwrap(), before);
    let mut writer = Ledger::open(&path).unwrap();
    assert_eq!(writer.claim_writer(reserved), Ok(Claim::AlreadyReserved));
    assert_eq!(writer.claim_writer(ready), Ok(Claim::Reserved));
}

#[test]
fn run_ids_use_canonical_positive_decimal_numbers() {
    for invalid in [
        "",
        "0",
        "-1",
        "01",
        "+1",
        " 2",
        "2 ",
        "1.0",
        "9223372036854775808",
    ] {
        assert!(invalid.parse::<RunId>().is_err());
    }
    let max = "9223372036854775807";
    assert_eq!(max.parse::<RunId>().unwrap().to_string(), max);
}
