#!/usr/bin/env bash
# Every check, or only the ones named: rust postgres kani web e2e spec runner evidence.
# e2e-1 and e2e-2 are the halves of e2e.
# There is also speed, only when named, because a busy machine can fail it, and install, which needs
# Docker and tries the images and instructions of docs/OPERATE.md. stranger installs with only what that
# page says and does J1 there. cut-off is e2e without any network, and needs root. systems tries the command line
# program and the runner for Windows and macOS. journeys does the journeys of PRODUCT.md with real containers, and
# needs root and the network. reader works with the product through Orca, a screen reader, on Linux. day makes the test day of docs/PROOF.md, with 308 agents.
# model asks a real model provider with the key in MODEL_KEY: the Claude API, or the one at MODEL_ADDRESS
# with MODEL_NAME. It costs a small part of a cent. A model on this computer needs its host in REACH_INSIDE.
# scripts/land.sh runs some of them before a merge. All of them run on main again and again.
#
# Checks run side by side, except postgres and e2e, which measure time and so run alone afterwards.
# A check that passed on committed files is remembered in .git/checked under a hash of everything it
# reads. Only with REUSE=1 is a check skipped because of that.
set -euo pipefail
. "$(dirname "$0")/env.sh"
cd "$(dirname "$0")/.."
# Installs the toolchain if it is not there. Checks side by side would each try, and break it.
cargo --version >/dev/null

rust() {
  cargo fmt --all --check
  cargo clippy -q --workspace --all-targets -- -D warnings
  # Everything that fails, and not only the first, because main is looked at once an hour or so.
  cargo test -q --no-fail-fast --workspace --exclude store-pg
}
postgres() {
  scripts/with-postgres.sh cargo test -q --release -p store-pg -- --nocapture
  # The program itself, started and stopped the way an operator does.
  scripts/with-postgres.sh cargo test -q --release -p server --test operate -- --ignored
}
install() {
  python3 scripts/try_install.py
  python3 scripts/try_loss.py
}
stranger() { python3 scripts/try_stranger.py; }
# Every browser script again, on a computer that reaches nothing outside itself. Building may need the network.
cut-off() {
  cargo build -q --release -p server -p cli
  scripts/packages.sh
  python3 scripts/cut_off.py scripts/e2e.sh
}
model() {
  # A proxy that adds the key itself would also add it to the request that has to fail.
  local only=()
  if [ -n "${MODEL_KEY_IS_ADDED:-}" ]; then only=(a_real_model); fi
  cargo test -q -p models --test real -- --ignored --nocapture "${only[@]}"
}
speed() { scripts/with-postgres.sh cargo test -q --release -p store-pg -- --ignored --nocapture; }
systems() { scripts/other_systems.sh; }
kani() {
  local version=0.69.0
  if [[ "$(cargo kani --version 2>/dev/null)" != *"Verifier $version "* ]]; then
    cargo install -q --locked --force "kani-verifier@$version"
    cargo kani setup
  fi
  (cd crates/rules && CARGO_TARGET_DIR=../../target/kani cargo kani --output-format terse)
}
web() {
  scripts/packages.sh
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
e2e() { scripts/e2e.sh; }
# The same in two halves, for two machines. Each needs all the scripts first, for the content they leave.
e2e-1() { scripts/e2e.sh --shard=1/2; }
e2e-2() { scripts/e2e.sh --shard=2/2; }
journeys() { JOURNEYS=1 scripts/e2e.sh; }
day() { scripts/day.sh; }
reader() { scripts/reader.sh; }
spec() {
  # The models and proofs are slow and read few files. The mark sits next to the oracle they build,
  # so that skipping them never leaves an oracle from another version.
  local models mark=spec/lean/.lake/passed
  models=$(key models)
  if [ -n "${REUSE:-}" ] && [ -n "$models" ] && [ "$(cat "$mark" 2>/dev/null)" = "$models" ]; then
    echo "== models and proofs passed before on exactly these files"
  else
    rm -f "$mark"
    spec/check.sh
    if [ -n "$models" ] && [ "$(key models)" = "$models" ]; then echo "$models" >"$mark"; fi
  fi
  # The product answers the way the proved ticket rules do.
  ORACLE="$PWD/spec/lean/.lake/build/bin/oracle" cargo test -q -p sim --test oracle -- --ignored
}
evidence() {
  cargo xtask evidence
  python3 scripts/land_test.py
}
# Real steps in real container images. Only root can give them all the users that images expect.
runner() {
  if [ "$(id -u)" != 0 ] && sudo -n true 2>/dev/null; then
    # Cargo starts tests with this.
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="sudo -E env PATH=$PATH"
  fi
  # One of them connects to a workbench as people do, with ssh and the command line program.
  cargo build -q -p cli
  cargo test -q -p runner --test steps -- --ignored --nocapture
}

# What the slow checks read. The others may read anything, and so may the rest of spec.
reads() {
  case "$1" in
    kani) echo crates/rules Cargo.toml Cargo.lock rust-toolchain.toml clippy.toml flake.nix flake.lock scripts/check.sh ;;
    models) echo spec PRODUCT.md flake.nix flake.lock scripts/check.sh ;;
    *) echo . ;;
  esac
}
# The name a pass is remembered under. Nothing when there are changes that are not committed.
key() {
  [ -z "$(git status --porcelain)" ] || return 0
  # shellcheck disable=SC2046
  echo "$1-$(git ls-tree -r HEAD -- $(reads "$1") | sha256sum | cut -d' ' -f1)"
}
# Without the cache for small edits. A check that was stopped while compiling left a cache behind that
# made every later build fail to link.
export CARGO_INCREMENTAL=0
# Installs the pinned Rust if it is missing. Checks that start together would each try to, and collide.
cargo --version >/dev/null
checked="$(git rev-parse --path-format=absolute --git-common-dir)/checked"
logs=$(mktemp -d)
running=()
trap 'for p in "${running[@]}"; do kill "$p" 2>/dev/null || true; done; rm -rf "$logs"' EXIT
mkdir -p "$checked"

