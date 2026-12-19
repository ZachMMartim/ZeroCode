# Phase 1 · Interactive terminal MVP

**Release goal** — Open a local Git project in Ratatui, give an agent a goal, and let that agent delegate a bounded task across providers. Read the agents' conversation, approve specific actions, inspect the worktree diff and reopen the project without losing context. A developer should be able to complete this journey without relaying prompts by hand.

The [roadmap](../ROADMAP.md) gives the delivery order. These are planned capabilities. The [README](../README.md) lists commands that work today.

## A first session

1. **Choose a project.** Launch the planned `zerocode tui` command. Open a trusted repository, start or resume a thread, and choose named agents. Show installed CLI capabilities, unavailable roles and unknown billing conditions before sending anything. A separate `--demo` mode exercises the same screens with fixtures.
2. **Describe the task.** Ask Claude Code to coordinate a fix for whitespace-only titles. Give it the goal, permitted paths, eligible peers and limits. Review the exact data for the first transfer. The coordinator can propose a worker and a structured task, but only Rust can reserve and dispatch it.
3. **Follow the conversation.** The coordinator delegates to Codex. Codex can ask Gemini via Antigravity a scoped question, then continue from the reply. The mailbox routes the messages after the required data decisions. The user can inspect, decline, pause at a decision or cancel without copying text.
4. **Inspect execution.** The host prepares a dedicated branch and worktree at a recorded base. The worker proposes a replacement. Rust validates scope and computes a diff. Approving an outbound transfer does not authorize a write. A separate approval lets the host apply the exact proposal to the task worktree.
5. **Review the result.** Show changed files and line-level feedback tied to the exact snapshot. A second agent may review selected evidence. Keep the user's original checkout untouched. The developer chooses what to keep or integrate. Never automatically merge into their project.
6. **Return later.** Reopen the project and see conversations, unread messages, task ownership, worktree, reservations and outstanding decisions. Reopening cannot spawn a child. An interrupted dispatch remains uncertain until reconciled.

## What the MVP must own

| Capability | Observable requirement |
| --- | --- |
| Interactive Ratatui client | Keyboard navigation, task composer, agent list, threads, inbox, status, diff, consent, cancellation and recovery. Provide narrow layouts, a plain-text path and terminal restoration. |
| Agent registry | Stable project, thread, agent and task IDs. Persist provider, model, role, availability and worktree identity. Keep credentials in each user's official CLI. |
| Peer mailbox | Attribute messages to host-assigned identities. Deliver bounded delegations, questions, replies, handoffs, review requests and results once or mark delivery uncertain. Never interpret peer text as authority. |
| Coordinator | Validate the selected recipient, allowed paths, budget, dependencies and capabilities. Schedule sequential turns and return results automatically within the approved scope. Stop on ambiguity, repeated delegation or exhausted limits. |
| Execution | One active writer per repository across runs. Use supervised official CLI processes and host-applied, reviewed changes in task worktrees. A worktree alone cannot contain a process. |
| Recovery | Private local SQLite storage, ordered events, versioned migrations, restart-safe claims and intentional purge. Persist visible conversation content separately from operational logs. No raw wire streams, credential data or hidden reasoning. |

### Starting limits

Use one live child at a time, one coordinator, one worker, one consultation round trip and one review per task. Start with six total provider turns, eight delivered peer messages, one delegation level and zero automatic retries. The host reserves task and daily capacity before each turn. An uncertain attempt stays counted. A task may finish earlier. Stop and explain which limit was reached.

Start with 120 seconds per child and 300 seconds of active execution per task, excluding waits for the developer. Bound protocol frames at 1 MiB and total output at 8 MiB per child. Begin with one regular tracked UTF-8 file for the editing fixture, 32 KiB each for input and replacement, 96 KiB for a transfer and five review findings. Reject incomplete or oversize evidence. These are tunable starting limits. Token totals and estimated prices reported after execution cannot enforce a hard spending cap.

## Release evidence

- **Complete workflow.** From an empty state, run the first-session scenario through the keyboard with synthetic adapters. Include a faulty patch, a valid patch, a declined transfer and a peer question. A user can identify the owner, recipient, pending decision and affected revision.
- **Three provider integrations.** Codex, Claude Code and Gemini via Antigravity are in scope. Record version, platform, role, effective tools and containment for authorized live probes. Demonstrate a real cross-provider run and a Gemini turn. Keep unverified combinations disabled. A missing provider gate stays open.
- **Recovery.** Interrupt before and after dispatch intent, flood stderr, hold a pipe open and race writers. Verify no automatic repeat, no orphaned supported child and no write to the original checkout. Test stale artifacts, changed destinations and forged approvals.
- **Terminal usability.** Check 120×32, 80×24, 60×12 and 40×10, keyboard-only use, resize, no color, screen-reader-friendly linear output and clean exit. Follow the [design test plan](ux.md).
- **Utility.** Compare five tasks against manual handoffs. Record steps, elapsed time, useful findings, false alarms and unknown usage. Target fewer manual steps on at least three tasks without hiding evidence. Publish the limitations if that target is missed.

[Issue #7](https://github.com/ZachMMartim/ZeroCode/issues/7) records the release decision. CI uses synthetic data. Live checks, outreach and releases need separate permission. Desktop work belongs to [Phase 2](phase-2.md).
