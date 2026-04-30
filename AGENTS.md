# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

# Workspace

The following is an overview of the contents of this workspace. Make sure to update it if you change anything.

# Repository overview

- `Cargo.toml` — workspace manifest; declare dependencies here and reference them in crates
- `SKILL.md` — definition of the `linear-cli` Claude skill
- `mise.toml` — task runner config (build/test/check/fmt/ci)
- `rust-toolchain.toml`, `rustfmt.toml`, `taplo.toml`, `deny.toml` — toolchain, formatting, and `cargo-deny` config
- `.cargo/config.toml` — cargo build config
- `.github/` — `dependabot.yml` and CI `workflows/`
- `.vscode/settings.json` — editor settings
**`crates/linear-api/`** — typed wrapper around Linear's GraphQL API
**`crates/linear-cli/`** — the `linear` binary (Clap-derived)
**`schema/`** — vendored Linear GraphQL SDL split by domain (`issues`, `projects`, `teams`, `cycles`, `comments`, `labels`, `templates`, `users`, `workflow`, `mutation`, `query`, etc.) with an `INDEX.md`.
