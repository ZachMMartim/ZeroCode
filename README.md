# ZeroCode

A local Rust CLI for getting a second opinion on a coding agent's patch.

The name pairs my gamertag, Zero, with a running joke about how many lines a developer writes when the agents do the typing. The review is still yours.

**Offline prototype.** Try both review outcomes without an account. The proposal, reviewers and consent step are simulated. The demo never starts a provider, reads a repository or changes files. Live orchestration is [planned for Phase 1](docs/phase-1.md).

## Try the review

Install [stable Rust and Cargo](https://rustup.rs/) and a C compiler for bundled SQLite (MSVC Build Tools on Windows, Xcode Command Line Tools on macOS or GCC on Linux). Run these commands from the repository root. The first build downloads the locked dependencies.

```sh
cargo run --locked --quiet -- demo --changes
cargo run --locked --quiet -- demo
cargo run --locked --quiet -- demo --json
```

The first command shows a subtle failure in a one-line proposal.

```text
Changes requested   /   offline demo
Reject empty task titles

  01  Codex   proposed  src/task.rs   r1
  02  Claude  reviewed  r1

      fn valid_title(title: &str) -> bool {
      -   true
      +   !title.is_empty()
      }

  Claude  | A title of three spaces still passes. Trim it first.

Next  Revise the check and add a whitespace test.
      Simulation only. No files changed or providers contacted.
```

Drop `--changes` to see the revised proposal. The reviewer has no findings. The decision still belongs to you.

### Scripting

`demo --json` emits one JSON object on stdout. Schema 1 includes `simulated`, task and role names, a revision local to the scenario, a file, before and after expressions, a verdict and attributed comment. Read `verdict` as `no_findings` or `changes_requested`. Both are valid results and exit 0. Invalid usage exits 2. Output errors exit 1, except a closed downstream pipe. Diagnostics go to stderr.

## Why this workflow?

Copying a patch between agents is easy. Remembering exactly what was sent, what was reviewed and which version is on disk is harder. The proposed live workflow will show the exact transfer, bind feedback to a snapshot and stop for a human. The first milestone covers one text file and two sequential provider turns.

The current [workflow](src/workflow.rs) rejects skipped steps, stale revisions and late replies after cancellation. Those are ordering checks. A live version also needs identity checks, isolation, durable state and provider compatibility tests. See [security boundaries](SECURITY.md).

## Project guide

| Start here | What's inside |
| --- | --- |
| [Research and decisions](docs/decisions.md) | Related tools, scope, architecture choices and when to revisit them |
| [Phase 1](docs/phase-1.md) | Six pull requests, first failing test and release criteria |
| [Rust engineering](docs/engineering.md) | Module boundaries, process supervision, SQLite recovery, TypeScript and Rattle experiments |
| [Provider research](docs/providers.md) | Codex, Claude Code and Antigravity probes, authentication and limits |
| [Terminal design](docs/ux.md) | CLI and Ratatui sketches, keyboard behavior, accessibility and design skills |

To contribute, follow the [local checks](CONTRIBUTING.md). The repo includes two optional agent skills for [terminal design](.agents/skills/terminal-design/SKILL.md) and [handoff review](.agents/skills/handoff-review/SKILL.md).

[MIT licensed](LICENSE)
