# Engineering the terminal workspace

Keep one foreground Rust controller responsible for the project's threads, tasks and sequential turns. The Ratatui event loop submits typed commands and renders snapshots while the controller owns cancellation, authorization and recovery. The Phase 2 desktop client uses the same boundary. Consider a daemon if background execution or multiple concurrent clients become necessary.

This is an implementation guide for the MVP. Add the modules below as their first tests land. The starter can stay much smaller.

## Package boundaries

Use a single Rust 2024 Cargo package. [Cargo targets](https://doc.rust-lang.org/cargo/reference/cargo-targets.html) give a binary, a library and external integration tests without additional manifests. Create a [workspace](https://doc.rust-lang.org/cargo/reference/workspaces.html) when a second package needs independent dependencies, such as a desktop shell with a separate build chain.

| Location | Owns | Dependency rule |
| --- | --- | --- |
| `src/main.rs` | Arguments, signals, output selection and exit status | Call the library through its public API |
| `src/lib.rs` | Small public entry points and shared result types | Keep implementation modules private |
| `src/workflow.rs` | Typed states, transitions, limits and decisions | Pure Rust, with time and identity supplied as inputs. Extract `policy.rs` when rules grow. |
| `src/demo.rs` | Repeatable offline scenario | Exercise the same workflow with synthetic inputs |
| `src/tui/` | Terminal events, focus, composition, diff and approval views | Send typed intents and render snapshots. Never launch agents from a widget. |
| `src/session.rs`, `src/mailbox.rs` | Project, agent, thread and message identity | Validate membership and delivery through the controller |
| `src/worktree.rs` | Task branch ownership, approved host edits and recovery | Require a matching decision and an exclusive writer lease |
| `src/run.rs` | Order of durable decisions, effects and recovery | Only the controller schedules new work |
| `src/provider.rs` | ProviderAdapter, role selection, prepared turns and shared events | No process execution or authorization |
| `src/adapters/` | Per-provider launch plans and event decoding | Cannot spawn processes, grant rights or modify the ledger |
| `src/supervisor.rs` | Child lifetime, byte limits, cancellation and reaping | Receives a validated launch plan |
| `src/ledger.rs` | RunStore, run IDs, reservation outcomes and errors | Keep application decisions independent of the database driver |
| `src/ledger/sqlite.rs`, `migrations/` | SQLite transactions and ordered, embedded SQL | No provider calls inside transactions |
| `src/snapshot.rs` | Read-only Git inspection and review snapshot identity | Takes validated repository and task IDs |
| `tests/`, `tests/fixtures/` | Public CLI behavior, recovery and synthetic protocol traces | No subscriptions, network calls or personal files |

Commit [Cargo.lock](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html) and require `--locked` in CI. Review dependency updates separately from behavior changes. Rust 2024 enables [resolver 3](https://doc.rust-lang.org/edition-guide/rust-2024/cargo-resolver.html). A declared [minimum Rust version](https://doc.rust-lang.org/cargo/reference/rust-version.html) still needs its own build check. Run formatting, Clippy and tests on stable. Test the real binary on macOS, Windows and Linux before claiming support for a platform.

## Keep authority in Rust

Use [newtypes](https://rust-lang.github.io/api-guidelines/type-safety.html) for task IDs, attempt IDs and review digests. Keep constructors for privileged decisions private. Make the only way to approve a review consume a locally authenticated human decision bound to the current task, exact snapshot and requested operation. A model may submit a verdict. It has no input field that can mint an approval.

Model transitions with exhaustive matches. Have a pure function return the proposed next state and requested effects. Commit the transition before starting effects. Use checked integer arithmetic when reserving capacity. A message limit can be enforced before delivery. A token count reported after completion can only inform the next decision. Represent missing usage with `Option` and display it as unknown.

Register built-in adapters by stable provider ID and tested role. Each [ProviderAdapter](../src/provider.rs) prepares an invocation and decodes a bounded record. Use the same prepared turn for the transfer preview and the response. The [offline tests](../tests/provider.rs) use two synthetic protocols. No live adapter is enabled. Keep provider wire types private. [Serde](https://serde.rs/container-attrs.html) can tolerate extra fields in provider telemetry and reject unknown fields in your own strict commands. An unrecognized event must never authorize an action or establish success. Require an explicit terminal event, a matching attempt, clean stream completion and a successful exit. Treat disagreements as incomplete or failed.

Use typed errors such as `UnsupportedVersion`, `FrameTooLarge` and `LeaseLost` where the caller must choose a recovery path. [Thiserror](https://docs.rs/thiserror/latest/thiserror/) can derive these as the set grows. Add safe context at the CLI boundary. Keep raw arguments, environment, prompts, model output and database rows out of debug logs and error chains.

## Own the child until cleanup finishes

1. Resolve a trusted executable before changing the working directory. Pass literal arguments via [Command](https://doc.rust-lang.org/std/process/struct.Command.html#method.arg), use stdin for prompts where supported and close it after the request. Refuse untested Windows shell shims. Batch files can interpret metacharacters. Build an explicit per-platform environment allowlist and check that fake secrets never reach the child.
2. Drain stdout and stderr concurrently from startup. Frame stdout with [a bounded decoder](https://docs.rs/tokio-util/latest/tokio_util/codec/struct.LinesCodec.html#method.new_with_max_length). Cap total bytes and event counts as well. Drain stderr even after its diagnostic buffer fills. Coalesce UI progress under pressure and stop the run if durable events cannot be recorded. Keep cancellation independent of a full queue.
3. Race a monotonic deadline, cancellation and child completion. On cancellation, stop scheduling, request a graceful stop, then force termination after a bounded grace interval. Await the direct child and join the readers with a separate deadline. An inherited pipe can outlive the child. [Tokio's Child](https://docs.rs/tokio/latest/tokio/process/struct.Child.html) normally continues after handle drop. Use `kill_on_drop(true)` as a fallback.
4. Treat incomplete cleanup as an explicit outcome. Preserve the proposal, block further dispatch and provide recovery instructions. Never kill a stale PID from the ledger after a restart.

| Platform | Implementation and release gate |
| --- | --- |
| macOS and Linux | Create a new [process group](https://docs.rs/tokio/latest/tokio/process/struct.Command.html#method.process_group) with `process_group(0)`. Signal the owned group using the verified positive group ID on [macOS](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/killpg.2.html) and [Linux](https://man7.org/linux/man-pages/man3/killpg.3.html). Test a grandchild that holds a pipe open. A process can leave its group. |
| Windows | Use a [Job Object](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) with [kill on last handle close](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-jobobject_basic_limit_information). Associate it [at creation](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-updateprocthreadattribute) to avoid a race. Use a vetted platform wrapper. Test inside an existing job and refuse live execution if assignment fails. |

These mechanisms manage lifetime. They cannot guarantee isolation from other processes or prevent network access. Similarly, [Git worktrees](https://git-scm.com/docs/git-worktree) share refs and usually configuration. Use a trusted disposable repository for initial runs. Compare against a recorded base commit, inventory untracked files with [porcelain status](https://git-scm.com/docs/git-status), and disable external diffs and text conversions for [review output](https://git-scm.com/docs/git-diff). Reject unsupported file types or incomplete snapshots. Any change after review invalidates the decision.

## A ledger that survives interruption

Keep a private database outside the checkout. For a portable build, [bundled SQLite](https://github.com/rusqlite/rusqlite) adds a C build dependency and makes SQLite updates a release responsibility. Put one [rusqlite connection](https://docs.rs/rusqlite/latest/rusqlite/struct.Connection.html) on a [dedicated thread](https://docs.rs/tokio/latest/tokio/task/fn.spawn_blocking.html) behind bounded requests with acknowledgements. Enable and verify [foreign keys](https://www.sqlite.org/foreignkeys.html) per connection, set a finite busy timeout and migrate before claiming work.

Schema 7 adds thread entries, drafts, profile availability, interrupted session references and project worktree links. The host assigns a local numeric reference to a provider session. Recovery compares the exact binding and requires a fresh capability check. A stored availability flag cannot start an agent.

Purging a project removes its workspace records in one transaction. An unresolved turn blocks deletion. Numeric IDs remain reserved so a stale selection cannot identify a different project. Deleting a project never changes the checkout.

Schema 5 adds projects, threads and named profiles. Use `SessionStore::sessions` to read them together. The host assigns IDs. Renaming a project preserves the IDs and the selected agent in each thread. A selection records a preference. Reopening a workspace never starts a provider. The terminal demo still uses in-memory fixtures.

Schema 4 lets a writer, coordinator, or consultant reserve the first turn. A standalone coordinator or consultant can answer or cancel. The ledger records that a reply arrived and leaves out the text. Only the library can start these standalone runs.

Since schema 3, recording an allowed transfer reserves one reviewer turn for the proposed patch. The reservation and event commit together. A cancellation leaves the reservation unresolved. Only a recorded verdict marks the review as reported. Older transfers keep their original history without a new reservation. Reopening a run never authorizes a launch.

For every dispatch, use one short [immediate transaction](https://www.sqlite.org/lang_transaction.html).

1. Claim by expected state and revision. Require exactly one changed row. Enforce one active writer per repository with a [unique partial index](https://www.sqlite.org/partialindex.html) over active attempts, including attempts waiting for recovery.
2. Reserve the turn, mark the handoff claimed and append a sequenced event with a unique operation ID.
3. Commit, then launch. Persist the result and next handoff in a second transaction keyed to that attempt.

SQLite cannot atomically commit a process launch. If the app dies after dispatch intent, reconcile before retrying. Never silently repeat a possibly billed turn. Start with rollback journaling for sequential access. If concurrent readers justify [WAL](https://www.sqlite.org/wal.html), require local storage, a version with the WAL-reset fix, a checkpoint plan and `synchronous=FULL` for durable decisions.

## Tests that earn live execution

| Fault to inject | Observable result |
| --- | --- |
| Generated action sequences, repeated deliveries, arithmetic boundaries | No duplicate reservation, forged approval or budget increase. Keep [Proptest regression seeds](https://proptest-rs.github.io/proptest/proptest/failure-persistence.html). |
| Chunked UTF-8, CRLF, huge unterminated records, unknown events, false success followed by nonzero exit | Stable decoded events across chunk boundaries or a bounded, explicit error |
| Fake child floods stderr, ignores shutdown or leaves a descendant | Deadline still fires, cleanup is observed and no new worker starts prematurely |
| Two CLI processes claim one task, or a crash interrupts either commit | Exactly one claim wins. Reopening the on-disk database never silently repeats work. |
| New untracked file, modified reviewed file, control sequences in filenames | Review covers the entire supported change or blocks, stale approval fails, terminal stays safe |

## Beyond the terminal

**Rattle and AnTT.** Once Rust policy tests exist, model one finite rule such as message delivery decrementing a natural-number allowance exactly once. Prove that zero prevents another delivery, then run matching boundary examples in Rust. Record the exact tool revision, assumptions and mapping. [Rattle](https://github.com/anthropics/rattle) and [AnTT](https://github.com/anthropics/rattle/blob/main/antt/README.md) are unmaintained research previews. Keep the experiment isolated from builds, CI and untrusted inputs. The proof covers the model alone.

**TypeScript and Tauri.** Build the [Phase 2 desktop client](phase-2.md) in React. Use [strict TypeScript](https://www.typescriptlang.org/tsconfig/strict.html), runtime validation of versioned IPC data and explicit unions for view states. Expose narrow Rust commands, constrain each window's [Tauri capabilities](https://v2.tauri.app/security/capabilities/) and recheck authorization in Rust. Overlapping capabilities combine permissions. Keep provider access, Git and SQLite outside the webview.
