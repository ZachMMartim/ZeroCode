# Contributing

Follow the [Phase 1 engineering loop](docs/engineering-loop.md). Use Conventional Commits for every commit and PR title. Keep each pull request focused on one behavior with its tests and documentation.

Start with the [roadmap](ROADMAP.md) and [TUI MVP plan](docs/phase-1.md). Pick one observable failure, describe what should happen instead and add a test that demonstrates it. Keep proposed live integration work behind its release gates.

Use current stable Rust with rustfmt and Clippy. A first build needs the registry unless you have the locked dependencies cached. CI runs the following on Linux, macOS and Windows.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

For a user-facing change, include a before and after from the same fixture and explain which decision became easier. For a new dependency, explain what it replaces and check its license, maintenance and platform support. Commit the updated lockfile. For a driver change, include synthetic success and failure records plus a link to the vendor's protocol. Never paste real prompts, local paths, credentials or auth state.

Tests run without accounts. Keep live checks manual, opt-in and separate from pull requests. For security issues use [the private reporting instructions](SECURITY.md). Contributions are under the [MIT license](LICENSE).
