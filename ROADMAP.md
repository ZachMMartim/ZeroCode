# ZeroCode roadmap

**The first release is an interactive terminal workspace for a team of coding agents.** A successful demo starts with a developer assigning a goal and ends with a reviewable change in a dedicated worktree. Agents exchange the intermediate messages themselves.

## Today

The [local workspace](README.md#reopen-a-local-workspace) saves conversations, task owners, unread state, drafts, named profiles and checkout links. Reopening restores the current selection. In the [offline demo](README.md#try-the-offline-demo), you can choose a thread and agent, draft a task and follow a simulated handoff. Each thread has a preset diff and reviewer feedback. Demo drafts last until you quit. The CLI can [save and reopen either simulated review](README.md#save-and-reopen-a-simulated-review). The [workflow](src/workflow.rs) checks ordering and revision identity. [SQLite writer reservations](src/ledger.rs) survive a restart within one run. The workspace cannot launch agents yet.

## [Phase 1 · Interactive TUI MVP](docs/phase-1.md)

Build the visible workflow early. Replace fixtures with durable state, a bounded scheduler and official CLI adapters as each capability is ready.

| Delivery order | What a developer can do | GitHub issues |
| --- | --- | --- |
| 1. Navigate | Run a keyboard-driven Ratatui session, compose a task and follow a simulated handoff | [#10](https://github.com/ZachMMartim/ZeroCode/issues/10) |
| 2. Return | Reopen a project, agent profiles and conversations without repeating work | [#2](https://github.com/ZachMMartim/ZeroCode/issues/2), [#11](https://github.com/ZachMMartim/ZeroCode/issues/11) |
| 3. Control | Inspect the exact action, grant or deny consent and cancel supervised processes | [#3](https://github.com/ZachMMartim/ZeroCode/issues/3), [#4](https://github.com/ZachMMartim/ZeroCode/issues/4) |
| 4. Delegate | Route peer messages and let a coordinator assign bounded work | [#12](https://github.com/ZachMMartim/ZeroCode/issues/12), [#13](https://github.com/ZachMMartim/ZeroCode/issues/13) |
| 5. Execute | Apply approved edits in task worktrees and inspect the resulting diff | [#14](https://github.com/ZachMMartim/ZeroCode/issues/14) |
| 6. Connect | Choose Codex, Claude Code and Gemini via Antigravity for supported roles | [#5](https://github.com/ZachMMartim/ZeroCode/issues/5), [#6](https://github.com/ZachMMartim/ZeroCode/issues/6), [#15](https://github.com/ZachMMartim/ZeroCode/issues/15) |
| 7. Validate | Complete a cross-provider task from the keyboard, recover it after restart and document evidence | [#16](https://github.com/ZachMMartim/ZeroCode/issues/16), [#7](https://github.com/ZachMMartim/ZeroCode/issues/7) |

[Track all Phase 1 issues](https://github.com/ZachMMartim/ZeroCode/milestone/1). The demo screen is the first increment. The [release criteria](docs/phase-1.md#release-evidence) define when the MVP is complete.

## [Phase 2 · Desktop workspace](docs/phase-2.md)

Build a desktop client inspired by [T3 Code](https://github.com/pingdotgg/t3code). Open the same projects and threads as the TUI. Bring together a project sidebar, conversations, integrated terminals, diff review, activity and drag-and-drop delegation. Keep the terminal client independently usable.

[Track the desktop milestone](https://github.com/ZachMMartim/ZeroCode/milestone/2). It has a separate backlog and requires a separate kickoff.

## Later experiments

Measure demand before adding parallel agent teams, reusable orchestration templates, direct API billing, model routing, remote execution or an MCP control server. The [architecture decisions](docs/decisions.md) explain the tradeoffs.
