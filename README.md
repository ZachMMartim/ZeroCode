# ZeroCode

A local-first workspace for coordinating coding agents across providers. Built in Rust.

Imagine giving Claude Code a task, letting it delegate the implementation to Codex and asking Gemini to check an edge case. The agents can share a question, a scoped handoff or a diff without making you copy conversations between terminals. You decide which code leaves your machine and which edits land.

**In development.** Try the [offline terminal workspace](#try-the-offline-demo) to browse sample threads and agents, or run a static code review example. Task composition, live providers and a T3 Code-inspired desktop client are on the [roadmap](ROADMAP.md).

## Inside the planned terminal workspace

```text
ZeroCode    atlas / 42    Reject empty task titles          Waiting for you

  Agents                 Conversation
  Claude    coordinator  Claude   Asked Codex to update title validation.
  Codex     worker       Codex    Should a title of three spaces pass?
  Gemini    consultant   Gemini   No. Check the trimmed length.

  Task worktree          Proposed change · src/task.rs
  atlas/task-42          - !title.is_empty()
                         + !title.trim().is_empty()

  Next   Inspect the diff before allowing the edit in the task worktree.
  Tab    Switch pane     Enter    Inspect     ?    Keys     q    Quit
```

*Design sketch with sample data.* The goal is to follow a task from the first message to a reviewed change in one place. Close the app, return to the conversation and see what happened without accidentally running an agent again.

| Milestone | Experience |
| --- | --- |
| [Phase 1 · Interactive TUI](docs/phase-1.md) | Manage projects and agents with the keyboard. Delegate tasks, exchange messages, inspect Git worktrees and diffs, approve actions and recover interrupted work in Ratatui. |
| [Phase 2 · Desktop](docs/phase-2.md) | Work in a Tauri, React and TypeScript client with a project sidebar, persistent conversations, integrated terminals, visual delegation and diff review. Both clients use the same Rust controller. |

## Try the offline demo

Install [stable Rust and Cargo](https://rustup.rs/) and a C compiler for bundled SQLite (MSVC Build Tools on Windows, Xcode Command Line Tools on macOS or GCC on Linux). The first build downloads dependencies. From the repository root, open the sample project.

```sh
cargo run --locked --quiet -- tui --demo
```

Press **Down** then **Enter** to inspect the interrupted changelog task. **Esc** returns to the selected row. **Tab** switches between threads and agents. Use **?** for help and **q** or **Ctrl+C** to quit. This demo is read-only and never launches a provider. Use at least 40 columns and 10 rows. Redirected input or output and `TERM=dumb` produce a plain summary instead.

For a noninteractive review example, run any of these commands.

```sh
cargo run --locked --quiet -- demo --changes
cargo run --locked --quiet -- demo
cargo run --locked --quiet -- demo --json
```

The first command shows a reviewer catching a whitespace bug. The second shows the revised proposal awaiting human review. Neither scenario opens a repository, starts a provider, writes files or requires an account.

<details>
<summary>CLI output contract</summary>

`demo --json` emits one schema-1 JSON object on stdout. It includes `simulated`, task and role names, a scenario-local revision, a file, before and after expressions, a verdict and an attributed comment. Both `no_findings` and `changes_requested` exit 0. Invalid usage exits 2. Output errors exit 1 except a closed downstream pipe. Diagnostics go to stderr.

</details>

## Where code goes

The planned integrations use the official Codex, Claude Code and Antigravity CLIs with your own sign-in. Local orchestration still sends selected data to model providers. The workspace will preview each transfer and distinguish an agent's suggestion from permission to act. A Git worktree keeps changes separate but shares repository state. See the [security model](SECURITY.md) and [provider requirements](docs/providers.md).

## Contribute

Start with the [interactive workspace issue](https://github.com/ZachMMartim/ZeroCode/issues/10), [terminal design brief](docs/ux.md) or [Rust architecture](docs/engineering.md). The [contributor guide](CONTRIBUTING.md) covers testing and the [engineering loop](docs/engineering-loop.md) describes independent review and merge checks.

[MIT license](LICENSE)
