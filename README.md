# linear-cli

A CLI for the Linear GraphQL API.

## Installation

Install with cargo:

```sh
cargo install --git https://github.com/fundmarket/linear-cli
```

This installs the `linear` binary into `~/.cargo/bin`. To upgrade, run the same command again with `--force`.

Prebuilt binaries for Linux (x86_64, musl), macOS (aarch64) and Windows (x86_64) are attached to each [GitHub release](https://github.com/fundmarket/linear-cli/releases). With mise, pin a version in `mise.toml`:

```toml
[tools]
"github:fundmarket/linear-cli" = "2"
```

The repository is private, so mise needs a `GITHUB_TOKEN` with read access to it.

## Releasing

Run `mise run release` on an up-to-date, clean `main`. It tags `HEAD` as `v(N+1)`, where `vN` is the latest release tag on `origin`, and pushes the tag. The pushed tag triggers a workflow that builds the binaries and publishes them as a GitHub release.

## Usage

Run `linear --help` to see the available commands.
