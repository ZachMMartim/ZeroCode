use super::private_home;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};
use std::{
    io::{Read, Write},
    path::Path,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn drive(home: &Path, cols: u16, rows: u16, steps: &[(&str, &[&str])]) {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .unwrap();
    let mut cmd = CommandBuilder::new(env!("CARGO_BIN_EXE_zerocode"));
    cmd.args(["tui", "--workspace"]);
    let checkout = home.join("checkout");
    cmd.cwd(if checkout.exists() {
        checkout.as_path()
    } else {
        home
    });
    cmd.env("HOME", home);
    cmd.env("LOCALAPPDATA", home);
    cmd.env("TERM", "xterm-256color");
    cmd.env("NO_COLOR", "1");
    cmd.env("ZEROCODE_TEST_TOKEN", "synthetic-secret-for-pty");
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    drop(pair.slave);
    let mut input = pair.master.take_writer().unwrap();
    let mut output = pair.master.try_clone_reader().unwrap();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut buf = [0; 4096];
        while let Ok(n) = output.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let mut terminal = vt100::Parser::new(rows.try_into().unwrap(), cols.try_into().unwrap(), 0);
    let mut query = Vec::new();
    for &(keys, expected) in steps {
        if !keys.is_empty() {
            input.write_all(keys.as_bytes()).unwrap();
        }
        input.flush().unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        loop {
            let text = terminal.screen().contents();
            assert!(!text.contains("synthetic-secret-for-pty"));
            if expected.iter().all(|part| text.contains(part)) {
                println!("{cols}x{rows}\n{text}");
                break;
            }
            let Ok(bytes) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            else {
                let _ = child.kill();
                let _ = child.wait();
                panic!("expected {expected:?}, saw {text}");
            };
            // Windows ConPTY waits for the initial cursor position before drawing.
            query.extend_from_slice(&bytes);
            if query.windows(4).any(|w| w == b"\x1b[6n") {
                input.write_all(b"\x1b[1;1R").unwrap();
                input.flush().unwrap();
            }
            query.drain(..query.len().saturating_sub(3));
            terminal.process(&bytes);
        }
    }
    input.write_all(b"q").unwrap();
    input.flush().unwrap();
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("q did not exit");
        }
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn keyboard_workspace_survives_restart() {
    let home = private_home();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["New project"]),
            ("p   \r", &["Enter a name"]),
            ("\x1b", &["New project"]),
            ("pAtlas\r", &["Atlas", "New thread"]),
            ("tBuild\r", &["Build", "New agent"]),
            ("aAda\r", &["Agent     Ada", "Build"]),
            ("tDocs\r", &["Docs", "Agent     Unassigned"]),
            ("aLin\r", &["Docs", "Agent     Lin"]),
            ("pOrbit\r", &["Orbit", "New thread"]),
            ("tRelease\r", &["Release", "Agent     Unassigned"]),
            ("\x1b[D", &["Atlas", "Build", "Agent     Ada"]),
            ("\x1b[B", &["Docs", "Agent     Lin"]),
        ],
    );
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Atlas", "Docs", "Agent     Lin"]),
            ("\t", &["Docs", "Agent     Ada"]),
            ("\x1b[A", &["Build", "Agent     Ada"]),
            ("\t", &["Build", "Agent     Lin"]),
            ("\x1b[B", &["Docs", "Agent     Ada"]),
            ("\x1b[C", &["Orbit", "Release", "Agent     Unassigned"]),
        ],
    );
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["Orbit", "Release", "Agent     Unassigned"]),
            ("\x1b[D", &["Atlas", "Build", "Agent     Lin"]),
            ("\x1b[B", &["Docs", "Agent     Ada"]),
        ],
    );
    let result = super::run(home.path(), &["tui", "--workspace"]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("Atlas") && text.contains("Docs") && text.contains("Ada"));
    assert!(!super::directory(home.path()).join("demo.db").exists());
}

