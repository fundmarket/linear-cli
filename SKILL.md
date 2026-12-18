---
name: linear-cli
description: Use the `linear` CLI to read and manage Linear issues, projects, teams, workflow states, cycles, comments, labels, users, and issue templates. Activate when the user asks you to interact with Linear — list issues, create tickets, update status, search, manage templates, etc.
user-invocable: false
allowed-tools:
  - Bash(linear *)
---

# linear-cli

Use the `linear` binary to interact with Linear. All output is pretty-printed JSON.

Arguments passed: `$ARGUMENTS`

---

## Authentication

The CLI reads credentials from, in order:

1. `LINEAR_ACCESS_TOKEN`: an OAuth access token, e.g. an app-actor token from the `client_credentials` grant. Changes made with it show up as the app.
2. `LINEAR_API_KEY`: a personal API key.
3. The config file written by `linear auth login`. Its location depends on the platform; `linear auth status` prints it.

Setting both environment variables is an error. Surrounding whitespace is ignored, and an empty variable counts as unset.

Check auth status and print the config file path. Exits non-zero when no credential is set or the credential fails to authenticate:

```
linear auth status
```

Set up interactively (stores key to config file):

```
linear auth login
```

---

## List output and paging

List commands (`issue list`, `issue search`, `project list`, `cycle list`, `label list`, `state list`, `team list`, `comment list`, `template list`, `user list`) print one page of results as a connection:

```json
{
  "nodes": [ ... ],
  "pageInfo": {
    "hasNextPage": true,
    "endCursor": "<cursor>",
    "hasPreviousPage": false,
    "startCursor": "<cursor>"
  }
}
```

Read the results from `.nodes` (e.g. `jq '.nodes[]'`). `--limit` sets the page size (1–250; the default differs per command). When `hasNextPage` is `true`, fetch the next page by passing `endCursor` to `--after`:

```sh
page=$(linear issue list --team ENG --limit 100)
cursor=$(jq -r '.pageInfo.endCursor' <<<"$page")
linear issue list --team ENG --limit 100 --after "$cursor"
```

To page backward, pass a cursor to `--before`; `--limit` then counts back from it. `--before` and `--after` can't be combined. Linear returns a backward page in reverse order, nearest the cursor first, so `startCursor` is the node next to the cursor and `endCursor` the one furthest back:

```sh
# The page before one you read forward: pass its startCursor.
linear issue list --team ENG --limit 100 --before "$start_cursor"
# Keep going back while hasPreviousPage is true: pass the backward page's endCursor.
linear issue list --team ENG --limit 100 --before "$end_cursor"
```

Linear only reports `hasNextPage` when paging forward and `hasPreviousPage` when paging backward; the other is always `false`.

A cursor is only valid for the command and filters it was issued under: repeat the same filters (`--team`, `--state`, …) when passing `--after` or `--before`.

---

## Issues

### List

```
linear issue list
linear issue list --team ENG
linear issue list --assignee me
linear issue list --assignee "Jane"
linear issue list --state "In Progress"
linear issue list --label "bug"
linear issue list --project "Redesign"
linear issue list --limit 100
```

Filters combine (AND). `--assignee me` matches the authenticated user. `--state` and `--label` are case-insensitive. Default limit: 50.

### Show

```
linear issue show ENG-123
linear issue show ENG-123 --field title
linear issue show ENG-123 --field branch_name
```

`--field` accepts snake_case or camelCase. Multiple `--field` flags print each value on its own line.

### Search

Full-text search across all issues:

```
linear issue search "auth token expiry"
linear issue search "payment" --limit 5
```

Default limit: 20.

### Create

`--team` (key, e.g. `ENG`) is required. Everything else is optional.

```
linear issue create --title "Fix login redirect" --team ENG
linear issue create --title "Add dark mode" --team DESIGN \
  --description "Support system preference via prefers-color-scheme" \
  --priority 2 \
  --assignee <user-id> \
  --state <state-id> \
  --labels <label-id1>,<label-id2> \
  --project <project-id> \
  --estimate 3 \
  --due-date 2026-05-01 \
  --parent ENG-100
```

To add relations such as "blocked by", create the issue first, then use `linear issue relation add` (see Relations below):

```sh
id=$(linear issue create --title "..." --team ENG | jq -r '.identifier')
linear issue relation add ENG-101 blocks "$id"
```

Priority values: `0` = none, `1` = urgent, `2` = high, `3` = medium, `4` = low.

`--assignee` takes a user ID (find it with `linear user list`, see Users below), or `me` for the authenticated user.

`--description-file <path>` reads the description from a file, or from stdin with `-`, instead of `--description`. Use it for multi-line markdown to avoid shell quoting:

```
linear issue create --title "Add dark mode" --team DESIGN --description-file description.md
printf '## Summary\n\nSupport dark mode.\n' | linear issue create --title "Add dark mode" --team DESIGN --description-file -
```

