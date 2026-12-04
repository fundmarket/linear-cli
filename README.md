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
"github:fundmarket/linear-cli" = "0.1.0"
```

The repository is private, so mise needs a `GITHUB_TOKEN` with read access to it.

## Releasing

Push a `v*` tag (e.g. `v0.1.0`) to build the binaries and publish them as a GitHub release.

## Usage

Run `linear --help` to see the available commands.
