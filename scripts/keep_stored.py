#!/usr/bin/env python3
"""Keeps one of each form of stored record, as this release writes them: scripts/keep_stored.py

Run it before a release, and commit crates/sim/stored. From then on tests check that newer code
still reads them (crates/kernel/src/stored.rs). It runs the tests that store the most, which takes
about 20 minutes, and only adds what is not there yet. With a folder as argument, it takes what an
earlier run left there and runs nothing.
"""

import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

TOP = Path(__file__).resolve().parent.parent
MOST = 12  # of each table


def paths(value: object, at: str = "") -> set[str]:
    """Which fields there are and of what kind, whatever is in them."""
    if isinstance(value, dict):
        # A name that is not plain is an identifier or a place, and can be anything.
        named = ((k if re.fullmatch("[a-z_]{1,23}", k) else "*", v) for k, v in value.items())
        return {at + "{}"}.union(*(paths(v, f"{at}.{k}") for k, v in named))
    if isinstance(value, list):
        return {at + "[]"}.union(*(paths(v, at + "[]") for v in value))
    return {f"{at}:{type(value).__name__}"}


def main() -> None:
    release = re.search(r'^version = "(.+)"', (TOP / "Cargo.toml").read_text(), re.M)[1]
    kept = TOP / f"crates/sim/stored/{release}.jsonl"
    folder = Path(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="stored-"))
    if len(sys.argv) == 1:
        tests = ["cargo", "test", "-q", "-p", "sim", "-p", "server", "-p", "app"]
        subprocess.run(tests, cwd=TOP, env=os.environ | {"KEEP_STORED": str(folder)}, check=True)
    ours = {p.name for p in (TOP / "crates").iterdir()} - {"sim"}
    lines = kept.read_text().splitlines() if kept.exists() else []
    seen: dict[tuple[str, str], set[str]] = {}
    count: dict[tuple[str, str], int] = {}
    new = [f.read_text().rstrip("\n") for f in sorted(folder.iterdir())]
    # The largest first, because they have the most in them.
    result = []
    for n, line in enumerate(lines + sorted(new, key=lambda text: (-len(text), text))):
        record = json.loads(line)
        table = (record["of"], record["table"])
        what = paths(json.loads(record["value"]))
        is_new = what - seen.get(table, set()) and count.get(table, 0) < MOST and record["of"] in ours
        if n < len(lines) or (is_new and len(line) < 20_000):
            result.append((*table, line))
            seen[table] = seen.get(table, set()) | what
            count[table] = count.get(table, 0) + 1
    kept.parent.mkdir(exist_ok=True)
    kept.write_text("".join(line + "\n" for *_, line in sorted(result)))
    code = {of: "".join(f.read_text() for f in (TOP / "crates" / of / "src").rglob("*.rs")) for of in sorted(ours)}
    tables = {(of, t) for of, text in code.items() for t in re.findall(r'const TABLE: &\'static str = "(.+?)"', text)}
    for of, table in sorted(tables - set(seen)):
        print(f"No test stores {table} of {of}, so nothing is known about it.")
    print(f"{len(result)} records of {len(seen)} tables are in {kept.relative_to(TOP)}.")


if __name__ == "__main__":
    main()
