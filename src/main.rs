use std::io::{self, Write};
use std::process::ExitCode;
use zerocode::{demo::simulate, workflow::Verdict};

mod tui;

const HELP: &str = "zerocode demo [--changes] [--json]
zerocode tui --demo

Simulate a cross-provider code review without a login or network access.

  tui --demo  Explore the offline project with the keyboard
  --changes   Show a review that catches a whitespace bug
  --json      Print a single JSON report
  -h, --help  Show this help";

fn run() -> io::Result<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|v| v.to_str()) {
        Some("tui") => {
            if args.next().as_deref() != Some("--demo".as_ref()) || args.next().is_some() {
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
        Some("-h" | "--help") => {
            writeln!(io::stdout(), "{HELP}")?;
            return Ok(ExitCode::SUCCESS);
        }
        _ => return Ok(usage_error()),
    }
    let mut out = io::stdout().lock();
    let mut changes = false;
    let mut json = false;
    for arg in args {
        match arg.to_str() {
            Some("--changes") if !changes => changes = true,
            Some("--json") if !json => json = true,
            Some("-h" | "--help") => {
                writeln!(out, "{HELP}")?;
                return Ok(ExitCode::SUCCESS);
            }
            _ => return Ok(usage_error()),
        }
    }

    let report = simulate(if changes {
        Verdict::ChangesRequested
    } else {
        Verdict::NoFindings
    });
    if json {
        serde_json::to_writer(&mut out, &report)?;
        writeln!(out)?;
    } else {
        writeln!(out, "{report}")?;
    }
    out.flush()?;
    Ok(ExitCode::SUCCESS)
}

fn usage_error() -> ExitCode {
    eprintln!(
        "Expected zerocode demo [--changes] [--json] or zerocode tui --demo. Try zerocode --help."
    );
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
