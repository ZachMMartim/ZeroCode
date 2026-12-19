use std::io::{self, Write};
use std::process::ExitCode;
use zerocode::{demo::simulate, workflow::Verdict};

const HELP: &str = "zerocode demo [--changes] [--json]

Simulate a cross-provider code review without a login or network access.

  --changes   Show a review that catches a whitespace bug
  --json      Print a single JSON report
  -h, --help  Show this help";

fn run() -> io::Result<ExitCode> {
    let mut args = std::env::args_os().skip(1);
    let mut out = io::stdout().lock();
    match args.next().as_deref().and_then(|v| v.to_str()) {
        Some("demo") => {}
        Some("-h" | "--help") => {
            writeln!(out, "{HELP}")?;
            return Ok(ExitCode::SUCCESS);
        }
        _ => return Ok(usage_error()),
    }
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
    eprintln!("Expected zerocode demo [--changes] [--json]. Try zerocode --help.");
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
