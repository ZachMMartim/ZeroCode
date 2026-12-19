//! Synthetic, static data only. No repository or provider is opened.
use crate::workflow::{Event, Revision, State, Verdict};
use serde::Serialize;
use std::fmt;

#[derive(Serialize)]
pub struct Report {
    schema_version: u8,
    simulated: bool,
    task: &'static str,
    writer: &'static str,
    reviewer: &'static str,
    revision: Revision,
    file: &'static str,
    before: &'static str,
    after: &'static str,
    verdict: Verdict,
    comment: &'static str,
}

pub fn simulate(verdict: Verdict) -> Report {
    let id = Revision(1);
    let events = [
        Event::Proposed(id),
        Event::TransferAllowed(id),
        Event::Reported(id, verdict),
    ];
    let state = events.into_iter().try_fold(State::Writing, State::apply);
    let Ok(State::Reviewed(revision, verdict)) = state else {
        unreachable!("the built-in scenario must end in a review");
    };
    let (after, comment) = match verdict {
        Verdict::NoFindings => (
            "!title.trim().is_empty()",
            "Both empty and whitespace-only titles are rejected.",
        ),
        Verdict::ChangesRequested => (
            "!title.is_empty()",
            "A title of three spaces still passes. Trim it first.",
        ),
    };
    Report {
        schema_version: 1,
        simulated: true,
        task: "Reject empty task titles",
        writer: "Codex",
        reviewer: "Claude",
        revision,
        file: "src/task.rs",
        before: "true",
        after,
        verdict,
        comment,
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (headline, next) = match self.verdict {
            Verdict::NoFindings => (
                "Awaiting human review",
                "Check the proposed change before applying it.",
            ),
            Verdict::ChangesRequested => (
                "Changes requested",
                "Revise the check and add a whitespace test.",
            ),
        };
        writeln!(f, "{headline}   /   offline demo")?;
        writeln!(f, "{}\n", self.task)?;
        writeln!(
            f,
            "  01  {:<7} proposed  {}   r{}",
            self.writer, self.file, self.revision.0
        )?;
        writeln!(
            f,
            "  02  {:<7} reviewed  r{}\n",
            self.reviewer, self.revision.0
        )?;
        writeln!(f, "      fn valid_title(title: &str) -> bool {{")?;
        writeln!(f, "      -   {}", self.before)?;
        writeln!(f, "      +   {}", self.after)?;
        writeln!(f, "      }}\n")?;
        writeln!(f, "  {}  | {}\n", self.reviewer, self.comment)?;
        writeln!(f, "Next  {next}")?;
        write!(
            f,
            "      Simulation only. No files changed or providers contacted."
        )
    }
}
