#!/usr/bin/env bash
# Every check, or only the ones named: rust postgres kani web e2e spec runner evidence.
# CI and scripts/land.sh run this same file, so passing here is passing there.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."

rust() {
  cargo fmt --all --check
  cargo clippy -q --workspace --all-targets -- -D warnings
  cargo test -q --workspace --exclude store-pg
}
postgres() { scripts/with-postgres.sh cargo test -q --release -p store-pg -- --nocapture; }
kani() {
  local version=0.69.0
  if [[ "$(cargo kani --version 2>/dev/null)" != *"Verifier $version "* ]]; then
    cargo install -q --locked --force "kani-verifier@$version"
    cargo kani setup
  fi
  (cd crates/rules && CARGO_TARGET_DIR=../../target/kani cargo kani --output-format terse)
}
# Installed again whenever the list of packages is newer than what is installed.
packages() { [ web/node_modules/.package-lock.json -nt web/package-lock.json ] || (cd web && npm ci --silent); }
web() {
  packages
  cargo xtask generate --check
  # Anything the screen does has to be an operation, so only one file may talk to the server.
  if grep -rnE '\b(fetch|XMLHttpRequest|WebSocket|EventSource|sendBeacon)\b *\(' web/src --include='*.ts' --include='*.tsx' | grep -v '^web/src/api/client.ts:'; then
    echo "Only web/src/api/client.ts may talk to the server." >&2
    return 1
  fi
  node web/check/text.ts
  node --test --test-reporter=dot 'web/check/*.test.ts'
  # Scripts take test and expect from film.ts, so that any of them can be filmed at a human pace.
  if grep -rlE '\b(test|expect)\b.*from "@playwright/test"' web/e2e | grep -v '^web/e2e/film.ts$'; then
    echo 'Import test and expect from "./film" in these files, and not from "@playwright/test". See docs/BUILD.md, Recordings.' >&2
    return 1
  fi
  (cd web && npm run -s build)
}
e2e() { packages; scripts/e2e.sh; }
spec() {
  spec/check.sh
  # The product answers the way the proved ticket rules do.
  ORACLE="$PWD/spec/lean/.lake/build/bin/oracle" cargo test -q -p sim --test oracle -- --ignored
}
# Real steps in real container images. Only root can give them all the users that images expect.
runner() {
  if [ "$(id -u)" != 0 ] && sudo -n true 2>/dev/null; then
    # Cargo starts tests with this.
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sudo -E env PATH=$PATH"
  fi
  cargo test -q -p runner --test steps -- --ignored --nocapture
}
evidence() { cargo xtask evidence; }

[ $# -gt 0 ] || set -- rust web evidence postgres kani e2e spec runner
for stage in "$@"; do
  case "$stage" in rust | postgres | kani | web | e2e | spec | runner | evidence) ;; *) echo "No check called $stage" >&2; exit 2 ;; esac
  echo "== $stage"
  start=$SECONDS
  # A subshell with its own -e, because -e is ignored inside a condition.
  (set -e; "$stage")
  echo "== $stage passed in $((SECONDS - start)) s"
done
