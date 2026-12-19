use zerocode::provider::Role;
use zerocode::session::{Profile, ProfileId, ProjectId, SessionError, Sessions, ThreadId};

fn worker() -> Profile {
    Profile {
        name: "Writer".into(),
        provider: "fixture".into(),
        model: "sample".into(),
        role: Role::Worker,
    }
}

fn workspace() -> Sessions {
    let mut sessions = Sessions::default();
    for n in [1, 2] {
        sessions.add_project(ProjectId(n), "Sample".into()).unwrap();
        sessions
            .add_thread(ProjectId(n), ThreadId(n), "Review".into())
            .unwrap();
        sessions
            .add_profile(ProjectId(n), ProfileId(n), worker())
            .unwrap();
    }
    sessions
}

#[test]
fn switching_agents_is_local_to_the_thread_even_with_matching_names() {
    let mut sessions = workspace();
    sessions
        .add_thread(ProjectId(1), ThreadId(3), "Review".into())
        .unwrap();
    sessions
        .add_profile(ProjectId(1), ProfileId(3), worker())
        .unwrap();
    sessions
        .select_agent(ProjectId(1), ThreadId(1), ProfileId(1))
        .unwrap();
    sessions
        .select_agent(ProjectId(1), ThreadId(3), ProfileId(3))
        .unwrap();
    sessions
        .rename_project(ProjectId(1), "Renamed".into())
        .unwrap();
    assert_eq!(sessions.project_name(ProjectId(1)), Some("Renamed"));
    assert_eq!(sessions.project_name(ProjectId(2)), Some("Sample"));
    let first = sessions.thread(ProjectId(1), ThreadId(1)).unwrap();
    assert_eq!(first.active, Some(ProfileId(1)));
    assert_eq!(first.title, "Review");
    assert_eq!(
        sessions.thread(ProjectId(1), ThreadId(3)).unwrap().active,
        Some(ProfileId(3))
    );
    assert_eq!(
        sessions.profile(ProjectId(1), ProfileId(1)).unwrap().role,
        Role::Worker
    );
}

#[test]
fn foreign_and_missing_ids_leave_the_selection_unchanged() {
    let mut sessions = workspace();
    sessions
        .select_agent(ProjectId(1), ThreadId(1), ProfileId(1))
        .unwrap();
    for (p, t, a) in [
        (1, 1, 2),
        (1, 2, 1),
        (2, 1, 2),
        (1, 1, 8),
        (1, 8, 1),
        (8, 1, 1),
    ] {
        assert!(
            sessions
                .select_agent(ProjectId(p), ThreadId(t), ProfileId(a))
                .is_err()
        );
    }
    assert!(sessions.profile(ProjectId(1), ProfileId(2)).is_err());
    assert!(sessions.thread(ProjectId(1), ThreadId(2)).is_err());
    assert_eq!(
        sessions.thread(ProjectId(1), ThreadId(1)).unwrap().active,
        Some(ProfileId(1))
    );
    assert_eq!(
        sessions.thread(ProjectId(2), ThreadId(2)).unwrap().active,
        None
    );
}

#[test]
fn registration_cannot_overwrite_or_reparent_records() {
    let mut sessions = workspace();
    assert_eq!(
        sessions.add_project(ProjectId(1), "Other".into()),
        Err(SessionError::DuplicateId)
    );
    assert_eq!(
        sessions.add_thread(ProjectId(2), ThreadId(1), "Other".into()),
        Err(SessionError::DuplicateId)
    );
    assert_eq!(
        sessions.add_profile(ProjectId(2), ProfileId(1), worker()),
        Err(SessionError::DuplicateId)
    );
    assert!(
        sessions
            .add_thread(ProjectId(9), ThreadId(5), "Other".into())
            .is_err()
    );
    assert!(
        sessions
            .add_profile(ProjectId(9), ProfileId(5), worker())
            .is_err()
    );
    assert_eq!(sessions.project_name(ProjectId(1)), Some("Sample"));
    assert_eq!(
        sessions.thread(ProjectId(1), ThreadId(1)).unwrap().title,
        "Review"
    );
    assert_eq!(
        sessions.profile(ProjectId(1), ProfileId(1)).unwrap().model,
        "sample"
    );
}

#[test]
fn discover_saved_ids_without_matching_names() {
    let sessions = workspace();
    assert!(sessions.project_ids().eq([ProjectId(1), ProjectId(2)]));
    assert!(sessions.thread_ids(ProjectId(1)).eq([ThreadId(1)]));
    assert!(sessions.profile_ids(ProjectId(2)).eq([ProfileId(2)]));
    assert!(sessions.profile_ids(ProjectId(99)).next().is_none());
}

#[test]
fn a_foreign_thread_cannot_replace_the_current_selection() {
    let mut sessions = workspace();
    assert_eq!(sessions.focus(), None);
    sessions.set_focus(ProjectId(1), Some(ThreadId(1))).unwrap();
    assert_eq!(
        sessions.set_focus(ProjectId(1), Some(ThreadId(2))),
        Err(SessionError::MissingThread)
    );
    assert_eq!(sessions.focus(), Some((ProjectId(1), Some(ThreadId(1)))));
    assert_eq!(sessions.next_id(), Ok(3));
}
