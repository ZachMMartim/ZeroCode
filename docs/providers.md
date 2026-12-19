# Provider integration decisions

**Research snapshot, December 2026.** These are proposed adapter contracts based on vendor documentation. No live CLI, account, charge or permission behavior has been tested here. Require a passing compatibility record before enabling a provider on a given platform.

Start with one local process per turn. Phase 1 targets Codex as a worker, Claude Code as a coordinator and reviewer, and Gemini via Antigravity as a peer consultant. Expose only tested roles in the agent registry. Each user chooses which providers to enable. Give the reviewer just enough information to disagree with the author. A new session and an independently computed diff are worth more than the author's transcript.

## The contract with users

Each person installs the official binaries and signs in directly. Never read a credential file, accept tokens, run login on someone's behalf, pool accounts or silently switch to a billed API. A process can inherit secrets or emit them in diagnostics. Construct a minimal child environment, exclude provider key and endpoint overrides, and store only allowlisted event fields. The CLI may itself load settings or save history. Explain that code and prompts can leave the computer even though scheduling is local.

Before a handoff, show the destination provider, selected paths and a preview of the actual data leaving the machine. Require consent covering that transfer. Block unresolved authentication or billing requirements. Treat prices, quotas and support for account types as changing provider policies.

| Provider | What the current guidance supports | Consequence |
| --- | --- | --- |
| Claude Code | Anthropic [distinguishes personal sign-in to the unmodified CLI from intermediating credentials](https://code.claude.com/docs/en/legal-and-compliance). Its [plan guidance](https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan) says plan-authenticated print runs use subscription limits. [Usage credits](https://support.claude.com/en/articles/12429409-manage-usage-credits-for-paid-claude-plans) can cover overages. | Keep the CLI under the user's control. Recheck the integration before distributing. Avoid guarantees of zero extra charges. |
| Codex | [Authentication](https://developers.openai.com/codex/auth/) documents ChatGPT plan access and recommends API keys for programmatic workflows. [Non-interactive mode](https://developers.openai.com/codex/noninteractive/) describes reuse of local credentials and separate guidance for trusted runners. | Verify eligibility for the specific user-initiated integration before promising plan coverage. Keep public CI entirely synthetic. Never seed a public runner with account state. |
| Antigravity | [Google's terms](https://antigravity.google/terms/) and [FAQ](https://antigravity.google/docs/faq/) explicitly allow invoking the official CLI as a subagent. They prohibit bypassing its runtime, repurposing it as a raw inference proxy and pooling entitlements. | Delegate a bounded task to the harness. Authenticate in the CLI separately. Check the available model before labelling a run Gemini. |

## Adapter probes

The flags below are candidates for isolated compatibility tests. A flag appearing in help proves only that it is recognized. Verify effects separately, using disposable directories and harmless fixtures. Pass arguments individually, with a fixed instruction and untrusted content on stdin. Do not build a shell command from peer messages.

### Codex

Probe `codex exec --json --ephemeral --sandbox read-only --ignore-user-config --skip-git-repo-check` in a clean, disposable directory outside the target checkout. Test the global `--ask-for-approval never` option with the installed version to prevent interactive escalation. Keep the sandbox enabled. Read-only mode still permits reads. Test disabling command execution through [`features.shell_tool`](https://developers.openai.com/codex/config-reference/) and independently check the remaining tools, extensions and readable paths. Ignoring the user configuration still uses the CLI's own authentication. If containment fails, block the adapter.

For Phase 1 the writer returns a replacement as data. The host computes the patch and may apply it to a dedicated task worktree after a separate edit decision. Reserve `workspace-write` for a later, isolated editing mode with separate explicit authorization. Writing there can include deletions and command execution.

Read `thread.started` for identity, collect completed `agent_message` items and require `turn.completed` with a valid answer. Record usage when present. Model `turn.failed`, diagnostic errors, and abrupt termination separately. Try `--output-schema` for the final report and validate it again locally. Keep stderr separate. The [CLI reference](https://developers.openai.com/codex/cli/reference/) and [automation guide](https://developers.openai.com/codex/noninteractive/) describe the controls. Trusted project MCP servers can execute outside the sandbox. Avoid granting project trust and audit existing trust and user configuration. Ephemeral sessions do not reset trust.

### Claude Code

Probe `claude -p --output-format stream-json --verbose` outside the repository. Pipe an approved diff with the review prompt. Test `--restricted`, `--tools ""` (one empty argument), `--disallowedTools "mcp__*"`, `--strict-mcp-config`, `--permission-mode dontAsk`, `--permission-prompts none`, `--max-turns 1` and `--no-session-persistence` together. Inspect the actual tool inventory. The [flag reference](https://code.claude.com/docs/en/cli-reference) distinguishes preapproval through `--allowedTools` from restricting built-ins through `--tools`.

**Startup is part of the threat model.** Ordinary print mode can execute project hooks and connect MCP servers even in previously untrusted folders. The [headless guide](https://code.claude.com/docs/en/headless) says `--bare` skips discovery and disables subscription login. Never quietly remove isolation flags to fix authentication. If the required configuration cannot be verified, leave the adapter disabled.

Require a terminal `result`, a successful subtype, explicit `is_error: false` and a valid report. A successful subtype alone can accompany an API error. Surface permission denials separately. A denied check cannot count as a passing check.

### Antigravity

Use the [headless protocol](https://antigravity.google/docs/cli/headless/) with `agy --input-format stream-json --output-format stream-json`. Send one JSON-encoded `user` event containing `message.content`, close stdin and keep draining output. Omit `-p` in this mode. Expect `init`, zero or more `step_update` events and one `result` with nested `result.status` equal to `SUCCESS`. Validate `response` independently. Check the reported conversation ID and effective mode.

Test `--mode plan`, `--disable-slash-commands` and `--sandbox` for a planning role. [Plan mode](https://antigravity.google/docs/cli/modes/) guides behavior. The [flag reference](https://antigravity.google/docs/cli/reference/) warns that the sandbox flag can have no effect on unsupported machines. Require independent containment evidence. Avoid inherited automatic approvals.

## Shared release gates

1. **Record compatibility.** Record the official binary version, OS, role, effective permissions, authentication category, test date and fixture revision. Resolve a trusted executable outside the checkout. Reject unexpected versions until rechecked. No secrets, home paths or genuine transcripts in fixtures.
2. **Replay offline.** Test split UTF-8, CRLF, malformed and oversized lines, added event types, missing or duplicate terminal events, a successful event followed by a nonzero exit, stderr floods and cancellation. Require a valid terminal response and clean exit. Never treat unknown events as authorization.
3. **Prove containment.** In an opt-in local probe, plant harmless markers for project hook execution, external writes and unwanted tool access. Test timeouts and descendant cleanup. Verify permission enforcement independently of whether a model happened to try an action. Keep unsupported roles disabled.
4. **Account conservatively.** Reserve turns before launch and cap wall time, message count and bytes locally. Provider token totals can arrive after use. Preserve missing usage as unknown. Claude's estimated cost can include previous turns on resume. Antigravity's streaming counters accumulate across turns. Local conversation recovery is required even when a provider has no resume capability. For native resume, bind exact session IDs to task, provider and workspace and compute deltas only from comparable counters. Never resume the latest session implicitly.
5. **Stop on uncertainty.** Expired login, quota exhaustion, an ambiguous exit or an incomplete patch require a human decision. Retain any validated proposal for inspection and avoid automatic retries. If interactive approvals become essential, evaluate [Codex App Server](https://openai.com/index/unlocking-the-codex-harness/) separately before promising controls that one-shot streams cannot provide.
