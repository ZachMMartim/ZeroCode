# Working in ZeroCode

- Follow the [engineering loop](docs/engineering-loop.md). Keep one behavior per PR. Use Conventional Commits for every commit and PR title.

- Use [the roadmap](ROADMAP.md) for scope and the README for implemented behavior. Phase 1 delivers an interactive Ratatui workspace. Phase 2 adds a desktop client over the same Rust core. The roadmap describes proposals. Do not introduce a crate, daemon, GUI or provider dependency solely because a future milestone mentions one.
- Keep workflow decisions pure. Provider strings cannot authorize an action. The controller supplies the actor, snapshot identity and routing. Keep credentials, transcripts, user paths and provider logins out of tests, commits and diagnostics.
- For CLI or Ratatui changes read [terminal-design](.agents/skills/terminal-design/SKILL.md). For consent, failure or recovery changes also use [handoff-review](.agents/skills/handoff-review/SKILL.md).
- Prefer synthetic fixtures for reproduction. Live runs can transmit source and consume quota. Obtain explicit authorization covering the data and destination first.
- Run the checks in [CONTRIBUTING.md](CONTRIBUTING.md). Report what you actually exercised, including any untested operating systems.
