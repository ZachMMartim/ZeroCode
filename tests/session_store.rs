use tempfile::tempdir;
use zerocode::{
    ledger::{Ledger, RunStore},
    provider::Role,
    session::{Profile, ProfileId, ProjectId, SessionError, SessionStore, ThreadId},
};

const FIRST: ProjectId = ProjectId(1);
const SECOND: ProjectId = ProjectId(u64::MAX);

fn profile(role: Role) -> Profile {
    Profile {
        name: "Ada".into(),
        provider: "fixture".into(),
        model: "sample".into(),
        role,
    }
}

fn populate(store: &mut dyn SessionStore) {
    for project in [FIRST, SECOND] {
        store.add_project(project, "Sample").unwrap();
    }
    for (project, n, role) in [
        (FIRST, 1, Role::Worker),
        (FIRST, 2, Role::Consultant),
        (SECOND, 3, Role::Coordinator),
        (SECOND, u64::MAX, Role::Reviewer),
    ] {
        store.add_thread(project, ThreadId(n), "Review").unwrap();
        store
            .add_profile(project, ProfileId(n), &profile(role))
            .unwrap();
        store
            .select_agent(project, ThreadId(n), ProfileId(n))
            .unwrap();
    }
    store.rename_project(FIRST, "Renamed").unwrap();
    store.add_thread(SECOND, ThreadId(4), "Unassigned").unwrap();
}

fn verify(store: &dyn SessionStore) {
    let snapshot = store.sessions().unwrap();
    assert!(snapshot.project_ids().eq([FIRST, SECOND]));
    assert!(snapshot.thread_ids(FIRST).eq([ThreadId(1), ThreadId(2)]));
    assert!(
        snapshot
            .profile_ids(SECOND)
            .eq([ProfileId(3), ProfileId(u64::MAX)])
    );
    assert_eq!(snapshot.project_name(FIRST), Some("Renamed"));
    assert_eq!(snapshot.project_name(SECOND), Some("Sample"));
    for (project, n, role) in [
        (FIRST, 1, Role::Worker),
        (FIRST, 2, Role::Consultant),
        (SECOND, 3, Role::Coordinator),
        (SECOND, u64::MAX, Role::Reviewer),
    ] {
        let thread = snapshot.thread(project, ThreadId(n)).unwrap();
        assert_eq!(thread.title, "Review");
        assert_eq!(thread.active, Some(ProfileId(n)));
        let agent = snapshot.profile(project, ProfileId(n)).unwrap();
        assert_eq!(agent.name, "Ada");
        assert_eq!(agent.provider, "fixture");
        assert_eq!(agent.model, "sample");
        assert_eq!(agent.role, role);
    }
    assert_eq!(snapshot.thread(SECOND, ThreadId(4)).unwrap().active, None);
    assert!(snapshot.thread(FIRST, ThreadId(3)).is_err());
}

fn reject_conflicts(store: &mut dyn SessionStore) {
    use SessionError::*;
    assert_eq!(store.add_project(FIRST, "Other"), Err(DuplicateId));
    assert_eq!(
        store.add_thread(SECOND, ThreadId(1), "Other"),
        Err(DuplicateId)
    );
    assert_eq!(
        store.add_profile(SECOND, ProfileId(1), &profile(Role::Reviewer)),
        Err(DuplicateId)
    );
    assert_eq!(
        store.select_agent(FIRST, ThreadId(1), ProfileId(3)),
        Err(MissingProfile)
    );
    assert_eq!(
        store.select_agent(SECOND, ThreadId(1), ProfileId(3)),
        Err(MissingThread)
    );
    assert_eq!(
        store.add_thread(ProjectId(99), ThreadId(99), "Missing"),
        Err(MissingProject)
    );
    assert_eq!(
        store.rename_project(ProjectId(99), "Missing"),
        Err(MissingProject)
    );
}

#[test]
fn reopen_preserves_names_and_project_scoped_preferences() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut db = Ledger::open(&path).unwrap();
    populate(&mut db);
    reject_conflicts(&mut db);
    drop(db);
    let bytes = std::fs::read(&path).unwrap();
    verify(&Ledger::open_existing(&path).unwrap());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}