#[test]
fn thread_history_keeps_drafts_unread_counts_and_original_task_owners() {
    let home = private_home();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["New project"]),
            ("pAtlas\r", &["Atlas", "New thread"]),
            ("tBuild\r", &["Build", "New agent"]),
            ("aAda\r", &["Agent     Ada"]),
            ("\r", &["No entries", "Draft  -"]),
            (
                "mCheck inputs\r",
                &["Message #1", "Check inputs", "Unread  1"],
            ),
            (
                "kFix parser\r",
                &["Task #2", "Fix parser", "Owner  Ada", "Unread  2"],
            ),
            ("dReview code\r", &["Draft  Review code"]),
            ("\x1b", &["Build", "New agent"]),
            ("aLin\r", &["Agent     Lin"]),
            ("\t", &["Agent     Ada"]),
            ("\t", &["Agent     Lin"]),
            ("tNotes\r", &["Notes", "Agent     Unassigned"]),
            ("\r", &["No entries", "Draft  -", "Unread  0"]),
            ("dWrite docs\r", &["Draft  Write docs"]),
            ("\x1b", &["Notes", "New agent"]),
            ("\x1b[A", &["Build", "Agent     Lin"]),
        ],
    );
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Build", "Agent     Lin"]),
            (
                "\r",
                &[
                    "Task #2",
                    "Fix parser",
                    "Owner  Ada",
                    "Unread  2",
                    "Draft  Review code",
                ],
            ),
            ("\x1b[A", &["Message #1", "Check inputs"]),
            ("\x1b[B", &["Task #2", "Owner  Ada"]),
            ("r", &["Unread  0"]),
            ("d later\r", &["Draft  Review code later"]),
            ("\x1b", &["Build", "New agent"]),
            ("\x1b[B", &["Notes", "Agent     Unassigned"]),
            ("\r", &["No entries", "Draft  Write docs", "Unread  0"]),
            ("\x1b", &["Notes", "New agent"]),
        ],
    );
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["Notes", "New agent"]),
            ("\x1b[A", &["Build", "Agent     Lin"]),
            (
                "\r",
                &[
                    "Task #2",
                    "Owner  Ada",
                    "Unread  0",
                    "Draft  Review code later",
                ],
            ),
            ("\x1b", &["Build", "New agent"]),
        ],
    );
}

#[test]
fn rename_missing_checkout_and_confirmed_purge_preserve_the_other_project() {
    use zerocode::{ledger::Ledger, session::SessionStore};

    let home = private_home();
    let checkout = home.path().join("checkout");
    std::fs::create_dir_all(checkout.join(".git")).unwrap();
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["New project"]),
            ("pAtlas\r", &["Atlas", "New thread"]),
            ("tBuild\r", &["Build", "New agent"]),
            ("aAda\r", &["Agent     Ada"]),
            ("i", &["Not linked", "Provider offline", "No live adapter"]),
            ("\x1b", &["Build", "New agent"]),
            ("wi", &["Worktree ready"]),
            ("\x1b", &["Build", "New agent"]),
            ("\r", &["No entries"]),
            ("mKeep me\r", &["Message #1", "Keep me"]),
            ("\x1b", &["Build", "New agent"]),
            ("eNorth\r", &["Project   North", "Build", "Agent     Ada"]),
        ],
    );

    std::fs::rename(&checkout, home.path().join("moved")).unwrap();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["North", "Build", "Agent     Ada"]),
            ("i", &["Worktree missing", "No live adapter"]),
            ("\x1b", &["North", "New agent"]),
            ("pOrbit\r", &["Orbit", "New thread"]),
            ("tBuild\r", &["Build", "Agent     Unassigned"]),
            ("\r", &["No entries", "Unread  0"]),
            ("mDiscard me\r", &["Message #1", "Discard me"]),
            ("\x1b", &["Orbit", "New agent"]),
            ("x", &["Delete project", "Orbit"]),
            ("\x1b", &["Orbit", "New agent"]),
            ("\r", &["Message #1", "Discard me"]),
            ("\x1b", &["Orbit", "New agent"]),
            ("x", &["Delete project", "Orbit"]),
            ("y", &["North", "Build", "Agent     Ada"]),
        ],
    );
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["North", "Build", "Agent     Ada"]),
            ("\r", &["Message #1", "Keep me", "Unread  1"]),
            ("\x1b", &["North", "New agent"]),
        ],
    );
    let path = super::directory(home.path()).join("workspace.db");
    let data = Ledger::open_existing(&path).unwrap().sessions().unwrap();
    let projects = data.project_ids().collect::<Vec<_>>();
    assert_eq!(projects.len(), 1);
    assert!(
        !String::from_utf8_lossy(&std::fs::read(&path).unwrap())
            .contains("synthetic-secret-for-pty")
    );
    assert_eq!(data.project_name(projects[0]), Some("North"));
}

#[test]
fn interrupted_thread_never_falls_back_or_uses_saved_availability() {
    use zerocode::{
        ledger::Ledger,
        provider::Role,
        recovery::{Capability, RecoveryStore},
        session::{Profile, ProfileId, ProjectId, SessionStore, ThreadId},
    };
    let home = private_home();
    let dir = super::directory(home.path());
    std::fs::create_dir(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let path = dir.join("workspace.db");
    let (p, t, a) = (ProjectId(1), ThreadId(2), ProfileId(3));
    let mut db = Ledger::open(&path).unwrap();
    db.add_project(p, "Atlas").unwrap();
    db.add_thread(p, t, "Interrupted work").unwrap();
    for (id, name) in [(a, "Mira"), (ProfileId(4), "Sage")] {
        db.add_profile(
            p,
            id,
            &Profile {
                name: name.into(),
                provider: "fixture".into(),
                model: "sample".into(),
                role: Role::Reviewer,
            },
        )
        .unwrap();
    }
    db.set_focus(p, Some(t)).unwrap();
    db.select_agent(p, t, a).unwrap();
    db.set_capability(p, a, Capability::Available).unwrap();
    db.interrupt(p, t, a, "314159").unwrap();
    drop(db);
    let before = std::fs::read(&path).unwrap();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["Mira", "Interrupted", "No retry"]),
            (
                "i",
                &[
                    "Provider fixture",
                    "Model sample",
                    "Reviewer",
                    "No live adapter",
                    "Unavailable",
                ],
            ),
            ("\x1b", &["New agent"]),
        ],
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Mira", "No retry"]),
            ("\t", &["Sage", "Session mismatch"]),
            ("i", &["Session mismatch", "Select original agent"]),
            ("\x1b", &["New agent"]),
            ("x", &["Delete project"]),
            ("y", &["Resolve interrupted turn"]),
        ],
    );
    let db = Ledger::open_existing(&path).unwrap();
    assert_eq!(db.interruption(p, t).unwrap().unwrap().session_id, "314159");
    drop(db);
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["Sage", "Session mismatch"]),
            ("\t", &["Mira", "No retry"]),
            ("i", &["Unavailable"]),
            ("c", &["Confirm turn ended"]),
            ("y", &["Turn resolved"]),
        ],
    );
    assert!(
        Ledger::open_existing(&path)
            .unwrap()
            .interruption(p, t)
            .unwrap()
            .is_none()
    );
}

