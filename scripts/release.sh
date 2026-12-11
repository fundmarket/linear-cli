#!/usr/bin/env bash
# Tags HEAD as v(N+1), where vN is the highest release tag on the remote, and
# pushes the tag, which triggers the release workflow.
set -euo pipefail

remote=origin
branch=main

fail() {
  echo "error: $*" >&2
  exit 1
}

[[ "$(git rev-parse --abbrev-ref HEAD)" == "$branch" ]] || fail "releases are tagged from $branch"
[[ -z "$(git status --porcelain)" ]] || fail "working tree is not clean"

git fetch --quiet "$remote" "$branch"
[[ "$(git rev-parse HEAD)" == "$(git rev-parse "$remote/$branch")" ]] ||
  fail "HEAD differs from $remote/$branch; push or pull first"

# The remote is the source of truth: local tags may be stale or unpushed.
tags=$(git ls-remote --tags --refs "$remote" 'v*' | sed -n 's|.*refs/tags/\(v[0-9][0-9]*\)$|\1|p')
latest=$(sed 's/^v//' <<<"$tags" | sort -n | tail -n 1)
next="v$((${latest:-0} + 1))"

head_tags=$(git ls-remote --tags "$remote" | awk -v head="$(git rev-parse HEAD)" '$1 == head && $2 ~ /\^\{\}$/ { gsub(/^refs\/tags\/|\^\{\}$/, "", $2); print $2 }')
[[ -z "$head_tags" ]] || fail "HEAD is already released as ${head_tags//$'\n'/, }"

git tag --annotate "$next" --message "$next"
git push "$remote" "refs/tags/$next"
echo "Released $next"
