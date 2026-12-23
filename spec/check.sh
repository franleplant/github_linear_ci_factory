#!/usr/bin/env bash
# Run every check of the specification. Exits non-zero on any failure, on any
# unfinished proof, and on any added axiom. Uses lake from PATH if it is the
# pinned version, and the jar in TLA2TOOLS_JAR if set. Otherwise it downloads
# them into spec/.tools the first time, which needs curl, tar and zstd. Always
# needs bash, Java 11 or later, and Python 3.9 or later.
set -euo pipefail
cd "$(dirname "$0")"

LEAN_VERSION=4.37.1
LEAN_SHA=dd354d8f12414de3ca9c53290c70c38f4272bd6d6c9b659da24fd3438873bea1
TLA_VERSION=1.7.4
TLA_SHA=936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88
tools="$PWD/.tools"

fetch() { # url sha file
  mkdir -p "$tools"
  curl -fsSL --retry 3 -o "$3.part" "$1"
  echo "$2  $3.part" | sha256sum -c --quiet
  mv "$3.part" "$3"
}

if [[ -z "${TLA2TOOLS_JAR:-}" ]]; then
  export TLA2TOOLS_JAR="$tools/tla2tools-$TLA_VERSION.jar"
  [[ -f "$TLA2TOOLS_JAR" ]] || fetch \
    "https://github.com/tlaplus/tlaplus/releases/download/v$TLA_VERSION/tla2tools.jar" "$TLA_SHA" "$TLA2TOOLS_JAR"
fi

pinned() { command -v lake >/dev/null && lean --version 2>/dev/null | grep -q "version $LEAN_VERSION,"; }
if ! pinned; then
  lean="$tools/lean-$LEAN_VERSION"
  if [[ ! -x "$lean/bin/lake" ]]; then
    [[ "$(uname -sm)" == "Linux x86_64" ]] || { echo "Put Lean $LEAN_VERSION on PATH first." >&2; exit 1; }
    archive="$tools/lean.tar.zst"
    fetch "https://github.com/leanprover/lean4/releases/download/v$LEAN_VERSION/lean-$LEAN_VERSION-linux.tar.zst" \
      "$LEAN_SHA" "$archive"
    rm -rf "$lean.part"
    mkdir -p "$lean.part"
    tar --zstd -xf "$archive" -C "$lean.part" --strip-components=1
    rm "$archive"
    mv "$lean.part" "$lean"
  fi
  export PATH="$lean/bin:$PATH"
  pinned || { echo "Lean $LEAN_VERSION is needed." >&2; exit 1; }
fi

echo "== Lean: proofs and oracle"
(cd lean && lake build)
theorems="$(cd lean && lake env lean Audit.lean)" || { echo "FAIL  $theorems"; exit 1; }
echo "PASS  every proof is complete and adds no axiom"

echo "== Trace: guarantees to checks"
python3 trace.py check <<<"$theorems"

echo "== TLA+: models and their broken variants"
python3 check.py

echo "== Behaviours exported from the models, replayed in the Lean oracle"
python3 traces.py check
