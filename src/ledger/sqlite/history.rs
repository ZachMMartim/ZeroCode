use super::*;
use crate::workflow::{Revision, Verdict};

pub(super) fn load(db: &Connection, run: RunId) -> Result<History, StoreError> {
    let (revision, writer): (i64, Option<i64>) = db.query_row(
        "SELECT runs.revision, attempts.id FROM runs
         LEFT JOIN attempts ON attempts.run_id = runs.id AND attempts.role = 'writer'
         WHERE runs.id = ?1",
        [run.0],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let sql = match version {
        1 => {
            "SELECT sequence, attempt_id, kind, NULL FROM events WHERE run_id = ?1 ORDER BY sequence"
        }
        2 => {
            "SELECT sequence, attempt_id, kind, patch_revision FROM events WHERE run_id = ?1 ORDER BY sequence"
        }
        _ => return Err(StoreError::Storage),
    };
    let mut stmt = db.prepare(sql)?;
    let mut rows = stmt.query([run.0])?;
    let mut history = History::default();
    while let Some(row) = rows.next()? {
        let sequence: i64 = row.get(0)?;
        let attempt: Option<i64> = row.get(1)?;
        let kind: String = row.get(2)?;
        let patch = row
            .get::<_, Option<[u8; 8]>>(3)?
            .map(|bytes| Revision(u64::from_be_bytes(bytes)));
        if sequence != history.revision() + 1 {
            return Err(StoreError::Storage);
        }
        if sequence == 1 {
            if writer.is_none() || writer != attempt || kind != "dispatch_intent" || patch.is_some()
            {
                return Err(StoreError::Storage);
            }
            history.state = Some(State::Writing);
            continue;
        }
        if attempt.is_some() {
            return Err(StoreError::Storage);
        }
        let event = match (kind.as_str(), patch) {
            ("proposed", Some(id)) => Event::Proposed(id),
            ("transfer_allowed", Some(id)) => Event::TransferAllowed(id),
            ("changes_requested", Some(id)) => Event::Reported(id, Verdict::ChangesRequested),
            ("no_findings", Some(id)) => Event::Reported(id, Verdict::NoFindings),
            ("cancel", None) => Event::Cancel,
            _ => return Err(StoreError::Storage),
        };
        history.advance(event).map_err(|_| StoreError::Storage)?;
    }
    if revision != history.revision() || writer.is_some() != history.state.is_some() {
        return Err(StoreError::Storage);
    }
    Ok(history)
}

pub(super) fn append(
    db: &mut Connection,
    run: RunId,
    expected: i64,
    event: Event,
) -> Result<(), StoreError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut history = load(&tx, run)?;
    if history.revision() != expected {
        return Err(StoreError::StaleRevision);
    }
    history.advance(event)?;
    let (kind, patch) = match event {
        Event::Proposed(id) => ("proposed", Some(id.0.to_be_bytes())),
        Event::TransferAllowed(id) => ("transfer_allowed", Some(id.0.to_be_bytes())),
        Event::Reported(id, Verdict::ChangesRequested) => {
            ("changes_requested", Some(id.0.to_be_bytes()))
        }
        Event::Reported(id, Verdict::NoFindings) => ("no_findings", Some(id.0.to_be_bytes())),
        Event::Cancel => ("cancel", None),
    };
    let changed = tx.execute(
        "UPDATE runs SET revision = revision + 1 WHERE id = ?1 AND revision = ?2",
        rusqlite::params![run.0, expected],
    )?;
    if changed != 1 {
        return Err(StoreError::StaleRevision);
    }
    tx.execute(
        "INSERT INTO events(run_id, sequence, kind, patch_revision) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![run.0, history.revision(), kind, patch],
    )?;
    tx.commit()?;
    Ok(())
}