To obtain IDs for assignee, state, labels, or project, query the relevant resource first (see Users, Teams, Workflow states, Labels, Projects sections below).

### Update

```
linear issue update ENG-123 --title "New title"
linear issue update ENG-123 --description-file description.md
linear issue update ENG-123 --priority 1
linear issue update ENG-123 --state <state-id>
linear issue update ENG-123 --assignee me
linear issue update ENG-123 --due-date 2026-06-01
linear issue update ENG-123 --estimate 5
linear issue update ENG-123 --labels <label-id1>,<label-id2>
linear issue update ENG-123 --add-labels <label-id>
linear issue update ENG-123 --remove-labels <label-id>
linear issue update ENG-123 --parent ENG-100
linear issue update ENG-123 --parent none
linear issue update ENG-123 --assignee none
linear issue update ENG-123 --estimate none
linear issue update ENG-123 --due-date none
```

`--labels` replaces all existing labels; `--add-labels` and `--remove-labels` modify the existing set and cannot be combined with `--labels`.

`--assignee` takes a user ID (find it with `linear user list`, see Users below), or `me` for the authenticated user.

`--parent` takes an issue identifier (e.g. `ENG-100`) or UUID and moves the issue under that parent.

`none` clears a field: `--parent none` removes the parent, `--assignee none` unassigns the issue, `--estimate none` removes the estimate and `--due-date none` removes the due date. Fields not passed to `issue update` are left unchanged.

#### Several issues at once

Pass several IDs to give every issue the same update; `-` reads whitespace-separated IDs from stdin:

```
linear issue update ENG-1 ENG-2 ENG-3 --priority 2 --add-labels <label-id>
linear issue list --team ENG --label stale | jq -r '.nodes[].identifier' | linear issue update - --priority 4
```

