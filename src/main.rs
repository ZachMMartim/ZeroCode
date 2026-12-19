use std::io::{self, Write};
use std::process::ExitCode;
use zerocode::{demo::simulate, workflow::Verdict};

mod saved;
mod tui;

const HELP: &str = "zerocode demo [--changes] [--json | --save]
zerocode show <id>
zerocode tui --demo
zerocode tui --workspace
zerocode tui --show <id>

Simulate a cross-provider code review without a login or network access.

  tui --workspace  Save local projects, threads and offline agent choices
  tui --demo  Explore the offline project with the keyboard
  tui --show  Inspect saved steps with the arrow keys
  --changes   Show a review that catches a whitespace bug
  --save      Save the demo and print its run ID
  show <id>   Inspect a saved demo without running it
  --json      Print a single JSON report
  -h, --help  Show this help";

fn run() -> io::Result<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|v| v.to_str()) {
        Some("tui") => {
            let mode = args.next();
            if mode.as_deref() == Some("--workspace".as_ref()) && args.next().is_none() {
                return saved::workspace();
            }
            if mode.as_deref() == Some("--show".as_ref()) {
                return show(args, true);
            }
            if mode.as_deref() != Some("--demo".as_ref()) || args.next().is_some() {
                return Ok(usage_error());
            }
            return match tui::run() {
                Ok(()) => Ok(ExitCode::SUCCESS),
                Err(err) if err.kind() == io::ErrorKind::BrokenPipe => Err(err),
                Err(_) => {
                    eprintln!("Cannot display the workspace. Try zerocode demo for plain output.");
                    Ok(ExitCode::FAILURE)
                }
            };
        }
        Some("demo") => {}
        Some("show") => return show(args, false),
        Some("-h" | "--help") => {
            writeln!(io::stdout(), "{HELP}")?;
            return Ok(ExitCode::SUCCESS);
        }
        _ => return Ok(usage_error()),
    }
    let mut changes = false;
    let mut json = false;
    let mut save = false;
    for arg in args {
        match arg.to_str() {
            Some("--changes") if !changes => changes = true,
            Some("--json") if !json && !save => json = true,
            Some("--save") if !save && !json => save = true,
            Some("-h" | "--help") => {
                writeln!(io::stdout().lock(), "{HELP}")?;
                return Ok(ExitCode::SUCCESS);
            }
            _ => return Ok(usage_error()),
        }
    }

    let verdict = if changes {
        Verdict::ChangesRequested
    } else {
        Verdict::NoFindings
    };
    if save {
        return saved::save_demo(verdict);
    }
    let mut out = io::stdout().lock();
    let report = simulate(verdict);
    if json {
        serde_json::to_writer(&mut out, &report)?;
        writeln!(out)?;
    } else {
        writeln!(out, "{report}")?;
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn show(
    mut args: impl Iterator<Item = std::ffi::OsString>,
    interactive: bool,
) -> io::Result<ExitCode> {
    let Some(id) = args.next().and_then(|s| s.to_str()?.parse().ok()) else {
        return Ok(usage_error());
    };
    if args.next().is_some() {
        return Ok(usage_error());
    }
    saved::show(id, interactive)
}

fn usage_error() -> ExitCode {
    eprintln!("Invalid command or arguments. Try zerocode --help.");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(_) => {
            eprintln!("Could not write the report. Check the output destination.");
            ExitCode::FAILURE
        }
    }
}
