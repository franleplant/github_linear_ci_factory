#!/usr/bin/env bash
# Runs the browser scripts at full speed against the real server and a real, empty Postgres.
# Screenshots go to evidence-out/. Arguments go to Playwright. To make films, use record.sh.
# JOURNEYS=1 runs the journeys of PRODUCT.md instead, with a real runner. They need root and the network.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
if [ -z "${DATABASE_URL:-}" ]; then exec scripts/with-postgres.sh "$0" "$@"; fi
programs=(-p server -p cli)
if [ "${JOURNEYS:-}" = 1 ]; then
  programs+=(-p runner -p practice)
  if [ -n "${TOUR:-}" ]; then project=tour; else project=journeys; fi
  set -- "--project=$project" "$@"
fi
cargo build -q --release "${programs[@]}"
# Where the programs are, also for the scripts that run them.
BUILT=$(realpath "${CARGO_TARGET_DIR:-target}")/release
export BUILT
scripts/packages.sh
(cd web && npm run -s build)
# Below the ports that systems hand out by themselves, so that it is free. SSH is 4000 above it, and Postgres above that.
export E2E_ORG=acme E2E_URL="http://localhost:$((20000 + RANDOM % 4000))"
# Files and working copies are gone with the run.
files=$(mktemp -d)
# setup.spec.ts sets this Plumbline up, and gives this token to the scripts that act as programs.
E2E_TOKEN=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n')
# Mail is written there, for the scripts to read as a person would.
export E2E_TOKEN PUBLIC_URL="$E2E_URL" MAIL_DIR="$files/mail" ADVISORIES="$PWD/web/e2e/advisories"
if [ "${JOURNEYS:-}" = 1 ]; then
  # The service that a team moves away from has a certificate of its own, as inside a company.
  export ELSEWHERE_CERT="$files/elsewhere.pem" ELSEWHERE_KEY="$files/elsewhere.key"
  ec=(-newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2)
  openssl req -x509 "${ec[@]}" -subj "/CN=Harbour" -keyout "$files/ca.key" -out "$files/ca.pem" 2>/dev/null
  openssl req -x509 "${ec[@]}" -CA "$files/ca.pem" -CAkey "$files/ca.key" -subj /CN=localhost \
    -addext subjectAltName=DNS:localhost -addext basicConstraints=critical,CA:FALSE \
    -keyout "$ELSEWHERE_KEY" -out "$ELSEWHERE_CERT" 2>/dev/null
  # Next to those that are trusted anyway, because one journey reads the real GitHub.
  cat "${SSL_CERT_FILE:-${NIX_SSL_CERT_FILE:-/etc/ssl/certs/ca-certificates.crt}}" "$files/ca.pem" >"$files/trusted.pem"
  trust=(env "SSL_CERT_FILE=$files/trusted.pem")
fi
# The stand-in for a model provider and the receiver of outgoing web requests are on this machine too.
REACH_INSIDE=127.0.0.1,localhost ALLOW_PRIVATE_ADDRESSES=1 ${trust[@]+"${trust[@]}"} "$BUILT/server" serve --listen "127.0.0.1:${E2E_URL##*:}" --web web/dist --files "$files" --copies "$files/copies" --ssh "127.0.0.1:$((${E2E_URL##*:} + 4000))" --ssh-name "localhost:$((${E2E_URL##*:} + 4000))" &
server=$!
trap 'kill $server; rm -rf "$files"' EXIT
for _ in $(seq 50); do curl -sf "$E2E_URL/api/catalog" >/dev/null && break; sleep 0.1; done
curl -sf "$E2E_URL/api/catalog" >/dev/null || { echo "The server did not start at $E2E_URL."; exit 1; }
(cd web && npx playwright test --trace off "$@")
