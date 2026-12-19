#[path = "saved_demo/terminal.rs"]
mod terminal;
use std::{
    path::Path,
    process::{Command, Output, Stdio},
};
use zerocode::ledger::{Claim, Ledger};

fn private_home() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    #[cfg(windows)]
    set_test_acl(dir.path(), "");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    dir
}

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zerocode"))
        .args(args)
        .env("LOCALAPPDATA", root)
        .env("HOME", root)
        .env("NO_COLOR", "1")
        .env("ZEROCODE_TEST_TOKEN", "fake-secret-446")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn directory(root: &Path) -> std::path::PathBuf {
    root.join(if cfg!(windows) {
        "ZeroCode"
    } else {
        ".zerocode"
    })
}

#[test]
fn ordinary_demos_and_failed_lookups_never_create_state() {
    let root = private_home();
    for args in [
        &["demo"][..],
        &["demo", "--json"],
        &["demo", "--changes"],
        &["tui", "--demo"],
    ] {
        assert!(run(root.path(), args).status.success());
    }
    for args in [
        &["show", "0"][..],
        &["show", "1", "extra"],
        &["tui", "--show"],
        &["tui", "--show", "1", "extra"],
        &["tui", "--show", "0"],
        &["demo", "--save", "--json"],
        &["demo", "--save", "--save"],
    ] {
        assert_eq!(run(root.path(), args).status.code(), Some(2));
    }
    let missing = run(root.path(), &["show", "1"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert_eq!(
        run(root.path(), &["tui", "--show", "1"]).status.code(),
        Some(1)
    );
    assert!(!directory(root.path()).exists());
}

#[test]
fn both_verdicts_survive_restart_without_storing_task_text() {
    let root = private_home();
    for (id, args, verdict) in [
        ("1", &["demo", "--save"][..], "Awaiting human review"),
        (
            "2",
            &["demo", "--changes", "--save"][..],
            "Changes requested",
        ),
    ] {
        let saved = run(root.path(), args);
        assert!(saved.status.success(), "{:?}", saved.stderr);
        assert!(
            String::from_utf8(saved.stdout)
                .unwrap()
                .contains(&format!("zerocode show {id}"))
        );
        let shown = run(root.path(), &["show", id]);
        assert!(shown.status.success());
        let fallback = run(root.path(), &["tui", "--show", id]);
        assert!(fallback.status.success());
        assert!(fallback.stderr.is_empty());
        assert_eq!(fallback.stdout, shown.stdout);
        let text = String::from_utf8(shown.stdout).unwrap();
        assert!(text.contains("Offline demo") && text.contains(verdict));
        assert!(text.contains("No automatic retry"));
        assert!(text.lines().all(|line| line.len() <= 40));
        assert!(!text.contains('\x1b'));
    }
    let path = directory(root.path()).join("demo.db");
    let before = std::fs::read(&path).unwrap();
    let text = String::from_utf8_lossy(&before);
    for private in [
        "fake-secret-446",
        "Reject empty task titles",
        "src/task.rs",
        "title.is_empty()",
    ] {
        assert!(!text.contains(private));
    }
    let missing = run(root.path(), &["show", "99"]);
    assert_eq!(missing.status.code(), Some(1));
    assert!(
        String::from_utf8(missing.stderr)
            .unwrap()
            .contains("Run not found")
    );
    assert_eq!(std::fs::read(&path).unwrap(), before);

    let mut db = Ledger::open(&path).unwrap();
    let run_id = db.create_run().unwrap();
    assert_eq!(db.claim_writer(run_id), Ok(Claim::Reserved));
    drop(db);
    let before = std::fs::read(&path).unwrap();
    let result = run(root.path(), &["show", &run_id.to_string()]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("Interrupted") && text.contains("Usage unknown"));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn refuse_project_storage_and_relative_roots() {
    let root = private_home();
    std::fs::create_dir(root.path().join(".git")).unwrap();
    for path in [root.path(), Path::new("relative")] {
        assert_eq!(run(path, &["demo", "--save"]).status.code(), Some(1));
    }
    assert_eq!(
        run(root.path(), &["tui", "--show", "1"]).status.code(),
        Some(1)
    );
    assert!(!directory(root.path()).exists());
}

#[cfg(unix)]
#[test]
fn refuse_shared_directories_and_links() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let root = private_home();
    let dir = directory(root.path());
    std::fs::create_dir(&dir).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(run(root.path(), &["demo", "--save"]).status.code(), Some(1));
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
    let target = root.path().join("outside");
    symlink(&target, dir.join("demo.db")).unwrap();
    assert_eq!(run(root.path(), &["demo", "--save"]).status.code(), Some(1));
    assert!(!target.exists());
}

#[test]
fn show_names_the_coordinator_without_inventing_a_writer() {
    use zerocode::{ledger::RunStore, provider::Role, workflow::Event};
    let root = private_home();
    assert!(run(root.path(), &["demo", "--save"]).status.success());
    let mut ledger = Ledger::open(&directory(root.path()).join("demo.db")).unwrap();
    let id = ledger.create_run().unwrap();
    assert_eq!(
        ledger.claim_initial(id, Role::Coordinator),
        Ok(Claim::Reserved)
    );
    ledger.record(id, 1, Event::ReplyReceived).unwrap();
    drop(ledger);
    let result = run(root.path(), &["show", "2"]);
    assert!(result.status.success());
    let text = String::from_utf8(result.stdout).unwrap();
    assert!(text.contains("01  Coordinator reserved"));
    assert!(text.contains("02  Reply received"));
    assert!(!text.contains("Writer") && !text.contains("Reviewer"));
}

#[test]
fn refuse_hard_links_before_opening_saved_runs() {
    for name in ["demo.db", "demo.db-journal", "demo.db-wal", "demo.db-shm"] {
        let root = private_home();
        assert!(run(root.path(), &["demo", "--save"]).status.success());
        let dir = directory(root.path());
        let db = dir.join("demo.db");
        let file = dir.join(name);
        if file != db {
            std::fs::write(&file, b"synthetic sidecar").unwrap();
        }
        let alias = root.path().join("outside");
        std::fs::hard_link(&file, &alias).unwrap();
        let original = std::fs::read(&db).unwrap();
        let linked = std::fs::read(&alias).unwrap();
        for args in [
            &["show", "1"][..],
            &["tui", "--show", "1"],
            &["demo", "--save"],
        ] {
            let result = run(root.path(), args);
            assert_eq!(result.status.code(), Some(1), "{name} {args:?}");
            assert!(result.stdout.is_empty());
            assert_eq!(std::fs::read(&db).unwrap(), original);
            assert_eq!(std::fs::read(&file).unwrap(), linked);
            assert_eq!(std::fs::read(&alias).unwrap(), linked);
        }
    }
}

#[cfg(unix)]
#[test]
fn refuse_writable_home_before_creating_or_reading_state() {
    use std::os::unix::fs::PermissionsExt;
    let outer = private_home();
    let root = tempfile::tempdir_in(outer.path()).unwrap();
    let set_mode = |mode| {
        std::fs::set_permissions(root.path(), std::fs::Permissions::from_mode(mode)).unwrap();
    };
    set_mode(0o775);
    assert_eq!(run(root.path(), &["demo", "--save"]).status.code(), Some(1));
    assert!(!directory(root.path()).exists());

    set_mode(0o755);
    assert!(run(root.path(), &["demo", "--save"]).status.success());
    let path = directory(root.path()).join("demo.db");
    let before = std::fs::read(&path).unwrap();
    set_mode(0o757);
    for args in [
        &["show", "1"][..],
        &["tui", "--show", "1"],
        &["demo", "--save"],
    ] {
        let result = run(root.path(), args);
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before);
    }
    set_mode(0o700);
    assert!(run(root.path(), &["show", "1"]).status.success());
}

#[cfg(windows)]
fn set_test_acl(path: &Path, extra: &str) {
    use std::os::windows::fs::OpenOptionsExt;
    use windows_permissions::{
        constants::{SeObjectType::SE_FILE_OBJECT, SecurityInformation as Info},
        utilities::current_process_sid,
        wrappers::{
            ConvertStringSecurityDescriptorToSecurityDescriptor, GetSecurityDescriptorDacl,
            SetSecurityInfo,
        },
    };
    let user = current_process_sid().unwrap();
    let rules = format!(
        "D:P(A;OICI;FA;;;{})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA){extra}",
        *user
    );
    let descriptor = ConvertStringSecurityDescriptorToSecurityDescriptor(&rules).unwrap();
    let acl = GetSecurityDescriptorDacl(&descriptor).unwrap().unwrap();
    const GENERIC_READ: u32 = 0x80000000;
    const WRITE_DAC: u32 = 0x40000;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x02000000;
    let mut handle = std::fs::File::options()
        .access_mode(WRITE_DAC | GENERIC_READ)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
        .unwrap();
    SetSecurityInfo(
        &mut handle,
        SE_FILE_OBJECT,
        Info::Dacl | Info::ProtectedDacl,
        None,
        None,
        Some(acl),
        None,
    )
    .unwrap();
}

#[cfg(windows)]
#[test]
fn windows_rejects_shared_saved_runs_without_changing_them() {
    const OTHER: &str = "(A;;FR;;;S-1-5-21-1000-2000-3000-4000)";
    for name in [
        "demo.db",
        "demo.db-journal",
        "demo.db-wal",
        "demo.db-shm",
        "",
    ] {
        let root = private_home();
        assert!(run(root.path(), &["demo", "--save"]).status.success());
        let dir = directory(root.path());
        let db = dir.join("demo.db");
        let shared = if name.is_empty() {
            dir.clone()
        } else {
            dir.join(name)
        };
        if !shared.exists() {
            std::fs::write(&shared, b"synthetic sidecar").unwrap();
        }
        set_test_acl(&shared, OTHER);
        let before = std::fs::read(&db).unwrap();
        for args in [
            &["show", "1"][..],
            &["tui", "--show", "1"],
            &["demo", "--save"],
        ] {
            let result = run(root.path(), args);
            assert_eq!(result.status.code(), Some(1), "{name} {args:?}");
            assert!(result.stdout.is_empty());
            assert_eq!(std::fs::read(&db).unwrap(), before);
        }
    }
}

#[cfg(windows)]
#[test]
fn windows_rejects_shared_parent_before_creating_state() {
    let root = private_home();
    set_test_acl(root.path(), "(A;OICI;FR;;;S-1-5-21-1000-2000-3000-4000)");
    assert_eq!(run(root.path(), &["demo", "--save"]).status.code(), Some(1));
    assert!(!directory(root.path()).exists());
}

#[test]
fn plain_workspace_does_not_create_state_or_print_control_sequences() {
    use zerocode::session::{ProjectId, SessionStore};
    let root = private_home();
    let path = directory(root.path()).join("workspace.db");
    let args = ["tui", "--workspace"];
    assert_eq!(run(root.path(), &args).status.code(), Some(1));
    assert!(!path.exists());
    assert!(run(root.path(), &["demo", "--save"]).status.success());
    assert!(!path.exists());
    let mut store = Ledger::open(&path).unwrap();
    store
        .add_project(ProjectId(1), "Atlas\x1b[2J\nTest")
        .unwrap();
    drop(store);
    let before = std::fs::read(&path).unwrap();
    let shown = run(root.path(), &args);
    assert!(shown.status.success());
    let text = String::from_utf8(shown.stdout).unwrap();
    assert!(text.contains("Atlas") && !text.contains('\x1b') && !text.contains("\nTest"));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