run() {
  local stage=$1 start=$SECONDS before
  before=$(key "$stage")
  if [ -n "${REUSE:-}" ] && [ -n "$before" ] && [ -e "$checked/$before" ]; then
    echo "== $stage passed before on exactly these files"
    return
  fi
  # A subshell with its own -e, because -e is ignored inside a condition.
  (set -e; "$stage")
  # Something edited during the check makes the result about neither version.
  if [ -n "$before" ] && [ "$(key "$stage")" = "$before" ]; then touch "$checked/$before"; fi
  echo "== $stage passed in $((SECONDS - start)) s"
}

[ $# -gt 0 ] || set -- rust web evidence kani spec runner postgres e2e
together=() alone=()
for stage in "$@"; do
  case "$stage" in
    rust | kani | web | spec | runner | evidence) together+=("$stage") ;;
    postgres | e2e | e2e-1 | e2e-2 | speed | install | stranger | cut-off | systems | journeys | day | reader | model) alone+=("$stage") ;;
    *) echo "No check called $stage" >&2; exit 2 ;;
  esac
done
if [ ${#together[@]} = 1 ]; then alone=("${together[@]}" "${alone[@]}") together=(); fi
# Rustup fetches a missing toolchain at its first use, and two uses at once break each other.
rustc --version >/dev/null
for stage in "${together[@]}"; do
  echo "== $stage started"
  (run "$stage") >"$logs/$stage" 2>&1 &
  running+=($!)
done
failed=()
for i in "${!together[@]}"; do
  wait "${running[$i]}" || failed+=("${together[$i]}")
  cat "$logs/${together[$i]}"
done
running=()
if [ ${#failed[@]} -gt 0 ]; then echo "Failed: ${failed[*]}" >&2; exit 1; fi
for stage in "${alone[@]}"; do
  echo "== $stage"
  (run "$stage") &
  running=($!)
  wait $! || { echo "Failed: $stage" >&2; exit 1; }
  running=()
done
