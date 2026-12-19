# Designing the terminal workspace

The Phase 1 interface is an interactive Ratatui workspace. The following layouts are proposals. Start with [the simulated project](https://github.com/ZachMMartim/ZeroCode/issues/10) and use the same navigation when durable sessions and providers arrive.

## Follow a task without losing the conversation

```text
atlas / validation                                       Demo   1 unread
Threads                  Reject empty task titles
> #42  Validation        Claude    Assigned the check to Codex.
  #41  Changelog         Codex     Should spaces alone count as empty?
                         Gemini    Yes. Validate after trimming.
Agents
  Claude   coordinator   Waiting for you                         Step 3
  Codex    worker        Inspect the proposed edit to src/task.rs
  Gemini   consultant    Worktree   atlas/task-42

Tab  Switch pane    n  New task    Enter  Inspect    ?  Keys    q  Quit
```

Use the left column for project context and stable selection. Let the conversation occupy the largest area. Open a diff, inbox item or approval preview in context. Below 100 columns, switch between a list and detail with a visible return path. Keep a linear fallback for small terminals, pipes and assistive technology.

| Developer action | Screen behavior |
| --- | --- |
| First launch | Offer Open project and Try offline demo. Clearly distinguish simulated and live modes throughout. Never run a provider on startup. |
| Create a task | Choose a thread, coordinator, permitted peers, file scope and limits. Preserve drafts. While typing, shortcuts are literal text. |
| Inspect a request | Show the actor, recipient, exact data, path, worktree and remaining budget as applicable. Enter opens details. A separate explicit control confirms only the displayed action. |
| Receive a message | Keep focus and scroll stable. Attribute each wrapped line. An unread count leads back to the peer question. |
| Cancel or quit | Distinguish closing a pane from cancelling work. Confirm an active shutdown, display uncertain cleanup and restore the terminal. No silent detach. |
| Return | Restore the selected project and pending decisions. Never launch a new turn just because a thread is opened. |

## Keep a plain CLI path## Start with the CLI

Run `zerocode demo` and `zerocode demo --changes` as the two reference stories. The demo simulates a run. The following sketches describe a future live run and use invented data. They do not document today's output or guarantee provider availability.

```text
Changes requested                                      task 42
Reject empty task titles

  01  Codex   proposed  src/task.rs                    +2 -0
  02  Claude  reviewed  patch 7c21b9                   1 finding

  Claude  | "   " still passes the length check.
          | Trim before testing for an empty title.

Checks    No tests run
Next      Inspect the proposed change with zerocode show 42 --diff
```

The left edge is the signature. Numbers preserve sequence. The vertical rule marks attributed text. The evidence and next action align outside the quotation. A provider cannot supply any of those labels. If only the writer reported passing tests, say `Codex reports 2 passed`. If the reviewer likes a patch, say `Awaiting human review`. Reserve claims about edits, checks and Git state for facts the host established.

| Situation | What the developer should see |
| --- | --- |
| First use | A local demo command, what it simulates, whether a login or spending is involved |
| Before a live run | Source revision, requested providers and roles, scope, limits, data leaving the machine and any unknown billing basis |
| No observable progress | Last event and elapsed time, no invented progress percentage |
| Reviewer unavailable | Which step stopped, what work survived and how to inspect it. No automatic paid fallback |
| Cancel requested | Keep the task in a stopping state until the supervisor confirms the outcome. Surface uncertain cleanup explicitly |
| Patch changed since review | Mark the review stale, identify the mismatched revisions and require fresh review |
| Unknown usage | Show “not reported”. Keep elapsed time and turn counts separate from provider cost estimates |

For `run`, `show` and `cancel`, adopt a common task identifier. In the spirit of [GitHub CLI's run view](https://cli.github.com/manual/gh_run_view), offer a short summary, a focused reason for failure and a structured interface. A reviewer requesting changes is a valid outcome. Document how scripts distinguish it from a broken provider invocation.

Keep the requested result on stdout and status updates or diagnostics on stderr. In JSON mode emit one complete, documented result, with stable field values independent of the human labels. Use a distinct mode for streaming. Never block a pipe waiting for input. Respect nonempty [NO_COLOR](https://no-color.org/), suppress styling on redirected streams and offer a linear, static equivalent to any interactive journey. See the [Command Line Interface Guidelines](https://clig.dev/) and the [Ratatui accessibility discussion](https://github.com/ratatui/ratatui/discussions/2190) on the difficulty of conveying redraws to assistive technology.

## Inspect a review inside the workspace

Keep the diff inspection pane read-only and make approvals a separate host-owned action. Use the same fixture and outcome vocabulary. At 100 columns and up, leave about 30 columns for the steps. Spend the rest on the selected evidence.

```text
42   Reject empty task titles                                                   Changes requested

   Handoff                        src/task.rs   1 of 1 findings                      patch 7c21b9
   01  Codex    proposed
 > 02  Claude   reviewed          18 + if title.is_empty() {
                                  19 +     return Err(EmptyTitle);
                                      Claude  | "   " still passes the length check.
                                              | Trim before testing for an empty title.

   Up/Down select   Enter inspect   ? keys   q close                                    2 events
```

At 60–99 columns, navigate from the list to one detail view and return to the same row. The narrow design still has room for the finding.

```text
42  Changes requested                    02 / 02
Reject empty task titles

src/task.rs   line 18              patch 7c21b9
+ if title.is_empty() {
+     return Err(EmptyTitle);

Claude  | "   " still passes the length check.
        | Trim before testing for an empty title.

Esc steps    ? keys    q close
```

Below 60×12 fall back to a wrapping summary with the task ID and a path to the plain view. Preserve long paths and diff whitespace in a horizontally scrollable detail. Mark clipped content. Measure terminal cells using [Line::width](https://docs.rs/ratatui/latest/ratatui/text/struct.Line.html) and split on [grapheme boundaries](https://www.unicode.org/reports/tr29/). Test actual terminals because emoji widths vary.

Borrow the drill-down and escape path from [Lazygit](https://github.com/jesseduffield/lazygit/blob/master/docs/keybindings/Keybindings_en.md). Keep one visible focus marker (`>` plus emphasis). Use terminal defaults for normal text, one accent for focus, and textual labels for warnings. Preserve literal diff signs. Drop decorative frames, animated typing and provider logos. Show only valid keys for the current context. New events increment an unread count without moving the selection. Closing this viewer never cancels work.

### Rust implementation notes

- Use [Ratatui's model, update and view pattern](https://ratatui.rs/concepts/application-patterns/the-elm-architecture/). Derive the screen from a snapshot plus local focus and scroll position. Select by stable event ID. Keep I/O outside rendering. Coalesce bursts into redraws while preserving the underlying events. See [Ratatui rendering](https://ratatui.rs/concepts/rendering/under-the-hood/).
- Use [ratatui::run](https://docs.rs/ratatui/latest/ratatui/fn.run.html) for a simple terminal lifetime and check [panic hook ordering](https://docs.rs/ratatui/latest/ratatui/fn.init.html). Exercise normal exit, handled interruption, error and panic in a real terminal. Filter [key event kinds](https://docs.rs/crossterm/latest/crossterm/event/enum.KeyEventKind.html) so a release cannot open and immediately close a panel.
- Treat provider output, paths, patches and diagnostics as untrusted. Escape control characters and reveal bidirectional controls before display. Prefix every wrapped line from a peer. Keep any future human approval controls outside quoted text and bind them to the exact action and revision. See the [tracing advisory](https://github.com/tokio-rs/tracing/security/advisories/GHSA-xwfj-jgwm-7wp5) and [Unicode guidance on source display](https://www.unicode.org/reports/tr55/).

## Review the experience

1. **CLI checks.** Capture both demo outcomes and parse JSON separately. Exercise a pipe with closed stdin. Assert no ANSI in redirected results, no fabricated usage and no untrusted line capable of impersonating the host.
2. **Workspace checks.** Walk through project selection, task composition, unread messages, consent, decline, cancel and recovery with the keyboard. Compare [TestBackend snapshots](https://ratatui.rs/recipes/testing/snapshots/) at 120×32, 80×24, 60×12 and 40×10. Test resize during review, a burst of incoming events, long multilingual filenames and a missing patch. Inspect styles separately from text snapshots. Verify the selected event and exit behavior with key sequences.
3. **Human checks.** Give three developers the changes-requested fixture without a tour. In ten seconds, can each name the reviewer, locate the problem and say whether anything merged? Observe an entire keyboard-only session. Try a light terminal, a dark terminal and the plain path with a screen reader. Record failures and retest. These are targets, not user-study results.

## Which agent skill to use

Use the [local terminal-design skill](../.agents/skills/terminal-design/SKILL.md) when changing the CLI or interactive workspace. [Codex discovers repo skills](https://developers.openai.com/codex/skills/) under `.agents/skills`. Other agents can read the file directly.

> Use $terminal-design to critique both demo outcomes in plain text. Show the first line that could mislead me about the review. Propose one revision and a regression test.

For a second opinion, [gfargo's tui-design](https://github.com/gfargo/tui-design-skill/blob/main/plugins/tui-design/skills/tui-design/SKILL.md) has the closest fit, with dedicated guidance for Rust, terminal compatibility and live selection. For a later graphical client, [Anthropic's frontend-design](https://github.com/anthropics/skills/blob/main/skills/frontend-design/SKILL.md) helps choose a distinctive visual direction, while [Impeccable](https://github.com/pbakaus/impeccable/blob/main/.agent/skills/impeccable/SKILL.md) covers hierarchy, copy and edge-case critique. Review any scripts, license and pinned revision before adoption. None is required for the local skill.
