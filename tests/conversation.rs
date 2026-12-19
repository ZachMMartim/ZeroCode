use tempfile::tempdir;
use zerocode::{
    conversation::ConversationStore,
    ledger::Ledger,
    provider::Role,
    session::{Profile, ProfileId, ProjectId, SessionError, SessionStore, ThreadId},
};

const P: ProjectId = ProjectId(1);
const T: ThreadId = ThreadId(1);

fn setup(store: &mut dyn SessionStore) {
    for id in [1, 2] {
        let p = ProjectId(id);
        store.add_project(p, "Atlas").unwrap();
        store.add_thread(p, ThreadId(id), "Docs").unwrap();
        store
            .add_profile(
                p,
                ProfileId(id),
                &Profile {
                    name: "Writer".into(),
                    provider: "offline".into(),
                    model: "none".into(),
                    role: Role::Worker,
                },
            )
            .unwrap();
    }
    store.add_thread(P, ThreadId(3), "Second").unwrap();
}

fn contract(store: &mut dyn ConversationStore) {
    let other = ProjectId(2);
    store.save_draft(P, T, "draft").unwrap();
    store.append_message(P, T, "first").unwrap();
    store.append_task(P, T, ProfileId(1), "second").unwrap();
    store.mark_read(P, T, 1).unwrap();
    assert_eq!(
        store.append_task(P, T, ProfileId(2), "foreign"),
        Err(SessionError::MissingProfile)
    );
    assert_eq!(
        store.conversation(other, T),
        Err(SessionError::MissingThread)
    );
    assert!(store.save_draft(other, T, "wrong").is_err());
    assert!(store.append_message(other, T, "wrong").is_err());
    assert!(store.append_task(other, T, ProfileId(2), "wrong").is_err());
    assert!(store.mark_read(other, T, 2).is_err());
    assert!(store.append_message(P, T, "\x1b[2J").is_err());
    assert!(store.save_draft(P, T, &"x".repeat(4097)).is_err());
    assert_eq!(
        store.conversation(P, ThreadId(3)).unwrap(),
        Default::default()
    );
    assert_eq!(
        store.conversation(other, ThreadId(2)).unwrap(),
        Default::default()
    );
}

#[test]
fn scoped_entries_and_drafts_survive_restart() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut store = Ledger::open(&path).unwrap();
    setup(&mut store);
    contract(&mut store);
    drop(store);
    let before = std::fs::read(&path).unwrap();
    let c = Ledger::open_existing(&path)
        .unwrap()
        .conversation(P, T)
        .unwrap();
    assert_eq!(before, std::fs::read(&path).unwrap());
    assert_eq!(c.draft, "draft");
    assert_eq!(c.unread(), 1);
    assert_eq!(c.entries.len(), 2);
    let m = &c.entries[0];
    assert_eq!(
        (m.sequence, m.text.as_str(), m.owner, m.unread),
        (1, "first", None, false)
    );
    let t = &c.entries[1];
    assert_eq!(
        (t.sequence, t.text.as_str(), t.owner, t.unread),
        (2, "second", Some(ProfileId(1)), true)
    );
    let mut store = Ledger::open(&path).unwrap();
    store.save_draft(P, T, "").unwrap();
    store.append_message(P, T, "third").unwrap();
    store.mark_read(P, T, 2).unwrap();
    let now = store.conversation(P, T).unwrap();
    assert_eq!(now.unread(), 1);
    assert!(now.entries[2].unread);
    assert!(now.draft.is_empty());
}

#[test]
fn independent_writers_allocate_distinct_positions() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut a = Ledger::open(&path).unwrap();
    setup(&mut a);
    let mut b = Ledger::open(&path).unwrap();
    let worker = std::thread::spawn(move || a.append_message(P, T, "one"));
    b.append_message(P, T, "two").unwrap();
    worker.join().unwrap().unwrap();
    let c = b.conversation(P, T).unwrap();
    assert_eq!(c.entries.len(), 2);
    assert_ne!(c.entries[0].text, c.entries[1].text);
    assert_eq!((c.entries[0].sequence, c.entries[1].sequence), (1, 2));
}

#[test]
fn failed_append_leaves_no_entry_or_gap_and_keeps_draft() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut db = Ledger::open(&path).unwrap();
    setup(&mut db);
    db.save_draft(P, T, "keep this").unwrap();
    let sql = rusqlite::Connection::open(&path).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER interrupt AFTER INSERT ON conversation_entries
        BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;",
    )
    .unwrap();
    assert!(db.append_task(P, T, ProfileId(1), "failed").is_err());
    sql.execute_batch("DROP TRIGGER interrupt;").unwrap();
    db.append_message(P, T, "retry").unwrap();
    let c = db.conversation(P, T).unwrap();
    assert_eq!(c.entries.len(), 1);
    assert_eq!(c.entries[0].sequence, 1);
    assert_eq!(c.draft, "keep this");
}

#[test]
fn a_foreign_saved_owner_stops_recovery() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test.db");
    let mut db = Ledger::open(&path).unwrap();
    setup(&mut db);
    db.append_task(P, T, ProfileId(1), "local").unwrap();
    rusqlite::Connection::open(&path).unwrap().execute_batch(
        "PRAGMA foreign_keys = OFF; UPDATE conversation_entries SET owner = X'0000000000000002';").unwrap();
    assert_eq!(db.conversation(P, T), Err(SessionError::MissingProfile));
}
