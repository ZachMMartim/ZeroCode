# ZeroCode

A local-first workspace for coordinating coding agents across providers. Built in Rust.

Imagine giving Claude Code a task, letting it delegate the implementation to Codex and asking Gemini to check an edge case. The agents can share a question, a scoped handoff or a diff without making you copy conversations between terminals. You decide which code leaves your machine and which edits land.

Try the [offline terminal workspace](#try-the-offline-demo) to draft a task, follow a simulated handoff and inspect a proposed change. The [roadmap](ROADMAP.md) covers persistent conversations, live providers and a desktop client inspired by T3 Code.

## Reopen a local workspace

Run `cargo run --locked --quiet -- tui --workspace` in a terminal at least 40 columns wide and 10 rows high. This offline workspace saves names and selections. Projects are local labels. They have no Git checkout yet. Agent profiles are offline workers with no connected provider.

1. Press `p`, type a project name and press Enter.
2. Press `t` to name a thread. Press Enter to save or Esc to cancel.
3. Press `a` to name a worker. Press Enter to assign it to this thread. Add another worker or thread to try switching.
4. Use Left and Right to change projects, Up and Down to change threads and Tab to cycle through the current project's workers.
5. Press `q` and run the command again. Check the project, thread and agent. Each thread remembers its worker.

When you redirect output, the command prints the current selection without creating a workspace. The [offline demo](#try-the-offline-demo) stays separate.

ZeroCode keeps names, profile metadata, IDs and selections until you remove them. Use non-sensitive names. On Windows the file is `%LOCALAPPDATA%\ZeroCode\workspace.db`. On Linux and macOS it is `$HOME/.zerocode/workspace.db`. The [storage permissions](#save-and-reopen-a-simulated-review) also apply here. To discard all workspace records, close ZeroCode and remove only `workspace.db` and its matching SQLite sidecar files. Saved demo runs stay in `demo.db`.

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

Use a terminal with at least 40 columns and 10 rows. If you redirect input or output or set `TERM=dumb`, the demo prints a plain summary.

Try the Validation thread to see why Claude asks Codex to revise a change.

1. Press `n` to start a draft.
2. Press `Tab` to choose Codex.
3. Type `Reject blank titles`. Use `Backspace` to delete the last character or `Ctrl+U` to clear the draft.
4. Press `Enter` to preview the task and its recipient. Press `s` to simulate the handoff.
5. Press `Tab` to inspect the diff. Codex proposes `!title.is_empty()`. Claude points out that three spaces still pass. At 100 columns or more, you can see the handoff and diff side by side.
6. Press `Esc` to return to the preview. Press `Enter` to edit the draft or `Esc` again to return to the workspace.

Each thread has a preset diff and review. Your draft changes the title and the participants. The demo never sends the draft, starts a provider or changes a file.

Each thread keeps one draft until you quit. Press `n` to resume it. A draft fits up to 64 terminal columns and 256 bytes of UTF-8 text.

While you browse, use `Tab` to switch between threads and agents. Use the arrow keys to select a row. Press `Enter` to inspect it, `?` for help, or `q` to quit. While you type, the composer treats these letter and punctuation shortcuts as text. Press `Ctrl+C` to quit from any screen.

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

## Save and reopen a simulated review

Run the following commands from the repository root. Replace `1` with the ID printed by the first command.

```sh
cargo run --locked --quiet -- demo --changes --save
cargo run --locked --quiet -- show 1
```

The first command saves the simulated review and prints its ID. Omit `--changes` to save the other verdict. The second command reads the saved steps without starting a turn. A completed review still needs your decision. If a save stops after the writer reservation, the run shows an interruption and unknown usage.

To inspect the same run in the terminal workspace, run `cargo run --locked --quiet -- tui --show 1` with the saved ID. The timeline opens on the last recorded step. Press `Up` or `Down` to inspect a step and `Esc` or `q` to quit. The viewer cannot retry the task or approve a change. Redirecting input or output prints the same summary as `show`.

Only `demo --save` writes history. Use `--json` separately. The interactive demo still keeps drafts in memory.

On Windows, the file is `%LOCALAPPDATA%\ZeroCode\demo.db`. On Linux and macOS, it is `$HOME/.zerocode/demo.db`. ZeroCode keeps run IDs, reservations, event types, patch revisions, and timestamps. It does not save the prompt, source, or review text. Entries have no expiry.

On Windows, ZeroCode checks `%LOCALAPPDATA%`, the ZeroCode folder, the database and its sidecar files. You or the local Administrators group must own each item. ZeroCode accepts standard access rules that grant permissions only to you, SYSTEM and local Administrators. It refuses shared or unsupported rules and leaves permissions unchanged.

On Linux and macOS, the account running ZeroCode must own the home directory, the state directory, the database and its sidecar files. Other users and groups must have no write access to the home directory and no access to the state directory.

ZeroCode refuses to open saved runs if the database or a SQLite sidecar file has more than one hard link. To discard all saved simulations, close ZeroCode and remove the demo database and any matching SQLite sidecar files.

## Where code goes

The planned integrations use the official Codex, Claude Code and Antigravity CLIs with your own sign-in. Local orchestration still sends selected data to model providers. The workspace will preview each transfer and distinguish an agent's suggestion from permission to act. A Git worktree keeps changes separate but shares repository state. See the [security model](SECURITY.md) and [provider requirements](docs/providers.md).

## Contribute

Start with the [Phase 1 issues](https://github.com/ZachMMartim/ZeroCode/milestone/1), [terminal design brief](docs/ux.md) or [Rust architecture](docs/engineering.md). The [contributor guide](CONTRIBUTING.md) covers testing and the [engineering loop](docs/engineering-loop.md) describes independent review and merge checks.

[MIT license](LICENSE)
