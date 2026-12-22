#!/usr/bin/env bash
# Records the web app against the real server and a real, empty Postgres. Recordings and
# screenshots go to evidence-out/. Arguments go to Playwright.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -z "${KEEL_DATABASE:-}" ]; then exec scripts/with-postgres.sh "$0" "$@"; fi
cargo build -q --release -p keel-server
(cd web && npm run -s build)
export KEEL_ORG=acme KEEL_URL="http://127.0.0.1:$((40000 + RANDOM % 9000))"
KEEL_TOKEN=$(target/release/keel-server init --org "$KEEL_ORG" --owner "Sam")
export KEEL_TOKEN
target/release/keel-server serve --listen "${KEEL_URL#http://}" --web web/dist &
server=$!
trap 'kill $server' EXIT
for _ in $(seq 50); do curl -sf "$KEEL_URL/api/catalog" >/dev/null && break; sleep 0.1; done
(cd web && npx playwright test --trace off "$@")
