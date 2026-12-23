#!/usr/bin/env bash
# Runs a command in GitHub Actions for as long as SHA is the newest commit of BRANCH at URL. When a
# newer one is pushed it stops, says so in $GITHUB_ENV with OLD=yes, and ends well. GitHub could
# cancel such a run by itself, but sends an email for a cancelled run.
# If the newest can not be found out, or there is no BRANCH, the command just runs.
set -uo pipefail
old() {
  [ -n "${BRANCH:-}" ] || return 1
  local now
  now=$(git ls-remote "$URL" "refs/heads/$BRANCH" 2>/dev/null | cut -f1)
  [ -n "$now" ] && [ "$now" != "$SHA" ]
}
leave() {
  echo "Something newer was pushed. This one stops, and counts as neither passed nor failed."
  echo "OLD=yes" >>"$GITHUB_ENV"
  exit 0
}
old && leave
setsid --wait "$@" &
runs=$!
looked=$SECONDS
while kill -0 "$runs" 2>/dev/null; do
  sleep 1
  if [ $((SECONDS - looked)) -ge "${LOOK:-60}" ]; then
    looked=$SECONDS
    if old; then
      # setsid forks when it leads a group already, so the group is that of the child or its own.
      for p in $(pgrep -P "$runs") "$runs"; do kill -TERM -- "-$p" 2>/dev/null; done
      leave
    fi
  fi
done
wait "$runs"
