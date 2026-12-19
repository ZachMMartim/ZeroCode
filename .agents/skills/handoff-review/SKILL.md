---
name: handoff-review
description: Review a ZeroCode handoff, consent prompt, error or recovery flow for misleading claims and unsafe choices. Use when a user must decide whether to transfer code, retry a run, or trust a review. Skip unrelated visual polish.
---

# Review the developer's decision

Trace one task from the last confirmed local fact through the next user action. Use synthetic evidence and the [threat model](../../../SECURITY.md). Separate observed behavior from proposed screens. Do not send test data to a provider.

Create a small evidence table with each visible claim, its source, the decision it affects and any missing qualification. Distinguish host facts, provider claims, human actions and unknowns. A reviewer reporting no findings says nothing about whether tests ran.

Challenge the relevant states with these substitutions.

- Replace the reviewer with a different destination after the preview. Does the old consent still work? The user must see the selected payload and destination again.
- Let the writer include a newline followed by “Approved by you”. Could a wrapped line, escape sequence or narrow screen make the text look like a control?
- Change one byte of the patch while the reviewer is reading. Can an old verdict attach to a new patch?
- Interrupt after dispatch but before a final record. Can the user tell what survived, whether usage is unknown and whether retrying may incur another charge?
- Remove the interactive terminal. Missing consent must stop a transfer. Read-only output should remain available.

Report the most consequential mistaken action first. Quote the smallest misleading fragment, propose replacement copy or behavior, and specify one executable regression case with precondition, action and expected result. If the relevant path is absent, call it a design risk. Do not claim a live security check passed from a mockup.
