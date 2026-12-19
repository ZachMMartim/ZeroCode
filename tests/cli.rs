use std::process::{Command, Output, Stdio};

fn cli(flags: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_zerocode"))
        .args(flags)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn plain_output_names_the_decision_and_the_simulation() {
    for (flags, label) in [
        (vec!["demo"], "Awaiting human review"),
        (vec!["demo", "--changes"], "Changes requested"),
    ] {
        let output = cli(&flags);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.starts_with(label));
        assert!(text.contains("offline demo"));
        assert!(text.contains("Claude  |"));
        assert!(!text.contains('\x1b'));
        assert!(text.lines().all(|line| line.len() <= 80));
    }
}

#[test]
fn json_reports_are_complete_and_scriptable() {
    for (flags, verdict) in [
        (vec!["demo", "--json"], "no_findings"),
        (vec!["demo", "--json", "--changes"], "changes_requested"),
    ] {
        let output = cli(&flags);
        assert!(output.status.success());
        assert!(output.stderr.is_empty());
        let data: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(data["schema_version"], 1);
        assert_eq!(data["simulated"], true);
        assert_eq!(data["verdict"], verdict);
        assert_eq!(data["revision"], 1);
        assert_ne!(data["writer"], data["reviewer"]);
    }
}

#[test]
fn redirected_workspace_is_a_linear_demo_without_terminal_control() {
    let output = cli(&["tui", "--demo"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    for item in [
        "Offline demo",
        "atlas",
        "Validation",
        "Interrupted",
        "Codex",
        "Claude  |",
        "+   !title.is_empty()",
        "No files changed or providers contacted.",
    ] {
        assert!(text.contains(item), "missing {item}");
    }
    assert!(!text.contains('\x1b'));
}

#[test]
fn invalid_arguments_never_pollute_stdout_or_echo_input() {
    for flags in [
        vec![],
        vec!["tui"],
        vec!["tui", "--demo", "--live"],
        vec!["demo", "--json", "--json"],
        vec!["demo", "\x1b[2J"],
    ] {
        let output = cli(&flags);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
        assert!(!output.stderr.contains(&0x1b));
    }
}
