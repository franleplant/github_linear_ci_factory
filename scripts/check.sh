#!/usr/bin/env bash
# Every check, or only the ones named: rust postgres kani web e2e spec evidence.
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
packages() {
  # Again whenever the list of packages changes, as it does when someone adds one.
  cmp -s web/package-lock.json web/node_modules/.installed || (cd web && npm ci --silent && cp package-lock.json node_modules/.installed)
}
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
  # A command shown on screen has to be the one the program itself would write.
  cargo xtask commands | node web/test/commands.ts
}
e2e() { packages; scripts/e2e.sh; }
spec() {
  # Minutes of work that depend only on these files. When exactly they already passed here, that
  # result stands. CI always starts from nothing.
  local inputs passed
  inputs=$(git ls-files -s spec flake.nix flake.lock scripts/check.sh | sha256sum | cut -c1-32)
  passed=target/passed/spec-$inputs
  if [ -f "$passed" ] && [ -z "$(git status --porcelain spec flake.nix flake.lock scripts/check.sh)" ]; then
    echo "Passed before with the same files."
    return
  fi
  spec/check.sh
  mkdir -p target/passed && touch "$passed"
}
evidence() { cargo xtask evidence; }

[ $# -gt 0 ] || set -- rust web evidence postgres kani e2e spec
for stage in "$@"; do
  case "$stage" in rust | postgres | kani | web | e2e | spec | evidence) ;; *) echo "No check called $stage" >&2; exit 2 ;; esac
  echo "== $stage"
  start=$SECONDS
  # A subshell with its own -e, because -e is ignored inside a condition.
  (set -e; "$stage")
  echo "== $stage passed in $((SECONDS - start)) s"
done
