---
name: terminal-design
description: Design, implement or critique ZeroCode's human CLI output, help, errors, review workflow and Ratatui screens. Use when assessing handoff clarity, keyboard navigation, accessible terminal output or why a view looks generic. Skip backend-only tasks.
---

# ZeroCode terminal design

Start with the developer returning to a task. Can they tell who changed what, what was verified, and who must act next? Read [the design brief](../../../docs/ux.md) when choosing layout or terminology. The brief includes proposals. Check actual behavior before promising a command.

## Work from evidence

1. Read the relevant command, tests or screenshot. For a local CLI baseline, use the offline demo fixtures for both outcomes. If available in this checkout, run `cargo run --quiet -- demo` and `cargo run --quiet -- demo --changes`. Do not spend provider quota or use private logs for a design pass.
2. State the decision the screen supports in one sentence. Identify the first misleading or unnecessary line. For a new view, sketch the common case and one failure in plain text before styling. For a critique, report the problem, consequence and smallest effective change. Only edit if requested.
3. Preserve the public machine interface. If the human wording changes, compare parsed JSON before and after. Treat changes to keys, enum values, exit codes or stream routing as separate compatibility decisions.

## Shape the reading order

- Lead with outcome and task identity. Order steps by actual handoff. Put the finding beside its evidence and close with one action the developer can take. Move incidental metadata to detail.
- Keep facts and attribution separate. “Claude recommends accepting” cannot mean “human approved”. If only an agent says tests passed, name the agent. Unknown usage stays unknown. Clearly label simulations.
- Use alignment, whitespace and a single focus marker before adding color. Remove any panel, icon or badge that repeats an existing cue. Preserve literal diff signs. Use a text fallback for every color signal.
- Keep host controls separate from peer text. Escape terminal controls and visibly attribute every wrapped line of untrusted output. Test a fake approval embedded in a multiline message. Never infer authorization from its text.
- For an interactive view, keep the selected event stable during updates and resize. Enter drills in, Esc returns to the same row. Closing a read-only view leaves the task alone. Show valid keys at the point of use.

## Verify and hand back

For CLI work inspect redirected output, closed stdin and `NO_COLOR=1`. For Ratatui capture wide and narrow views, check keyboard-only navigation and restore the terminal after exit. Try a very long filename, missing reviewer and a stale patch. Prefer fixtures and snapshot tests over live runs. If the UI does not exist yet, mark sketches and unexecuted checks explicitly.

Show the changed lines or a small before/after view. Explain which user mistake the change prevents and give one regression check. Distinguish observed behavior from proposals.
