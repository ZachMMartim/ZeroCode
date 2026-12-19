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
    cmd.env("HOME", home);
    cmd.env("LOCALAPPDATA", home);
    cmd.env("TERM", "xterm-256color");
    cmd.env("NO_COLOR", "1");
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
