use std::fs;
use tempfile::tempdir;
use zerocode::{
    conversation::ConversationStore,
    ledger::Ledger,
    project::{ProjectStore, Worktree},
    provider::Role,
    session::{NewItem, Profile, ProfileId, ProjectId, SessionStore, ThreadId},
};

#[test]
fn project_rename_reopen_missing_path_and_purge_keep_other_projects_intact() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let checkout = dir.path().join("checkout");
    fs::create_dir_all(checkout.join(".git")).unwrap();
    let p = ProjectId(4);
    let t = ThreadId(5);
    let mut db = Ledger::open(&path).unwrap();
    db.add_project(ProjectId(1), "Other").unwrap();
    db.add_thread(ProjectId(1), ThreadId(2), "Other").unwrap();
    db.save_draft(ProjectId(1), ThreadId(2), "keep").unwrap();
    db.create_selected(NewItem::Project(p, "Old")).unwrap();
    db.create_selected(NewItem::Thread(p, t, "Example"))
        .unwrap();
    db.link_worktree(p, &Worktree::open(&checkout).unwrap())
        .unwrap();
    db.rename_project(p, "New").unwrap();
    db.create_selected(NewItem::Agent(
        p,
        t,
        ProfileId(6),
        Profile {
            name: "Ada".into(),
            provider: "fixture".into(),
            model: "test".into(),
            role: Role::Worker,
        },
    ))
    .unwrap();
    db.save_draft(p, t, "remove").unwrap();
    db.append_message(p, t, "remove").unwrap();
    db.append_task(p, t, ProfileId(6), "remove").unwrap();
    drop(db);
    fs::rename(&checkout, dir.path().join("moved")).unwrap();
    let mut db = Ledger::open(&path).unwrap();
    assert_eq!(db.sessions().unwrap().project_name(p), Some("New"));
    assert!(!db.worktree(p).unwrap().unwrap().available());
    assert!(!checkout.exists());
    assert_eq!(db.conversation(p, t).unwrap().entries.len(), 2);
    db.purge_project(p).unwrap();
    drop(db);
    let mut db = Ledger::open(&path).unwrap();
    let data = db.sessions().unwrap();
    assert_eq!(data.focus(), None);
    assert_eq!(data.project_name(p), None);
    assert!(db.conversation(p, t).is_err());
    assert_eq!(
        db.conversation(ProjectId(1), ThreadId(2)).unwrap().draft,
        "keep"
    );
    assert_eq!(data.next_id(), Ok(7));
    assert!(db.add_project(p, "Reuse").is_err());
    assert!(dir.path().join("moved/.git").is_dir());
}

#[test]
fn purge_failure_rolls_back_all_content() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut db = Ledger::open(&path).unwrap();
    let p = ProjectId(1);
    let t = ThreadId(2);
    db.add_project(p, "Example").unwrap();
    db.create_selected(NewItem::Thread(p, t, "Thread")).unwrap();
    db.save_draft(p, t, "safe").unwrap();
    rusqlite::Connection::open(&path).unwrap().execute_batch("CREATE TRIGGER reject_purge BEFORE DELETE ON projects BEGIN SELECT RAISE(ABORT,'synthetic'); END;").unwrap();
    assert!(db.purge_project(p).is_err());
    assert_eq!(db.sessions().unwrap().focus(), Some((p, Some(t))));
    assert_eq!(db.conversation(p, t).unwrap().draft, "safe");
}
#[test]
fn unresolved_turn_blocks_project_purge_until_exact_reconciliation() {
    use zerocode::{recovery::RecoveryStore, session::SessionError};
    let dir = tempdir().unwrap();
    let mut db = Ledger::open(&dir.path().join("workspace.db")).unwrap();
    let (p, t, a) = (ProjectId(1), ThreadId(2), ProfileId(3));
    db.add_project(p, "Atlas").unwrap();
    db.add_thread(p, t, "Dev").unwrap();
    db.create_selected(NewItem::Agent(
        p,
        t,
        a,
        Profile {
            name: "Ada".into(),
            provider: "fixture".into(),
            model: "sample".into(),
            role: Role::Worker,
        },
    ))
    .unwrap();
    db.interrupt(p, t, a, "7").unwrap();
    let binding = db.interruption(p, t).unwrap().unwrap();
    db.save_draft(p, t, "keep").unwrap();
    assert_eq!(db.purge_project(p), Err(SessionError::Interrupted));
    assert_eq!(db.conversation(p, t).unwrap().draft, "keep");
    db.clear_interruption(&binding).unwrap();
    db.purge_project(p).unwrap();
    assert!(db.sessions().unwrap().project_ids().next().is_none());
}
