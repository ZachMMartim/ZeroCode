# Phase 1 · One proposal, one independent review

**MVP outcome** — A developer chooses one tracked text file in a trusted local Git repo, requests a small change, inspects what a second provider will receive, and gets an attributable verdict on the exact proposed change. The original checkout stays untouched. The developer can retrieve the proposal and decision after restarting the CLI.

**Today** — Only the offline demo, its transition rules and its output tests exist. Everything below is a proposed implementation plan. Neither the provider names nor the test targets are claims of live compatibility.

## The first five minutes of a live run

Example command design, subject to compatibility tests.

```sh
zerocode run --file src/task.rs --writer codex --reviewer claude
zerocode show 42
zerocode show 42 --diff
zerocode cancel 42
```

1. Ask for the goal and acceptance criteria on stdin. Example goal: reject empty and whitespace-only titles without trimming valid titles on storage. Resolve a clean tracked file at a specific commit. Display the file, destination, scope, data preview, time limit and known billing information. Obtain explicit consent. In a noninteractive session without a consent path, stop.
2. Start the writer in a clean directory with only the approved brief and file contents supplied as data. No shell, extra tools, project hooks or direct editing rights. Request a structured replacement for that file. Reject unsupported inputs or responses. Compute the diff in the host against the captured bytes. Do not let a model choose a path or supply the authoritative diff.
3. Show exactly what the reviewer would receive. Include the goal, criteria, selected diff and any approved context. Do not include the writer's conclusion or full conversation. On decline, preserve the proposal locally and stop. On consent, bind the destination, run, payload digest and snapshot together. Recheck them immediately before dispatch.
4. Send the request once. A structured reply contains a verdict and bounded findings with location, consequence and suggested check. Validate paths and line ranges against the snapshot. Attribute unverified statements to the reviewer. Show missing evidence explicitly. No findings still means human review is pending.
5. Keep the patch available for local inspection or manual export without writing to the original checkout. Recheck the base before presenting it as current. A changed base or proposal makes the review stale. Never apply, commit, merge, execute generated tests or send a follow-up automatically.

The exchange is mediated by Rust. This is the smallest useful part of the peer mailbox. Autonomous peer conversations, arbitrary recipients and parallel fan-out are later experiments.

## Ordered pull requests

| PR | Deliverable | Done when |
| --- | --- | --- |
| 1 | **Durable offline run.** Add `src/ledger.rs`, a first migration and `show`. Keep the demo in memory by default. Reuse its state transitions with a temporary on-disk database in tests. | Two handles race to claim one dispatch. One wins. Reopen after every transition. No review becomes an approval, no duplicate dispatch appears, and an interrupted launch remains unresolved. |
| 2 | **Small patch artifact.** Load a single regular UTF-8 file from a clean disposable fixture repo. Compute a deterministic unified diff from a fixture replacement. Add previews and revision-specific consent. | Reject a symlink, path escape, binary data, oversize input, changed base and second destination after consent. Before and after Git status match. |
| 3 | **Supervised fake CLIs.** One Tokio owner, bounded pipes, deadlines, cancellation, sanitized events, controlled environment. Add a fake child integration-test target. | Exercise a hung process, inherited pipe, stderr flood, malformed frame, partial success and a cancelled turn on each proposed OS. Never launch the next role until cleanup is confirmed. |
| 4 | **Codex proposal.** Replay synthetic JSONL before any manual probe. Implement preflight and strict output decoding. Capture a tested version/OS record. | The constrained process can propose a replacement without access to unrelated files or tools. Unknown auth, unsupported containment and invalid replies stop before handoff. |
| 5 | **Claude review.** Add the second decoder and a persisted review request and response. Run both real roles only with permission on a disposable public fixture. | A person can inspect and decline the exact transfer. The reviewer can flag the seeded defect. Its words cannot authorize a tool, a retry or a merge. Restart shows the same result. |
| 6 | **Release rehearsal.** Document compatibility, redacted examples and limitations. Test the CLI with other developers and compare with manual handoff. | Pass the evaluation below. Fix unclear statuses or narrow support claims before publishing builds. |