#[test]
fn schema_four_upgrade_preserves_interrupted_runs() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("old.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_dispatch.sql"),
        include_str!("../migrations/002_history.sql"),
        include_str!("../migrations/003_review.sql"),
        include_str!("../migrations/004_initial_role.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute_batch(
        "INSERT INTO runs(id,revision) VALUES(1,1);
        INSERT INTO attempts(id,run_id,role,reserved_turns) VALUES(1,1,'writer',1);
        INSERT INTO events(run_id,sequence,attempt_id,kind) VALUES(1,1,1,'dispatch_intent');",
    )
    .unwrap();
    drop(db);
    let bytes = std::fs::read(&path).unwrap();
    let old = Ledger::open_existing(&path).unwrap();
    assert_eq!(old.sessions().unwrap().project_name(FIRST), None);
    let run = "1".parse().unwrap();
    let state = old.history(run).unwrap().state();
    drop(old);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    let mut db = Ledger::open(&path).unwrap();
    populate(&mut db);
    verify(&db);
    assert_eq!(db.history(run).unwrap().state(), state);
    assert_eq!(
        db.claim_writer(run).unwrap(),
        zerocode::ledger::Claim::AlreadyReserved
    );
}

#[test]
fn independent_connections_cannot_reparent_the_same_thread() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut first = Ledger::open(&path).unwrap();
    let mut second = Ledger::open(&path).unwrap();
    first.add_project(FIRST, "First").unwrap();
    second.add_project(SECOND, "Second").unwrap();
    let thread = ThreadId(1);
    let a = std::thread::spawn(move || first.add_thread(FIRST, thread, "A"));
    let b = second.add_thread(SECOND, thread, "B");
    let owner = match (a.join().unwrap(), b) {
        (Ok(()), Err(SessionError::DuplicateId)) => FIRST,
        (Err(SessionError::DuplicateId), Ok(())) => SECOND,
        _ => panic!("expected exactly one thread owner"),
    };
    let snapshot = second.sessions().unwrap();
    assert!(snapshot.thread_ids(owner).eq([thread]));
    assert_eq!(
        snapshot
            .project_ids()
            .flat_map(|project| snapshot.thread_ids(project))
            .count(),
        1
    );
}

#[test]
fn invalid_saved_selection_blocks_restore_instead_of_choosing_another_profile() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    populate(&mut Ledger::open(&path).unwrap());
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys = OFF;
        UPDATE threads SET active_profile = X'0000000000000003' WHERE id = X'0000000000000001';",
    )
    .unwrap();
    let db = Ledger::open_existing(&path).unwrap();
    assert!(matches!(db.sessions(), Err(SessionError::MissingProfile)));
}

#[test]
fn a_failed_assignment_rolls_back_the_new_profile_and_preserves_focus() {
    use zerocode::session::NewItem;
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut db = Ledger::open(&path).unwrap();
    populate(&mut db);
    db.set_focus(FIRST, Some(ThreadId(2))).unwrap();
    assert!(db.set_focus(FIRST, Some(ThreadId(3))).is_err());
    assert_eq!(
        db.create_selected(NewItem::Agent(
            FIRST,
            ThreadId(3),
            ProfileId(99),
            profile(Role::Worker)
        )),
        Err(SessionError::MissingThread)
    );
    drop(db);
    let data = Ledger::open_existing(&path).unwrap().sessions().unwrap();
    assert_eq!(data.focus(), Some((FIRST, Some(ThreadId(2)))));
    assert!(data.profile(FIRST, ProfileId(99)).is_err());
}

#[test]
fn a_schema_five_workspace_opens_without_inventing_focus() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let sql = rusqlite::Connection::open(&path).unwrap();
    for migration in [
        include_str!("../migrations/001_dispatch.sql"),
        include_str!("../migrations/002_history.sql"),
        include_str!("../migrations/003_review.sql"),
        include_str!("../migrations/004_initial_role.sql"),
        include_str!("../migrations/005_sessions.sql"),
    ] {
        sql.execute_batch(migration).unwrap();
    }
    sql.execute_batch("INSERT INTO projects VALUES(X'FFFFFFFFFFFFFFFF','Old');
        INSERT INTO threads(id,project_id,title) VALUES(X'0000000000000004',X'FFFFFFFFFFFFFFFF','Existing');").unwrap();
    drop(sql);
    let old = Ledger::open_existing(&path).unwrap();
    assert_eq!(old.sessions().unwrap().focus(), None);
    drop(old);
    let mut db = Ledger::open(&path).unwrap();
    assert_eq!(
        db.sessions()
            .unwrap()
            .thread(SECOND, ThreadId(4))
            .unwrap()
            .title,
        "Existing"
    );
    db.set_focus(SECOND, Some(ThreadId(4))).unwrap();
    assert_eq!(
        db.sessions().unwrap().focus(),
        Some((SECOND, Some(ThreadId(4))))
    );
}
