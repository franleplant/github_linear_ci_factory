#!/usr/bin/env bash
# Makes the test day of QUAL-15: a day of work by six people and more than three hundred agents, with
# trouble planted in it. SEED=2 scripts/day.sh makes another one. KEEP=1 leaves the server running
# afterwards, for people who try to find the trouble. The answers go to evidence-out/day.json.
# After the day, someone comes back to it and steers (J11). FILM=1 records that, at a pace a person can
# follow.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
if [ -z "${DATABASE_URL:-}" ]; then exec scripts/with-postgres.sh "$0" "$@"; fi
# Its clock can be moved, which no release allows.
cargo build -q --release -p server --features moved-clock
(cd web && npm run -s build)
files=$(mktemp -d)
port=${PORT:-$((20000 + RANDOM % 9000))}
export E2E_ORG=acme E2E_URL="http://localhost:$port" PUBLIC_URL="http://localhost:$port" MAIL_DIR="$files/mail"
export E2E_TOKEN DAY_CLOCK="$files/clock" DAY=1
E2E_TOKEN=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
# Two hours before the day that ends now begins. It never goes back from there.
echo "-$((11 * 3600000 + 1800000))" >"$DAY_CLOCK"
mkdir -p evidence-out
REACH_INSIDE=127.0.0.1 ALLOW_PRIVATE_ADDRESSES=1 ADVISORIES=off "${CARGO_TARGET_DIR:-target}/release/server" serve --listen "127.0.0.1:$port" --web web/dist --files "$files/files" --copies "$files/copies" &
server=$!
trap 'kill $server; rm -rf "$files"' EXIT
for _ in $(seq 100); do curl -sf "$E2E_URL/api/catalog" >/dev/null && break; sleep 0.1; done
(cd web && npx playwright test --trace off --project day "$@")
if [ -n "${FILM:-}" ]; then rm -rf evidence-out/films; fi
(cd web && RECORD=${FILM:-} npx playwright test --trace off --project monday)
if [ -n "${FILM:-}" ]; then scripts/films.sh; fi
if [ -n "${KEEP:-}" ]; then
  echo "The day is at $E2E_URL/$E2E_ORG. Files are in $files. Stop it with Ctrl-C."
  wait $server
fi