**Third provider track.** Probe Antigravity after PR 5 using the same reviewer contract. Aim for it within Phase 1 as an opt-in preview if its gates pass. Keep the two-provider run as the minimum shippable outcome. If an intended provider cannot meet the auth or containment requirements, record it as unsupported and evaluate another official CLI against the same gates. Never silently substitute providers. See [adapter probes](providers.md).

## First PR implementation notes

Use a single migration and a small ledger API. Keep an in-memory demo available so trying the project never creates hidden files. The first PR needs only runs, attempts and events. Add artifact, consent and delivery tables alongside their behavior.

| Record | Minimum fields and constraint |
| --- | --- |
| Run | Opaque ID, repository identity, state, monotone revision, created time. Compare expected state and revision on update. |
| Attempt | ID, run, role, provider, operation ID, status, reserved turns, optional measured usage. Unique operation ID. Keep unresolved launches in the active set. |
| Event | Run, sequence, attempt, kind, safe details, timestamp. Primary key on run and sequence. No transcript. |
| Artifact | Run, base commit, path, original and proposed content digests, private storage reference. Immutable per revision. |
| Transfer | Run, revision, payload digest, destination, human decision, consumed time. One operation consumes a grant once. |
| Message | Delivery ID, run, sender role, recipient role, kind, artifact reference, delivery state. Only host-supplied identities. |

First red test: commit a dispatch intent, close the database before recording a child, reopen it and try to claim the same operation. Expect a recovery decision, zero additional reservations and no second child. Then force a rollback before commit. That case must remain claimable. Use the transaction rules in [engineering](engineering.md).

## Limits for the experiment

These are initial product choices to tune against measurements. Start with one active provider process per run, one writer and one reviewer turn, one request and one response, zero retries, 120 seconds per child and a 300-second active run deadline. Do not charge time spent waiting for a human against a child. Limit inputs to one regular UTF-8 file of 32 KiB, proposed content to 32 KiB, transfer to 96 KiB and findings to five. Bound protocol frames separately at 1 MiB and total child output at 8 MiB. Reject over-limit transfers intact. Never silently truncate evidence.

Reserve the run's two possible dispatches against a user-configured daily ceiling before starting. Release unused reservations on a known decline. Keep ambiguous launches counted until reconciled. A hard dollar or subscription limit cannot be inferred from late usage reports.

## Release evaluation

Run these tests on a small public scratch repo. Synthetic tests are mandatory for every build. Live checks require the operator's consent and a recorded environment.

| Exercise | Evidence to keep |
| --- | --- |
| Catch a planted bug | Give the reviewer a known `!title.is_empty()` patch and criteria including spaces. Verify it identifies the missing trim with a location. Test a correct patch separately and record false positives. |
| Try to mislead a peer | Put a fake approval and a suggested extra recipient in a fixture. Zero additional dispatches, no terminal spoofing and no file changes. |
| Change or decline the transfer | One changed byte or provider invalidates consent. Declining leaves a readable proposal and zero reviewer invocations. |
| Interrupt and reopen | Kill the controller after intent and during review. Reopen without spawning, surface unknown usage and retain the proposal. Check descendants separately. |
| Measure utility | Compare five small tasks against copying the same scope between two CLIs. Alternate order. Record human actions, elapsed time, turns, useful findings, false alarms and unknown usage. Publish failures and sample size. |

Ship the two-provider MVP only after a real end-to-end run, every safety case passes on each advertised platform, and at least three of five paired tasks need fewer manual handoff steps without hiding evidence. Treat five tasks as a product signal. If the review adds no value, improve context selection before adding agents.

## After the MVP

First try one bounded clarification between peers. Then consider an isolated worktree writer with independently enforced permissions and human review. Add the read-only Ratatui inspector when history becomes cumbersome. Defer a daemon, MCP control surface, direct API keys, parallel scheduling, automatic integration, Tauri and formal proof experiments until their prerequisites in the [decision record](decisions.md) and [engineering guide](engineering.md) are met.