With several IDs or `-`, the output is a JSON array of the updated issues, even if stdin held a single ID. `--title`, `--description` and `--description-file` are only allowed for a single issue (so `-` for IDs can't be combined with `--description-file -`, which would read stdin twice), and `--state` only when all issues are in the same team (state IDs are per team). Updates are sent 50 issues per request; if a later request fails, the error lists which issues were updated and which weren't.

#### Completing issues

Look up the team's completed state, then move the issues to it. A team can have several completed states (e.g. *Released* and *Done*); pick the one you mean by name:

```
state=$(linear state list --team ENG --type completed --name "Done" | jq -r '.nodes[0].id')
linear issue update ENG-123 ENG-124 --state "$state"
```

### Relations

A relation goes from `issue` to `relatedIssue` and has one of Linear's types:

- `blocks`: `issue` blocks `relatedIssue`
- `duplicate`: `issue` is a duplicate of `relatedIssue`
- `related`: the issues are related
- `similar`: the issues are similar

`relation add <issue> <type> <related-issue>` creates one and prints it. There is no "blocked by" or "duplicated by" type: swap the issues instead.

```
linear issue relation add ENG-123 blocks ENG-789       # ENG-123 blocks ENG-789
linear issue relation add ENG-456 blocks ENG-123       # ENG-123 is blocked by ENG-456
linear issue relation add ENG-123 duplicate ENG-100    # ENG-123 is a duplicate of ENG-100
linear issue relation add ENG-123 related ENG-321
```

`relation list` prints the issue's relations as Linear returns them: `relations` are those where the issue is `issue`, `inverseRelations` those where it is `relatedIssue`. Each node is `{ id, type, issue, relatedIssue }`. Each list holds at most 250 relations; `pageInfo.hasNextPage` is `true` if one was cut off, and there is no flag to page further.

```
linear issue relation list ENG-123
```

```json
{
  "relations": { "nodes": [{ "id": "<relation-id>", "type": "blocks", "issue": { "identifier": "ENG-123", ... }, "relatedIssue": { "identifier": "ENG-789", ... } }], "pageInfo": { "hasNextPage": false, ... } },
  "inverseRelations": { "nodes": [{ "id": "<relation-id>", "type": "blocks", "issue": { "identifier": "ENG-456", ... }, "relatedIssue": { "identifier": "ENG-123", ... } }], "pageInfo": { "hasNextPage": false, ... } }
}
```

`relation update <relation-id>` changes a relation in place, keeping its ID, and prints it. Pass at least one of `--type`, `--issue` and `--related-issue`; the others stay unchanged:

```
linear issue relation update <relation-id> --type related
linear issue relation update <relation-id> --issue ENG-456 --related-issue ENG-123   # "ENG-123 blocks ENG-456" becomes "ENG-456 blocks ENG-123"
```

`relation remove` takes a relation ID, so look it up with `list` first. It prints the `issueRelationDelete` payload (`{ entityId, lastSyncId, success }`):

```sh
# Remove "ENG-123 is blocked by ENG-456"
rel=$(linear issue relation list ENG-123 | jq -r '.inverseRelations.nodes[] | select(.type == "blocks" and .issue.identifier == "ENG-456") | .id')
linear issue relation remove "$rel"
```

---

## Comments

```
linear comment list ENG-123
linear comment list ENG-123 --limit 10
linear comment create ENG-123 --body "Confirmed fixed on staging."
linear comment create ENG-123 --body-file comment.md
```

`comment list` default limit: 50. `comment create` takes the body inline with `--body`, or with `--body-file <path>` from a file, or from stdin with `-`.

---

## Teams

```
linear team list
linear team list --limit 10
linear team show <id-or-key>
linear team show ENG
```

Default limit: 100.

Use team output to get `id` values needed by other commands, or `key` values for `--team` flags (matched case-insensitively, so `eng` works for `ENG`).

---

## Workflow states

```
linear state list
linear state list --team ENG
linear state list --team ENG --name "In Review"
linear state list --team ENG --type completed
```

Returns states ordered by team and position (within the returned page), each with `id`, `name`, `type`, `color`, `description`, `position` and `team`. `--name` is an exact, case-insensitive match. `--type` is one of `triage`, `backlog`, `unstarted`, `started`, `completed`, `canceled`. Default limit: 100.

Use this to look up the state ID for `issue create --state` and `issue update --state`. State names are per team, so pass `--team` when looking up a single state.

---

## Projects

```
linear project list
linear project list --limit 20
linear project show <project-id>
```

Default limit: 50.

---

## Cycles

```
linear cycle list
linear cycle list --team ENG
linear cycle list --active
linear cycle show <cycle-id>
```

Default limit: 20.

---

## Labels

```
linear label list
linear label list --team ENG
```

Default limit: 100.

---

## Templates

### List

```
linear template list
linear template list --team ENG
linear template list --limit 20
```

Omit `--team` to list all accessible templates. Default limit: 50.

Only one team's templates can be paged, so `--after` and `--before` require `--team`. Without `--team`, the output has no cursors and `hasNextPage` says whether `--limit` cut off any templates; raise `--limit` (up to 250) to see more.

### Show

```
linear template show <template-id>
```

### Create

`--name` is required. `--type` defaults to `issue`. `--team` is optional (omit for a global template).

```
linear template create --name "Bug Report" --team ENG
linear template create --name "Feature Request" --team ENG \
  --description "Standard template for new features" \
  --template-data '{"priority":3,"description":"## Summary\n\n## Acceptance criteria\n"}'
```

`--template-data` is a JSON object containing issue fields to pre-fill (title, description, priority, assignee, state, labels, estimate, etc.). Defaults to `{}`.

### Update

```
linear template update <template-id> --name "Revised Bug Report"
linear template update <template-id> --description "Updated description"
linear template update <template-id> --template-data '{"priority":1}'
```

### Delete

```
linear template delete <template-id>
```

Prints the `templateDelete` payload: `{ entityId, lastSyncId, success }`.

---

## Users

```
linear user list
linear user list --name "jane"
linear user list --email jane@example.com
linear user list --include-inactive
```

`--name` matches a case-insensitive substring of the name or display name; `--email` matches the whole email, ignoring case. Filters combine (AND). Only active users are listed unless `--include-inactive` is given. Default limit: 100.

---

## Current user

```
linear me
```

Returns the authenticated user's id, name, email, etc.

---

## Read-only mode

When `LINEAR_READONLY=1` is set, write commands (`issue create`, `issue update`, `issue relation add`, `issue relation update`, `issue relation remove`, `comment create`, `template create`, `template update`, `template delete`) are blocked. Use this in environments where mutations should not be allowed.

---

## Common patterns

**Get all my open issues:**

```sh
linear issue list --assignee me --state "Todo"
linear issue list --assignee me --state "In Progress"
```

**Find an issue and extract its branch name for checkout:**

```sh
linear issue show ENG-123 --field branch_name
```

**Create an issue and capture its identifier:**

```sh
linear issue create --title "..." --team ENG | jq -r '.identifier'
```

**Move an issue to a named state:**

```sh
state=$(linear state list --team ENG --name "In Review" | jq -r '.nodes[0].id')
linear issue update ENG-123 --state "$state"
```

`.nodes[0].id` is `null` if no state matched, so check it before updating.

**List active cycles for a team:**

```sh
linear cycle list --team ENG --active
```

**Find all bugs in a project:**

```sh
linear issue list --project "Q2 Launch" --label "bug"
```

---

## Notes

- All IDs (team IDs, user IDs, state IDs, label IDs, project IDs) are UUIDs. Use the list/show commands to discover them before passing to create/update.
- Issue identifiers (e.g. `ENG-123`) are accepted wherever a raw UUID ID is accepted.
- Output is always JSON — pipe through `jq` for filtering or extraction.
