# Cross-provider workspace decisions

*Research synthesis · December 2026 · proposed product decisions*

The [terminal MVP](phase-1.md) tests whether a developer can assign work once, follow how agents coordinate across providers and inspect what changed. The offline review demo exercises one step of this journey. [Phase 2](phase-2.md) adds a desktop client over the same controller.

## What already exists

| Precedent | What to learn | What ZeroCode should test |
| --- | --- | --- |
| [T3 Code](https://github.com/pingdotgg/t3code/blob/main/docs/user/subagents.md) | Delegated child threads can already use other providers and worktrees. | Can the user verify the precise input to an independent review without opening a child chat? |
| [Claude Code teams](https://code.claude.com/docs/en/agent-teams) | Teammates coordinate through tasks and messages. Concurrent sessions come with coordination and consumption costs. | Can one bounded exchange do the job when two simultaneous contexts would waste quota? |
| [MCP Agent Mail in Rust](https://github.com/Dicklesworthstone/mcp_agent_mail_rust) | Cross-agent mail, threads, file reservations, Git history and SQLite indexing already coexist. | Does recording consent, delivery and verdict against one snapshot help the developer trust a handoff? |
| [GitHub CLI](https://cli.github.com/manual/gh_run_view) and [Lazygit](https://github.com/jesseduffield/lazygit) | Start with a result or selection and reveal details when needed. | Can the person returning to a terminal locate the disputed line and decide what to do in ten seconds? |

Avoid “first” or “only” claims. Show a reproducible task where a second provider locates a bug and a stale review is visibly rejected. Publish the failure case alongside the successful case.

## Decisions and triggers for revisiting them

| Question | Starting choice | Revisit when |
| --- | --- | --- |
| Who orchestrates? | The developer selects a coordinator and eligible peers. The coordinator delegates. Rust validates scope, reserves capacity and dispatches. | Add nested delegation only when a single coordinator demonstrably blocks a task. |
| How much autonomy? | Bounded peer messages, sequential turns and explicit transfer and edit decisions. Host-applied proposals stay in dedicated worktrees. | Consider direct editing only after independent containment is demonstrated. |
| Where does state live? | One private SQLite database outside the checkout. Store decisions with an ordered journal and keep sensitive artifacts separate. | Add a portable, redacted export when people need to share a repro. Revisit a Git ledger only if merging independent histories becomes a requirement. |
| What runs continuously? | A foreground TUI owns the session and one active provider turn. The ledger preserves work across launches. | Consider a daemon for background work or simultaneous clients. |
| Which UI? | Interactive Ratatui in Phase 1, with a plain CLI for scripts and accessibility. | Tauri, React and TypeScript in Phase 2 reuse the same Rust state and policy. |
| How many crates? | One library and one binary in one Cargo package. | Split packages for independently reusable APIs, platform-specific dependencies or substantially different build targets. A directory boundary is cheaper while the model changes. |

## Choose a protocol by the boundary it crosses

Start with the official CLI of each supported provider, a short-lived child and a bounded stream decoder. The [provider matrix](providers.md) specifies what still needs proof. JSON lines give a framing convention. Each provider still has its own completion rules. Never equate a parsed line with permission or successful completion.

- [ACP](https://agentclientprotocol.com/get-started/introduction) connects a client and coding agent. Evaluate it per driver when session control or permission handling is hard to express in headless mode. Verify parity on identity, cancellation and accounting before switching.
- [MCP](https://modelcontextprotocol.io/specification/latest/basic/security_best_practices) can expose tools. The first two-party run can deliver a typed request directly. A future server should derive identity from the connection, provide task-scoped capabilities and expose read-only status first. An unrestricted spawn tool would turn every injected message into a potential spending request.
- [A2A](https://a2a-protocol.org/latest/) becomes interesting for independent agents that discover and contact one another across service boundaries. Local sequential delivery has no service discovery problem.

## Three constraints that change the design

1. **An installed CLI is a powerful application.** A project hook or inherited extension can act before the first event arrives. [Claude's headless documentation](https://code.claude.com/docs/en/headless) makes this especially clear. Use a clean launch context, verify effective capabilities and keep the first proposal data-only.
2. **Local orchestration still transmits code.** Each additional provider is a separate disclosure. A person may accept one provider and decline another. Retain the proposal on decline. Never retry through a different destination or a billable fallback automatically.
3. **Post-run telemetry is evidence.** Reserve dispatches before launch. Unknown usage stays unknown. Stopping a local process does not prove the remote request stopped. Treat ambiguous dispatch as a durable recovery state.

## How to make the public repo credible

Keep the README reproducible without an account. Maintain the synthetic demo and real failure tests together. For each live adapter publish a compatibility record with version, OS, date and tested limits. Include unsupported cases. Keep private billing details and real source out of these records.

The repository uses a read-only workflow token, a checkout action pinned to a release commit and [Dependabot](https://docs.github.com/en/code-security/reference/supply-chain-security/dependabot-options-reference) to propose updates. See [GitHub's secure use guidance](https://docs.github.com/en/actions/reference/security/secure-use). Review the commit identity and tracked files before pushing. Enable [private vulnerability reporting](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository) for the repository. Require passing checks before merging. Publish a tagged build only for platforms that passed the [acceptance tests](phase-1.md).
