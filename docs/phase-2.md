# Phase 2 · Desktop workspace

Use [T3 Code](https://github.com/pingdotgg/t3code) as a reference for moving quickly between a project, a conversation and code. Give ZeroCode its own interaction design around cross-provider handoffs. A developer should be able to leave the TUI, open the same project on desktop and pick up the exact pending decision.

## From left to right

- **Project sidebar.** Switch repositories and threads. Show unread activity and blocked decisions without moving the selection.
- **Conversation.** Keep the task brief, agent identities, replies and drafts together. Surface delegation as a traceable handoff with a recipient, scope and status. Let users drag a task onto an agent or choose the same action from the keyboard.
- **Inspection pane.** Open the worktree, changed files, line findings, pending transfer or approval. A changed revision invalidates the decision. Keep the original prompt and evidence accessible.
- **Terminal drawer.** Open a worktree-bound terminal deliberately. Show its directory and lifetime. Agent output cannot submit terminal input.

## Build sequence

| Issue | Scope | Proof |
| --- | --- | --- |
| [#17](https://github.com/ZachMMartim/ZeroCode/issues/17) | Tauri shell, React and strict TypeScript over a versioned Rust interface | Open a TUI fixture, reconnect after dropped events and reject unauthorized IPC |
| [#18](https://github.com/ZachMMartim/ZeroCode/issues/18) | Project sidebar, searchable threads, agent selection and conversation composer | Preserve drafts, focus and unread state when switching projects |
| [#19](https://github.com/ZachMMartim/ZeroCode/issues/19) | Worktree inspection, diffs, findings and integrated terminals | Bind evidence to a revision, prevent unintended commands and clean up terminal sessions |
| [#20](https://github.com/ZachMMartim/ZeroCode/issues/20) | Visual delegation, keyboard alternatives and cross-client validation | Run the same task through both clients with identical policy decisions and no duplicate launches |

Keep authorization, scheduling, provider execution, Git, budgets and SQLite in Rust. The webview receives scoped snapshots and events and submits typed commands. It cannot mint approvals, access raw credentials or issue arbitrary shell commands. Keep the terminal binary buildable without Node or a desktop webview.

## Completion criteria

Reproduce the Phase 1 workflow across clients, including a task started in one client and resumed in the other. Show an unavailable provider, a declined handoff and a stale patch. Verify keyboard parity, screen-reader labels, focus order, window resizing, integrated terminal teardown and documented support on each advertised platform.

This phase is [planned separately](https://github.com/ZachMMartim/ZeroCode/milestone/2). The Phase 1 engineering loop stops before desktop implementation.
