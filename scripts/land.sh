#!/usr/bin/env bash
# Lands a pull request: scripts/land.sh NUMBER, from its branch with everything committed.
#
# The rule is the one Plumbline's own merge queue keeps: main only moves to contents that were tested
# exactly as they land. So this brings main in, checks the result, and merges only if neither main
# nor the branch moved in the meantime.
#
# Pull requests take turns, so that main stands still for whoever is landing. Checks run first, and
# only what passed them lines up. The line is a hidden last line in the description of each open
# pull request. It says since when it waits and when it was last seen, and one not seen for five
# minutes loses its place. The line only saves time: the rule above holds without it.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
pr=${1:?Usage: scripts/land.sh PULL_REQUEST_NUMBER}
repo=$(git remote get-url origin | sed -E 's#(\.git)?$##; s#.*[:/]([^/]+/[^/]+)$#\1#')
branch=$(git branch --show-current)
[ -z "$(git status --porcelain)" ] || { echo "Commit your changes first." >&2; exit 1; }
[ "$(gh api "repos/$repo/pulls/$pr" --jq .head.ref)" = "$branch" ] || { echo "Pull request $pr is not for $branch." >&2; exit 1; }

mark='<!-- landing '
# Writes this pull request's place in line, or removes it when given nothing.
place() {
  local body
  body=$(gh api "repos/$repo/pulls/$pr" --jq '.body // ""' | tr -d '\r' | sed "/^$mark/d")
  [ -z "$1" ] || body+=$'\n'"$mark$1 -->"
  gh api -X PATCH "repos/$repo/pulls/$pr" -f body="$body" --jq empty
}
# The pull request whose turn it is. One that has its turn keeps it, and then the longest wait goes first.
first() {
  gh api "repos/$repo/pulls?state=open&per_page=100" --jq "[.[] | {number, place: ((.body // \"\")
      | capture(\"<!-- landing (?<state>turn|waiting) since=(?<since>[0-9]+) seen=(?<seen>[0-9]+) -->\")?)}
    | select((.place.seen | tonumber) > now - 300)]
    | sort_by(.place.state != \"turn\", (.place.since | tonumber), .number) | .[0].number // empty"
}
seen=
leave() {
  [ -z "$seen" ] || kill "$seen" 2>/dev/null || true
  [ -z "$seen" ] || place "" || true
}
trap leave EXIT
trap 'exit 130' INT TERM
# Keeps the place in line fresh in the background.
stay() {
  local state=$1
  if [ -n "$seen" ]; then kill "$seen" 2>/dev/null || true; wait "$seen" 2>/dev/null || true; fi
  place "$state since=$since seen=$(date +%s)"
  (trap - EXIT INT TERM; while sleep 60; do place "$state since=$since seen=$(date +%s)" || true; done) >/dev/null 2>&1 &
  seen=$!
}

# Brings main in. Files that programs write are made again, because both sides adding operations or
# crates to them means nothing. Any other conflict needs someone to look.
bring_main_in() {
  local made=(Cargo.lock docs/reference web/src/api/ops.gen.ts) left
  if ! git merge --no-edit origin/main; then
    git checkout --theirs -- "${made[@]}"
    cargo metadata -q --format-version 1 >/dev/null || true
    git add -- "${made[@]}"
    left=$(git diff --name-only --diff-filter=U)
    if [ -n "$left" ]; then
      git merge --abort
      echo "Resolve these with main, commit, and try again: $left" >&2
      return 1
    fi
    git commit -q --no-edit
  fi
  # Committed before the checks run, because a pass is only remembered for committed files.
  cargo xtask generate
  [ -z "$(git status --porcelain)" ] || { git add -- "${made[@]}" && git commit -qm "Generate again after bringing in main"; }
}

test_with_main() {
  git fetch -q origin main
  base=$(git rev-parse origin/main)
  bring_main_in
  # Enters the environment again, because main may have brought in another one.
  env -u IN_DEV_ENV REUSE=1 scripts/check.sh
}

test_with_main
since=$(date +%s)
stay waiting
told=
while true; do
  turn=$(first || true)
  if [ "$turn" = "$pr" ]; then
    stay turn
    sleep 3 # long enough to see someone who took it in the same moment
    [ "$(first || true)" != "$pr" ] || break
    stay waiting
  elif [ "$turn" != "$told" ]; then
    echo "Waiting for pull request $turn to land."
    told=$turn
  fi
  sleep 15
done
echo "It is this pull request's turn."

for attempt in 1 2 3 4 5; do
  test_with_main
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
echo "main kept moving, so something is landing without taking turns. Find out what, then try again." >&2
exit 1
