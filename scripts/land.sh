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

# Brings main in. When both sides add operations or crates, two files that programs write conflict,
# which means nothing: they are made again. Any other conflict needs someone to look.
bring_main_in() {
  local made="Cargo.lock web/src/api/ops.gen.ts" file
  git merge --no-edit origin/main && return
  for file in $(git diff --name-only --diff-filter=U); do
    if [[ " $made " != *" $file "* ]]; then
      echo "Resolve the conflicts with main, commit, and try again." >&2
      return 1
    fi
    git checkout -q --theirs "$file"
  done
  cargo xtask generate
  # shellcheck disable=SC2086
  git add $made
  git commit -q --no-edit
}

for attempt in 1 2 3 4 5; do
  git fetch -q origin main
  base=$(git rev-parse origin/main)
  bring_main_in
  # Main may have brought a newer environment, so this enters it again.
  env -u IN_DEV_ENV scripts/check.sh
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
