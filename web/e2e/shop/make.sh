#!/usr/bin/env bash
# Runs the real tools on the shop and keeps what they print in evidence/. Only needed after changing
# the shop. Needs what scripts/check.sh needs, and Lean from spec/check.sh.
set -euo pipefail
. "$(dirname "$0")/../../../scripts/env.sh"
cd "$(dirname "$0")"
here=$PWD
lean=$(command -v lean || ls "$here"/../../../spec/.tools/lean-*/bin/lean | tail -1)
llvm=$(dirname "$(find "$(rustc --print sysroot)" -name llvm-cov | head -1)")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="$work/target" CARGO_TERM_COLOR=never
for version in before first second; do
  tree="$work/shop"
  mkdir -p "$tree"
  cp -r "$here/$version/." "$tree/"
  out="$here/evidence/$version"
  rm -rf "$out" && mkdir -p "$out"
  (
    cd "$tree"
    cp spec/Till.cfg "$out/Till.cfg"
    (cd spec && java -XX:+UseParallelGC -cp "$TLA2TOOLS_JAR" tlc2.TLC -metadir "$work/tlc" -workers 1 -config Till.cfg Till.tla >"$out/tlc.txt" 2>&1) || true
    "$lean" proof/Refund.lean >"$out/lean.txt" 2>&1
    cargo kani >"$out/kani.txt" 2>&1
    cargo test >"$out/cargo-test.txt" 2>&1
    cargo run -q --release --example speed >"$work/$version.speed"
    export RUSTFLAGS=-Cinstrument-coverage CARGO_TARGET_DIR="$work/covered"
    cargo test -q --tests --no-run --message-format=json 2>/dev/null >"$work/built.json"
    mapfile -t tests < <(python3 -c 'import json,sys;print(*[x["executable"] for x in map(json.loads,open(sys.argv[1])) if x.get("executable")],sep="\n")' "$work/built.json")
    rm -f "$work"/profile-*
    for test in "${tests[@]}"; do LLVM_PROFILE_FILE="$work/profile-%p" "$test" >/dev/null; done
    "$llvm/llvm-profdata" merge -sparse "$work"/profile-* -o "$work/all.profdata"
    "$llvm/llvm-cov" export --format=lcov --instr-profile="$work/all.profdata" --ignore-filename-regex='registry|rustc|tests/' \
      "${tests[@]/#/--object=}" |
      sed "s#^SF:$tree/#SF:#" >"$out/lcov.info"
  )
  node "$here/film.mjs" "$tree/web/order.html" "$out" "$version"
  python3 - "$work/before.speed" "$work/$version.speed" >"$out/speed.json" <<'P'
import json, sys
base, now = (json.load(open(f)) for f in sys.argv[1:])
print(json.dumps({"evidence": 1, "tool": "speed.rs", "results": [{
    "name": "200,000 receipts", "kind": "benchmark", "ended": "passed",
    "limits": ["One machine", "12 repeats"],
    "measured": [{"name": "time", "unit": "ms", "samples": now, **({} if now == base else {"base": base})}]}]}, indent=1))
P
  sed -i "s#$tree#/shop#g; s#$work#/tmp#g" "$out"/*.txt "$out"/lcov.info
done
