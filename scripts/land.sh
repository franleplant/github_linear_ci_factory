#!/usr/bin/env bash
# Lands a pull request: scripts/land.sh NUMBER, from its branch with everything committed.
#
# The rule is the one Plumbline's own merge queue keeps: main only moves to contents that were tested
# exactly as they land. So this brings main in, runs every check on the result, and merges only if
# neither main nor the branch moved in the meantime.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
pr=${1:?Usage: scripts/land.sh PULL_REQUEST_NUMBER}
repo=$(git remote get-url origin | sed -E 's#(\.git)?$##; s#.*[:/]([^/]+/[^/]+)$#\1#')
branch=$(git branch --show-current)
[ -z "$(git status --porcelain)" ] || { echo "Commit your changes first." >&2; exit 1; }
[ "$(gh api "repos/$repo/pulls/$pr" --jq .head.ref)" = "$branch" ] || { echo "Pull request $pr is not for $branch." >&2; exit 1; }

for attempt in 1 2 3 4 5; do
  git fetch -q origin main
  base=$(git rev-parse origin/main)
  if ! git merge --no-edit origin/main; then
    # What tools write is written again. Anything else needs a person or an agent.
    made=(Cargo.lock docs/reference web/src/api/ops.gen.ts)
    git checkout --theirs -- "${made[@]}"
    cargo metadata -q --format-version 1 >/dev/null || true
    git add -- "${made[@]}"
    left=$(git diff --name-only --diff-filter=U)
    [ -z "$left" ] || { git merge --abort; echo "Resolve these with main first, then run this again: $left" >&2; exit 1; }
    git commit -q --no-edit
  fi
  cargo xtask generate
  [ -z "$(git status --porcelain)" ] || { git add -A docs/reference web/src/api && git commit -qm "Generate again after bringing in main"; }
  scripts/check.sh
  git push -q origin "$branch"
  git fetch -q origin main
  if [ "$(git rev-parse origin/main)" != "$base" ]; then
    echo "main moved during attempt $attempt. Testing again on top of it."
    continue
  fi
  head=$(git rev-parse HEAD)
  # GitHub needs a moment after a push to work out whether it can merge.
  for _ in $(seq 30); do
    [ "$(gh api "repos/$repo/pulls/$pr" --jq '"\(.head.sha) \(.mergeable)"')" = "$head true" ] && break
    sleep 2
  done
  gh api -X PUT "repos/$repo/pulls/$pr/merge" -f merge_method=squash -f sha="$head" --jq .message
  git fetch -q origin main
  [ "$(git rev-parse 'origin/main^{tree}')" = "$(git rev-parse 'HEAD^{tree}')" ] || { echo "main does not have the contents that were tested. Look at it now." >&2; exit 1; }
  echo "Landed exactly what was tested."
  exit 0
done
echo "main kept moving. Try again." >&2
exit 1
