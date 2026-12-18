---
name: linear-cli
description: Use the `linear` CLI to read and manage Linear issues, projects, teams, workflow states, cycles, comments, labels, users, and issue templates. Activate when the user asks you to interact with Linear — list issues, create tickets, update status, search, manage templates, etc.
user-invocable: false
allowed-tools:
  - Bash(linear *)
---

# linear-cli

Use the `linear` binary to read and change Linear. Its help documents the version you have installed, which may differ from other projects', so read the help instead of guessing commands or flags:

- Run `linear help` before your first command. It lists the commands and covers what applies to all of them: authentication, JSON output, paging through lists, and read-only mode.
- Run `linear help <command> <subcommand>` (e.g. `linear help issue update`) before using a subcommand. It shows the options, what the command prints, and examples. `--help` shows the same; `-h` shows only a summary.