#[test]
fn terminal_upgrades_a_schema_six_workspace_in_place() {
    let home = private_home();
    let dir = super::directory(home.path());
    std::fs::create_dir(&dir).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    let path = dir.join("workspace.db");
    let db = rusqlite::Connection::open(&path).unwrap();
    for migration in [
        include_str!("../../migrations/001_dispatch.sql"),
        include_str!("../../migrations/002_history.sql"),
        include_str!("../../migrations/003_review.sql"),
        include_str!("../../migrations/004_initial_role.sql"),
        include_str!("../../migrations/005_sessions.sql"),
        include_str!("../../migrations/006_focus.sql"),
    ] {
        db.execute_batch(migration).unwrap();
    }
    db.execute_batch("INSERT INTO projects VALUES(X'0000000000000001','Legacy');
        INSERT INTO threads(id,project_id,title) VALUES(X'0000000000000002',X'0000000000000001','Original');
        INSERT INTO workspace_focus VALUES(1,X'0000000000000001',X'0000000000000002');").unwrap();
    drop(db);
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["Legacy", "Original"]),
            ("\r", &["No entries"]),
            ("mAfter upgrade\r", &["Message #1", "After upgrade"]),
            ("\x1b", &["New agent"]),
        ],
    );
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Legacy", "Original"]),
            ("\r", &["Message #1", "After upgrade", "Unread  1"]),
            ("\x1b", &["New agent"]),
        ],
    );
}

#[test]
fn named_profiles_show_saved_metadata_without_enabling_providers() {
    let home = private_home();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["New project"]),
            ("pAtlas\rtBuild\r", &["New agent"]),
            ("f", &["Profile name"]),
            ("Mira\r", &["Provider ID"]),
            ("fixture\r", &["Model ID"]),
            ("sample\r", &["Reviewer"]),
            ("3\r", &["Agent     Mira"]),
            (
                "i",
                &[
                    "Provider fixture",
                    "Model sample",
                    "Reviewer",
                    "No live adapter",
                ],
            ),
            ("\x1b", &["New agent"]),
        ],
    );
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Atlas", "Build", "Agent     Mira"]),
            (
                "i",
                &[
                    "Provider fixture",
                    "Model sample",
                    "Reviewer",
                    "Last check unavailable",
                ],
            ),
            ("\x1b", &["New agent"]),
            ("\r", &["No entries"]),
            ("mCancelled\x1b", &["No entries", "Draft  -"]),
            ("dtemporary\r", &["Draft  temporary"]),
            ("d\x7f\x7f\x7f\x7f\x7f\x7f\x7f\x7f\x7f\r", &["Draft  -"]),
        ],
    );
}

#[test]
fn foreign_task_owner_cannot_leak_into_another_project() {
    let home = private_home();
    drive(
        home.path(),
        40,
        10,
        &[
            ("", &["New project"]),
            ("pAtlas\rtBuild\raAda\r", &["Agent     Ada"]),
            ("\r", &["No entries"]),
            ("kPrivate task\r", &["Task #1", "Owner  Ada"]),
            ("\x1b", &["New agent"]),
            ("pOrbit\rtTest\raLin\r", &["Agent     Lin"]),
            ("\x1b[D", &["Atlas", "Agent     Ada"]),
        ],
    );
    let db =
        rusqlite::Connection::open(super::directory(home.path()).join("workspace.db")).unwrap();
    db.execute_batch(
        "PRAGMA foreign_keys=OFF;
        UPDATE conversation_entries SET owner=(SELECT id FROM profiles WHERE name='Lin');",
    )
    .unwrap();
    drop(db);
    drive(
        home.path(),
        120,
        32,
        &[
            ("", &["Atlas", "Agent     Ada"]),
            ("\r", &["Storage error. Reopen to check."]),
        ],
    );
}
