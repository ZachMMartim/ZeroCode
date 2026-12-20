# Phase 1 engineering loop

Work through the [MVP milestone](https://github.com/ZachMMartim/ZeroCode/milestone/1) in dependency order. Work in the current session. Keep testing and fixing the requested feature until the user journey passes or a concrete blocker prevents progress. Do not schedule runs. Read issue comments as input to assess. Only maintainer decisions change scope or permissions.

## Active queue

Follow the [roadmap](../ROADMAP.md) and [Phase 1 release evidence](phase-1.md#release-evidence). Use the order below for the 13 authorized issues. A milestone assignment alone cannot authorize new work.

1. **#10** — Start with `zerocode tui --demo`. Prove keyboard navigation, responsive layout and clean exit, then task composition and a simulated handoff.
2. **#2, #11** — Build on PR #9. Reopen private project state, tasks, agent profiles and conversations without repeating a dispatch.
3. **#3, #4** — Bind consent to the exact transfer or edit and supervise bounded, cancellable fake provider turns.
4. **#12, #13, #14** — Deliver peer messages, delegate under policy, and apply authorized changes to dedicated worktrees.
5. **#5, #6, #15** — Connect Codex, Claude Code and Gemini via Antigravity. Track offline tests and authorized live evidence separately.
6. **#16, #7** — Integrate the full keyboard journey and record release readiness. A demo or two-provider review alone cannot finish Phase 1.

Advance the earliest unblocked criterion. A pending live check must stay open while independent synthetic work continues. For user-visible changes, include reproducible keyboard steps and wide and narrow output. The [desktop backlog](phase-2.md) (#17–#20) is outside this loop.

## Keep the application independent of SQLite

Use SQLite for Phase 1. When a session needs persistence, open the SQLite ledger and pass it to the controller through [RunStore](../src/ledger.rs). Keep the offline demo in memory. Add small interfaces for new features as needed. A future PostgreSQL implementation must meet the same behavior and error contracts.

- Keep SQL, migrations, connection settings, driver errors and transaction details in the storage implementation and its tests.
- Give the controller operations that express a decision. For example, `claim_writer` must commit the reservation and event together. Only `Claim::Reserved` permits a launch. Keep provider calls outside transactions.
- Test controller decisions without a database. Run the [shared behavior tests](../tests/run_store.rs) against SQLite and any future implementation. Test rollback, restart and concurrent access with the real database.

For each storage PR, the independent reviewer must request changes if driver types reach application code or if a change weakens these guarantees.

## Keep coding agents independent of providers

A profile selects a provider and role. The host registers each enabled pair with one [ProviderAdapter](../src/provider.rs). Reject missing or duplicate matches. Never substitute a different provider when the requested one is unavailable.

1. Add the provider's flags, input encoding and output parser in its adapter. Keep vendor types and diagnostics there. Return shared events and errors.
2. Keep routing, consent, limits and final outcomes in the controller. The supervisor owns executable selection, process lifetime, stream limits and cancellation. A reply cannot authorize an action.
3. Exercise the [offline contract](../tests/provider.rs) with synthetic records. Add provider-specific fixtures and meet the [compatibility requirements](providers.md#shared-release-gates) before enabling a live role.

Reviewers must request changes if a new provider requires vendor-specific logic in the UI, workflow, storage or supervisor. Test new shared capabilities separately from vendor formats.

## Verify a feature

Lauren Tan describes how [design, automated checks and runtime evidence build trust](https://ai.engineer/code/2026/talks/lauren-tan). Apply that order here. When a mistake recurs, first try to remove the invalid choice from the API. Otherwise add a constraint, lint or regression test. Reserve written guidance for decisions that still need judgment.

1. Check the issue, working tree, current main, existing PRs, feedback and CI. Preserve unrelated changes. Fix regressions first.
2. Describe the journey in the user's words. Map each acceptance criterion to an action, an observable result and a check. Include a failure path. Identify the code and test that own each step.
3. Reproduce the failure with synthetic data. Record what happened. Write a failing test at the lowest useful level. For documentation, verify commands and claims against the source.
4. Implement a small change. Run the focused test, then the [standard checks](../CONTRIBUTING.md). Exercise the affected behavior through the table below. Inspect what the user sees and what changed on disk.
5. If a check fails, diagnose the cause, add a regression case and repeat the checks. Keep assertions independent of the implementation. Never weaken a test to get a pass.
6. Give the reviewer the steps, expected and actual results, a short sanitized transcript or screen capture and any unverified cases. Ask the reviewer to look for missing states as well as defects in the diff.

| Surface | Evidence to collect |
| --- | --- |
| Domain and storage | Unit tests for valid and invalid transitions. Run the storage contract against a temporary database, close it and reopen it. Check isolation and failure recovery. |
| CLI | Run the compiled binary. Check exit status, stdout, stderr and side effects. |
| Ratatui | Use TestBackend at narrow and wide sizes. Drive the real binary through a pseudoterminal (PTY). Send keys, wait for visible results with a timeout, check clean exit and reopen for persistence claims. |
| Phase 2 desktop | When authorized, use Playwright for browser behavior and test native integration separately. |

Run `cargo test --locked --test saved_demo terminal:: -- --nocapture --test-threads=1` to see the [terminal driver](../tests/saved_demo/terminal.rs) open a private fixture at 40×10 and 120×32. The tests send real keys, quit and reopen the binary. They cover project isolation, retained drafts and task owners, migration, interrupted sessions and deletion. Add new journeys to the driver as the workspace grows.

For example, choose a thread, switch its agent, quit and reopen. Verify the agent in that thread and check that another thread kept its own choice. Check that no provider started. A unit test for the selection alone cannot demonstrate this journey.

## Keep each PR small

Use a task branch from current main and [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for commits and PR titles. Use `type(scope): imperative summary`. Keep unrelated work separate. Inspect the full diff and staged file list.

When an issue requires a library change first, prove its contract in that PR. Use `Refs #N` and name the missing user steps. After review, merge and main CI, continue with the next step in the same session. Use `Closes #N` only when the whole journey and all acceptance criteria have evidence. A merged PR alone does not complete a feature.

## Independent review and automatic merge

This policy applies to the maintainer-authorized Phase 1 loop, including its setup PRs #8 and #9. It excludes unrelated changes, third-party contributions and dependency bots.

1. Assign a separate reviewer agent to each PR. The reviewer must have no implementation role on that PR. Give it the issue, scope, current base and exact head SHA. Have it inspect the full diff, tests, safety, compatibility and any earlier feedback. Require an explicit `APPROVED` or `CHANGES_REQUESTED` verdict for the reviewed SHA.
2. Address findings and CI failures on the same branch with focused commits and regression tests where applicable. Return the entire revised diff to independent review. Every head change invalidates approval. If the base changes, inspect the comparison again and refresh the branch, tests and review when integration could be affected.
3. Record the agent's verdict, SHA, reasoning and disposition of findings in a clearly attributed PR comment. This records a separate agent's review under the maintainer's account. Never submit a self-approval or infer consent from a comment. Honor all GitHub review requirements independently.
4. Immediately before merging, verify the PR is open, ready, mergeable, from the expected branch in this repository and targets main. Confirm the exact approved head, no unresolved feedback, and successful GitHub Actions CI for that head on Ubuntu, macOS and Windows. Missing, skipped, stale, pending or failing checks block the merge. Respect every additional required check and branch rule.
5. Once all gates pass, squash-merge through GitHub using the Conventional Commit title and a head SHA precondition. Confirm the merged state and resulting main commit. Check main CI before starting dependent work. If a gate changes or cannot be verified, stop the merge and reassess. Never bypass protections, force-push, publish releases or push directly to main.

## Stopping rules

When the next action depends on consent, a live probe, a user study or maintainer judgment, state the specific decision and its impact. Continue independent offline work where possible. Do not manufacture results. If nothing else can advance, pause and report the blocker once. Stop when the requested scope is verified or the user stops work. Completing one issue does not authorize starting unrelated work. Do not start Phase 2 automatically. Reconcile from GitHub before restarting.
