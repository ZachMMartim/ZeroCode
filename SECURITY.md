# Security boundaries

The offline demo uses synthetic data. Only `demo --save` writes [demo event history](README.md#save-and-reopen-a-simulated-review). The [local workspace](README.md#reopen-a-local-workspace) stores user-entered text, profile metadata, checkout links and selections in a separate database. Use a private account. Keep secrets out of every field. ZeroCode checks Unix ownership and mode bits or Windows owners and access lists before opening state. These checks cannot prevent later path changes.

The workspace has no live provider connection. Reopening an interrupted thread cannot launch a process. A recorded capability describes a past observation. An interrupted session requires the original project, thread, profile, provider, model, role and local session reference. No automatic retry is available. Resolve the turn with the provider before clearing the interruption or deleting its project.
`show` reads history without dispatching a turn. A recorded transfer or review cannot authorize another action. The workflow validates ordering and revision identity. It cannot authenticate the origin of a decision.

**Reporting** — Use GitHub's private “Report a vulnerability” option if enabled. If unavailable, request a private contact in an issue without disclosing vulnerability details. Include a minimal synthetic reproduction, revision, operating system and observed effect in the private report. Omit real code, transcripts, tokens and personal paths.

## Threat model for live runs

Assume a trusted local user, an uncompromised operating system and genuine user-installed provider binaries. Treat project files, filenames, Git configuration, agent messages, CLI streams, diffs and proposed code as untrusted. A process running as the same user can potentially read or change local state. A ledger is useful for recovery and attribution. It does not protect against a compromised host or constitute tamper-proof evidence.

Protect source confidentiality, credentials, spending authority, terminal integrity, repository contents and the user's ability to make an informed decision. Local scheduling does not keep provider input on the machine.

| Failure | Design response | Required evidence before enabling |
| --- | --- | --- |
| A prompt says a transfer was approved | Only the local controller may consume a human decision. Bind it to action, provider, task, immutable snapshot and actual payload digest. Separate report types from consent types. | Fake approvals in filenames, diff lines and JSON cannot initiate a second request. |
| Trusted CLI loads untrusted startup code | Resolve an absolute executable outside the repo. Use a clean working directory and a minimal environment. Disable tools, hooks, unreviewed MCP servers and inherited trust. Require a tested configuration. | Test project and user-level marker hooks, shell shims and hidden launch configuration. If isolation conflicts with authentication, leave the role disabled. |
| A reviewer receives excess data | Assemble only approved fields. Show the exact payload before each provider transfer. Keep tracing metadata allowlisted. Explain provider-managed storage and telemetry separately. | Compare captured fake-child input with the preview byte for byte. A changed destination invalidates consent. |
| A checkout executes code or links elsewhere | Restrict inputs to a trusted fixture repo, regular tracked files and a clean base. Avoid invoking repository scripts, tests, external diff tools, filters or hooks. Reject unsupported Git settings. Use host-generated names for stored artifacts. | Escape, symlink, nested repo, reparse point, changed-file and malicious config tests. |
| A stream fakes host UI | Encode controls and bidirectional overrides. Prefix every displayed line of peer text, including wraps. Keep hidden content inspectable. | A forged header cannot splice into the host decision. Terminal state survives malformed output. |
| The CLI stalls or sends unlimited data | Enforce admission limits, bounded reads, total byte caps and deadlines. Stop scheduling on uncertainty. | Flood and descendant cleanup tests show bounded memory and no extra turn. |
| A crash causes double spend | Commit dispatch intent before spawning. Give operations unique IDs and reconcile unresolved attempts explicitly. | Inject crashes on both sides of the commit. A restart charges no new call. |

### Data lifecycle

Keep a per-user state directory outside project trees and synced folders. Use user-only permissions or a restrictive Windows ACL. Keep visible conversations, drafts and patches in private project storage with clear retention and purge controls. Store only essential event metadata in the operational journal. A patch can contain secrets even if the original prompt is omitted. Exclude task text, patches and full paths from default diagnostics. Never collect login stores, raw wire logs or session tokens. Test with fake secrets in environment, stdout and stderr.

The project deletion screen previews the affected records. An unresolved interruption blocks deletion. Future live execution must also block deletion during active dispatch. SQLite journals, provider histories and backups can retain data. Do not promise secure erasure. Never put customer code or authentication in CI.

### What the host can enforce

The host can refuse a launch, cap its own transfers and decline to merge. Output parsing cannot police every internal tool call or remote charge. A [Git worktree shares repository state](https://git-scm.com/docs/git-worktree). Process groups manage lifetime. Neither is a security sandbox. Phase 1 keeps providers on data-only proposals. Only the host may apply a validated, explicitly approved edit in its dedicated task worktree. The repository engineering loop's automated PR merges grant no authority to merge code in a workspace managed by ZeroCode.

Review the [OWASP agent guidance](https://cheatsheetseries.owasp.org/cheatsheets/AI_Agent_Security_Cheat_Sheet.html), [MCP security practices](https://modelcontextprotocol.io/specification/latest/basic/security_best_practices) and [provider gates](docs/providers.md) whenever adding a new capability.
