# ZeroCode

A local-first workspace for coordinating coding agents across providers. Built in Rust.

Imagine giving Claude Code a task, letting it delegate the implementation to Codex and asking Gemini to check an edge case. The agents can share a question, a scoped handoff or a diff without making you copy conversations between terminals. You decide which code leaves your machine and which edits land.

Try the [offline terminal workspace](#try-the-offline-demo) to draft a task, follow a simulated handoff and inspect a proposed change. The [roadmap](ROADMAP.md) covers cross-provider messaging, live providers and a desktop client inspired by T3 Code.

## Reopen a local workspace

From a terminal at least 40 columns wide and 10 rows high, run

```sh
cargo run --locked --quiet -- tui --workspace
```

1. Press `p`, type a project name and press Enter. Press `t` to create a thread.
2. Press `a` to name an offline worker. For a different profile, press `f`, enter a name, provider ID and model ID, then choose a role. Use labels only. Never enter an API key. These profiles work locally even when no provider is connected.
3. Press Enter to open the selected thread. Use `m` to write a local message, `k` to assign a task to the selected agent or `d` to edit the draft. Enter saves locally. Esc cancels. Nothing runs or leaves the machine.
4. Press Esc to return to the workspace. Use Left and Right to change projects, Up and Down to change threads and Tab to switch agents. Each task keeps its original owner.
5. Press `q` outside an editor. Run the command again to reopen the last project, thread and agent. Redirecting output prints only the current selection and never creates a workspace.

### Read and edit a thread

Threads open at the newest entry. Use Up and Down to move between entries and Left and Right to scroll longer text. New entries count as unread until you press `r` to mark the loaded entries as read. Each thread has its own draft. To clear it, remove its text and press Enter. Messages, tasks and drafts accept one line of up to 4,096 bytes. Use non-sensitive text.

### Manage a project

- Press `e` to rename the project. Its ID and threads stay the same.
- To link a checkout, launch the installed binary from a Git worktree root and press `w`. This stores the current directory path. Press `i` to check the link and the selected profile. If the path moves, start at the new root and press `w` again. ZeroCode checks the directory and Git marker. It does not run Git or modify the checkout.
- If a turn was interrupted, press `i`. Use Tab on the main screen to select the original profile if needed. Check the original provider independently. Only after you know the turn ended, press `c` in the details screen and confirm with `y`. This clears the interruption. It cannot determine usage or start another turn.

### Retention and deletion

The workspace keeps records until you delete them. On Windows the database is `%LOCALAPPDATA%\ZeroCode\workspace.db`. On Linux and macOS it is `$HOME/.zerocode/workspace.db`. The [storage permissions](#save-and-reopen-a-simulated-review) also apply here. The [offline demo](#try-the-offline-demo) uses separate storage.

Select a project and press `x` to review what will disappear. Press Esc to cancel or `y` to delete its threads, messages, drafts, tasks, profiles and checkout link. Resolve all interrupted turns first. Numeric IDs stay reserved. Other projects, saved demos and files in the checkout stay intact. Deletion cannot erase copies in backups or guarantee secure removal from disk.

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
