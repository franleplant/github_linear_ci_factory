#!/usr/bin/env python3
"""Tie each guarantee of PRODUCT.md to what checks it, through trace.json.

  lake env lean Audit.lean | python3 trace.py check    fail if a name in trace.json does not exist, a guarantee is
                                                       missing, or TRACE.md is out of date
  lake env lean Audit.lean | python3 trace.py write    write TRACE.md

spec/check.sh runs the first.
"""
import json
import re
import sys
from pathlib import Path

from check import MODELS

HERE = Path(__file__).resolve().parent


def main():
    trace = json.loads((HERE / "trace.json").read_text())
    product = (HERE.parent / "PRODUCT.md").read_text()
    theorems = {line.split(" ", 1)[1] for line in sys.stdin.read().splitlines() if line.startswith("theorem ")}
    checked = {f"{m}.{p}" for m, d in MODELS.items() for p in d["invariants"] + d["steps"] + d["eventually"]}
    guarantees = re.findall(r"^\| \*\*(G\d+)\*\* \| (.+) \|$", product, re.M)
    ids = set(re.findall(r"\*\*([A-Z]+-\d+)\b", product))

    wrong = [f"{g} has no entry in trace.json" for g, _ in guarantees if g not in trace]
    known = {g for g, _ in guarantees} | {"LIFE"} | ids
    for g, t in trace.items():
        if g not in known:
            wrong.append(f"{g} is not in PRODUCT.md")
        wrong += [f"{g}: no theorem Plumbline.{n}" for n in t["lean"] if f"Plumbline.{n}" not in theorems]
        wrong += [f"{g}: spec/check.py does not check {n}" for n in t["tla"] if n not in checked]
        wrong += [f"{g}: PRODUCT.md has no {r}" for r in t["requirements"] if r not in ids]

    out = ["# What checks each guarantee", "",
           "Written by `spec/trace.py` from `spec/trace.json`. Do not edit it by hand. Lean theorems hold for any size.",
           "TLA+ properties hold within the bounds listed in `spec/check.py`. The last column is not checked by anything",
           "in `spec/`.", "",
           "| | Proved in Lean | Checked in TLA+ | Requirements touched | Only stated, or left out |",
           "|---|---|---|---|---|"]
    for g, t in trace.items():
        names = [", ".join(f"`{n}`" for n in t[k]) or "none" for k in ("lean", "tla")]
        out.append(f"| **{g}** | {names[0]} | {names[1]} | {', '.join(t['requirements'])} | {t['stated']} |")
    text = "\n".join(out) + "\n"
    file = HERE / "TRACE.md"
    if sys.argv[1:] == ["write"]:
        file.write_text(text)
    elif not file.exists() or file.read_text() != text:
        wrong.append("TRACE.md is out of date. Run trace.py write")

    for w in wrong:
        print("FAIL ", w)
    if not wrong:
        print(f"PASS  {len(guarantees)} guarantees are tied to checks that exist")
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main()
