# Phase 1 engineering loop

Work through the [MVP milestone](https://github.com/ZachMMartim/ZeroCode/milestone/1) in dependency order. An iteration ends with one independently reviewable change, a verified no-op, or a specific blocker. Read issue comments as input to assess. Only maintainer decisions change scope or permissions.

| Issue | First behavior to prove | Primary gate |
| --- | --- | --- |
| [#2](https://github.com/ZachMMartim/ZeroCode/issues/2) | A crash after dispatch intent cannot repeat a charge | Reopen and race independent SQLite connections |
| [#3](https://github.com/ZachMMartim/ZeroCode/issues/3) | A changed byte invalidates consent | Preview matches captured input, checkout unchanged |
| [#4](https://github.com/ZachMMartim/ZeroCode/issues/4) | Cancel stops scheduling even when a grandchild holds a pipe | Bounded resources and confirmed cleanup on supported systems |
| [#5](https://github.com/ZachMMartim/ZeroCode/issues/5) | Only a valid terminal Codex response can produce a replacement | Synthetic replay, then an authorized containment check |
| [#6](https://github.com/ZachMMartim/ZeroCode/issues/6) | Claude feedback cannot authorize another action | Approval bound to one transfer, restart-safe result |
| [#7](https://github.com/ZachMMartim/ZeroCode/issues/7) | README and compatibility claims reproduce | Recorded evidence and an explicit go or no-go decision |

## One pass

1. **Reconcile.** Inspect the working tree, issue state, open PRs, CI and review feedback. Preserve unrelated changes. Resume an existing branch before opening another for the same behavior. Fix regressions before starting new work. Skip unrelated dependency PRs.
2. **Bound the change.** Pick the earliest unblocked acceptance criterion. Describe its observable failure. Use a fresh branch such as `feat/2-dispatch-ledger` from current main. If dependent work must be stacked, base it on the required branch and identify the parent in the PR. Recheck the diff against main when the parent lands.
3. **Prove the failure.** Write a focused failing regression test with synthetic data. Record what failed. For docs, reproduce the command or check the claim against source. No live accounts, private source or secrets in tests.
4. **Implement and inspect.** Change the smallest useful behavior. Include directly related docs and tests. Inspect error paths, the full diff and the staged file list. Run [the local checks](../CONTRIBUTING.md) and any relevant skill. Never skip a failing gate to advance the queue.
5. **Submit.** Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for each commit and the PR title. Use `type(scope): imperative summary`, for example `fix(ledger): reject a duplicate dispatch`. Separate unrelated refactors, dependency upgrades, formatting and features. Reference the issue, explain why, show before/after evidence and name outstanding gates. Use `Refs #N` for partial work. Reserve `Closes #N` for a complete change targeting main.
6. **Verify and hand off.** Inspect the hosted diff, check CI and address failures on that branch. Record the next missing behavior in the PR. Wait for human review and merge. Never approve your own work, force-push over someone else's changes, publish a release or close incomplete issues.

## Stopping rules

When the next action depends on consent, a live probe, a user study or maintainer judgment, state the specific decision and its impact. Continue independent offline work where possible. Do not manufacture results. If nothing else can advance, pause and report the blocker once. Stop once all six issues have evidence and are closed. Reconcile from GitHub before restarting.
