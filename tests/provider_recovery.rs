use tempfile::tempdir;
use zerocode::{
    ledger::Ledger,
    provider::Role,
    recovery::{Capability, RecoveryStore, ResumeError},
    session::{Profile, ProfileId, ProjectId, SessionStore, ThreadId},
};

const P: ProjectId = ProjectId(1);
const A: ProfileId = ProfileId(1);
const T: ThreadId = ThreadId(1);

#[test]
fn reopening_preserves_the_exact_interrupt_even_after_switching_agents() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let mut db = Ledger::open(&path).unwrap();
    for n in [1, 2] {
        let p = ProjectId(n);
        db.add_project(p, "Example").unwrap();
        db.add_thread(p, ThreadId(n), "Example").unwrap();
        db.add_profile(p, ProfileId(n), &worker()).unwrap();
        db.select_agent(p, ThreadId(n), ProfileId(n)).unwrap();
    }
    assert_eq!(db.capability(P, A).unwrap(), Capability::Unavailable);
    db.set_capability(P, A, Capability::Available).unwrap();
    assert!(db.capability(P, ProfileId(2)).is_err());
    assert!(
        db.set_capability(P, ProfileId(2), Capability::Available)
            .is_err()
    );
    assert_eq!(
        db.capability(ProjectId(2), ProfileId(2)).unwrap(),
        Capability::Unavailable
    );
    assert!(db.interrupt(P, T, ProfileId(2), "1").is_err());
    assert!(db.interrupt(P, ThreadId(2), A, "1").is_err());
    assert!(db.interrupt(P, T, A, "").is_err());
    assert!(db.interrupt(P, T, A, "bad\nvalue").is_err());
    db.interrupt(P, T, A, "41").unwrap();
    assert!(db.interrupt(P, T, A, "42").is_err());
    db.add_profile(P, ProfileId(3), &worker()).unwrap();
    db.select_agent(P, T, ProfileId(3)).unwrap();
    drop(db);
    let before = std::fs::read(&path).unwrap();
    let db = Ledger::open_existing(&path).unwrap();
    assert!(db.interruption(P, ThreadId(2)).is_err());
    assert!(
        db.interruption(ProjectId(2), ThreadId(2))
            .unwrap()
            .is_none()
    );
    let saved = db.interruption(P, T).unwrap().unwrap();
    assert_eq!(saved.profile, A);
    assert_eq!(saved.provider, "fixture");
    assert_eq!(saved.model, "sample");
    assert_eq!(saved.role, Role::Worker);
    assert_eq!(saved.session_id, "41");
    assert_eq!(db.capability(P, A).unwrap(), Capability::Available);
    assert_eq!(
        saved.validate(&saved, Capability::Unavailable),
        Err(ResumeError::Unavailable)
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    drop(db);
    let mut db = Ledger::open(&path).unwrap();
    use zerocode::{project::ProjectStore, session::SessionError};
    assert_eq!(db.purge_project(P), Err(SessionError::Interrupted));
    let mut wrong = saved.clone();
    wrong.session_id = "42".into();
    assert!(db.clear_interruption(&wrong).is_err());
    db.clear_interruption(&saved).unwrap();
    assert!(db.interruption(P, T).unwrap().is_none());
    assert!(db.clear_interruption(&saved).is_err());
    db.purge_project(P).unwrap();
    assert!(db.sessions().unwrap().project_name(P).is_none());
    assert_eq!(
        db.sessions().unwrap().project_name(ProjectId(2)),
        Some("Example")
    );
}

fn worker() -> Profile {
    Profile {
        name: "Ada".into(),
        provider: "fixture".into(),
        model: "sample".into(),
        role: Role::Worker,
    }
}
