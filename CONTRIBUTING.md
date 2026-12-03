# Contributing to Lumina

Thank you for your interest in contributing to Lumina! Bug reports, feature ideas, documentation fixes, and pull requests are all welcome.

## Before you start

- Read [AGENTS.md](AGENTS.md) for the engineering standards, data-safety invariants, and review checklist every change follows.
- Read [docs/development.md](docs/development.md) for local environment setup, UI automation tests, and packaging details.
- Check [ROADMAP.md](ROADMAP.md) and [BUGS.md](BUGS.md) to see what is already planned or tracked.

## Local setup

You need Rust stable (`1.95` or newer), plus:
- **macOS:** Xcode Command Line Tools (`xcode-select --install`)
- **Linux:** the system packages listed in [docs/linux.md](docs/linux.md) (GStreamer, system `ffmpeg`, etc.)

```bash
git clone https://github.com/raysca/lumina
cd lumina
make dev              # or: cargo run -p lumina-ui-gpui
```

## Verification before opening a PR

All pull requests must pass formatting, lints, and the full workspace test suite:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

When changing UI layout, startup, or interaction, also run `make ui-smoke` (and `make bench` when touching hot paths or SQLite queries).
