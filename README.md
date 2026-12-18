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

## Agent skill

Install the `linear-cli` skill for Claude Code or another agent with:

```sh
npx skills add fundmarket/linear-cli
```

The skill tells the agent to read `linear help` and each command's help before using it. The help is built into the binary, so it matches the version in use, e.g. the one mise pins in the current project.

The skill moved from the repository root to `skills/linear-cli/`. If you installed it before the move, remove it and add it again:

```sh
npx skills remove linear-cli
npx skills add fundmarket/linear-cli
```

## Authentication

Run `linear auth login` to store a personal API key in the config file, or set `LINEAR_API_KEY`. `linear auth status` prints where the config file lives on your platform.

To act as an OAuth app, for example from CI, set `LINEAR_ACCESS_TOKEN` to an OAuth access token instead. Changes made with it show up as the app, not as a person. Get an app-actor token with the `client_credentials` grant ([Linear docs](https://linear.app/developers/oauth-2-0-authentication#client-credentials-tokens)) once and reuse it across commands:

```sh
export LINEAR_ACCESS_TOKEN=$(curl -s https://api.linear.app/oauth/token \
  -d grant_type=client_credentials \
  -d client_id="$CLIENT_ID" -d client_secret="$CLIENT_SECRET" \
  -d scope=read,write | jq -r .access_token)
```

Setting both `LINEAR_ACCESS_TOKEN` and `LINEAR_API_KEY` is an error.

## Releasing

Run `mise run release` on an up-to-date, clean `main`. It tags `HEAD` as `v(N+1)`, where `vN` is the latest release tag on `origin`, and pushes the tag. The pushed tag triggers a workflow that builds the binaries and publishes them as a GitHub release.

## Usage

Run `linear --help` to see the available commands.
