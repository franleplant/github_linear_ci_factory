"""Lands pull requests in small practice repositories, with a stand-in for GitHub.

Run it as python3 scripts/land_test.py. The practice check fails when any area says "broken", or
when x and y are both there. A test can hold the checks of a pull request until it says go, so that
nothing depends on how fast the machine is.
"""

import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

HERE = Path(__file__).resolve().parent

GH = '''#!/usr/bin/env python3
import fcntl, json, os, re, subprocess, sys
W, args, method, fields, path = "@W", sys.argv[2:], "GET", {}, ""
while args:
    a = args.pop(0)
    if a == "-X": method = args.pop(0)
    elif a == "-f": k, v = args.pop(0).split("=", 1); fields[k] = v
    else: path = a
if "/labels" in path or "/dispatches" in path:
    open(W + "/asked", "a").write(f"{method} {path.split('/', 3)[3]}\\n")
    print("[]")
    sys.exit()
def git(*c):
    return subprocess.run(["git", "-C", W + "/up/origin.git", *c], text=True, capture_output=True, check=True).stdout.strip()
def view(p):
    return {"number": p["number"], "body": p["body"], "mergeable": True, "head": {"ref": p["ref"], "sha": git("rev-parse", p["ref"])}}
with open(W + "/lock", "w") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    pulls = json.load(open(W + "/pulls.json"))
    number = re.search(r"pulls/(\\d+)", path)
    if not number:
        print(json.dumps([view(p) for p in pulls if p["open"]]))
        sys.exit()
    p = next(p for p in pulls if p["number"] == int(number[1]))
    if path.endswith("/merge"):
        head = view(p)["head"]["sha"]
        assert head == fields["sha"]
        tree = git("merge-tree", "--write-tree", "main", head).split()[0]
        git("update-ref", "refs/heads/main", git("commit-tree", tree, "-p", "main", "-m", f"{p['number']}"))
        p["open"] = False
    elif "body" in fields:
        p["body"] = fields["body"]
    with open(W + "/pulls.new", "w") as f:
        json.dump(pulls, f)
    os.replace(W + "/pulls.new", W + "/pulls.json")
    print(json.dumps(view(p)))
'''
CARGO = """#!/usr/bin/env bash
if [ "$1 $2" = "xtask generate" ]; then mkdir -p docs/reference; ls areas | sort >docs/reference/index; fi
if [ "$1" = fmt ]; then sort -o list list; fi
"""
CHECK = """#!/usr/bin/env bash
me=$(basename "$PWD")
ls areas | tr '\\n' ' ' >>../tested-$me; echo >>../tested-$me
# The first run is by itself, before it is in line, and has a signal of its own.
go=$HOLD/go-$me; [ "$(wc -l <../tested-$me)" -gt 1 ] || go=$HOLD/alone-$me
while [ -n "$HOLD" ] && [ -d "$HOLD" ] && [ ! -e "$go" ]; do sleep 0.2; done
if grep -rqs broken areas; then echo "Failed: rust"; exit 1; fi
if [ -e areas/x ] && [ -e areas/y ]; then echo "Failed: e2e"; exit 1; fi
if ! sort -c list; then echo "Failed: rust"; exit 1; fi
if [ "$(ls areas | sort)" != "$(cat docs/reference/index)" ]; then echo "Failed: web"; exit 1; fi
"""


class Practice:
    def __init__(self):
        self.dir = Path(tempfile.mkdtemp(prefix="landing-"))
        self.running = {}
        (self.dir / "bin").mkdir()
        for name, text in {"gh": GH.replace("@W", str(self.dir)), "cargo": CARGO}.items():
            (self.dir / "bin" / name).write_text(text)
            (self.dir / "bin" / name).chmod(0o755)
        who = {f"GIT_{a}_{b}": "practice@example.com" for a in ("AUTHOR", "COMMITTER") for b in ("NAME", "EMAIL")}
        self.env = os.environ | who | {
            "PATH": f"{self.dir}/bin:{os.environ['PATH']}", "LAND_LOOK": "0.3", "LAND_ASK": "1.2", "LAND_SETTLE": "6",
            "LAND_FORGOTTEN": "20"}
        (self.dir / "up").mkdir()
        self.git(self.dir, "init", "-q", "--bare", "-b", "main", "up/origin.git")
        self.git(self.dir, "clone", "-q", "up/origin.git", "seed")
        seed = self.dir / "seed"
        (seed / "scripts").mkdir()
        for name in ("land.sh", "land.py"):
            shutil.copy(HERE / name, seed / "scripts" / name)
        (seed / "scripts/env.sh").write_text(":\n")
        (seed / "scripts/check.sh").write_text(CHECK)
        (seed / "scripts/check.sh").chmod(0o755)
        self.commit(seed, {
            "areas/base": "", "shared": "1\n2\n3\n", "list": "a\nz\n", ".gitattributes": "list merge=union\n"}, "HEAD:main")
        (self.dir / "pulls.json").write_text("[]")

    def git(self, where, *args):
        return subprocess.run(["git", *args], cwd=where, env=self.env, check=True, text=True, capture_output=True).stdout.strip()

    def commit(self, where, files, to):
        for name, text in files.items():
            (where / name).parent.mkdir(parents=True, exist_ok=True)
            (where / name).write_text(text)
        subprocess.run(["cargo", "xtask", "generate"], cwd=where, env=self.env, check=True)
        self.git(where, "add", "-A")
        self.git(where, "commit", "-q", "-m", "direct")
        self.git(where, "push", "-q", "origin", to)

    def pulls(self):
        return json.loads((self.dir / "pulls.json").read_text())

    def pull(self, number, files, hold=False, here="1"):
        """Opens a pull request and starts landing it. Returns once it is in line, or has ended. Its
        test in line is held on request. For the first in line main moves, so that it has one."""
        first = not self.running
        where = self.dir / str(number)
        self.git(self.dir, "clone", "-q", "up/origin.git", str(number))
        self.git(where, "checkout", "-q", "-b", f"branch-{number}")
        self.commit(where, files, "HEAD")
        subprocess.run([sys.executable, "-c", (
            "import fcntl, json, os; l = open('lock', 'w'); fcntl.flock(l, fcntl.LOCK_EX); p = json.load(open('pulls.json'));"
            f"p.append(dict(number={number}, ref='branch-{number}', body='About {number}', open=True));"
            "json.dump(p, open('pulls.new', 'w')); os.replace('pulls.new', 'pulls.json')")], cwd=self.dir, check=True)
        self.running[number] = subprocess.Popen(
            ["scripts/land.sh", str(number)], cwd=where, env=self.env | {"HOLD": str(self.dir) if hold else "", "LAND_HERE": here},
            stdout=open(self.dir / f"log-{number}", "w"), stderr=subprocess.STDOUT)
        if hold:
            self.until(lambda: self.tested(number))
            if first:
                self.commit(self.dir / "seed", {"areas/moved": ""}, "HEAD:main")
            (self.dir / f"alone-{number}").touch()
        self.until(lambda: "In line behind" in self.log(number) or self.running[number].poll() is not None)
        time.sleep(1.1)  # places in line are told apart by the second

    def go(self, *numbers):
        for number in numbers:
            (self.dir / f"go-{number}").touch()

    def log(self, number):
        return (self.dir / f"log-{number}").read_text()

    def tested(self, number):
        file = self.dir / f"tested-{number}"
        return [set(line.split()) - {"base"} for line in file.read_text().splitlines()] if file.exists() else []

    def until(self, true, limit=300):
        end = time.time() + limit
        while not true():
            assert time.time() < end, "\n".join(f"{n}:\n{self.log(n)}" for n in self.running)
            time.sleep(0.1)

    def outcome(self):
        """What is on main, in order, once everything has ended. Every checkout is as it was."""
        for number, process in self.running.items():
            self.until(lambda: process.poll() is not None)
            where = self.dir / str(number)
            if process.returncode != -signal.SIGKILL:
                assert self.git(where, "branch", "--show-current") == f"branch-{number}"
                assert self.git(where, "status", "--porcelain") == ""
                assert "<!-- landing" not in next(p["body"] for p in self.pulls() if p["number"] == number)
        return self.git(self.dir / "up/origin.git", "log", "--format=%s", "--reverse", "main").split("\n")[1:]


def a_group_lands_after_one_test_together(p):
    for n in (1, 2, 3):
        p.pull(n, {f"areas/a{n}": ""}, hold=True)
    p.go(1, 2, 3)
    assert p.outcome() == ["direct", "1", "2", "3"]
    assert p.tested(3) == [{"moved", "a3"}, {"moved", "a1", "a2", "a3"}], p.tested(3)


def lines_added_to_a_list_go_together(p):
    p.pull(1, {"list": "a\nn\nz\n"}, hold=True)
    p.pull(2, {"list": "a\nm\nz\n"}, hold=True)
    p.go(1, 2)
    assert p.outcome() == ["direct", "1", "2"]
    assert len(p.tested(2)) == 2, p.log(2)
    assert p.git(p.dir / "up/origin.git", "show", "main:list").split() == ["a", "m", "n", "z"]


def one_that_fails_by_itself_never_joins(p):
    p.pull(1, {"areas/a1": ""}, hold=True)
    p.pull(2, {"areas/a2": "broken"})
    assert p.running[2].returncode == 1 and "In line" not in p.log(2)
    p.pull(3, {"areas/a3": ""})
    p.go(1)
    assert p.outcome() == ["direct", "1", "3"]
    assert p.tested(3) == [{"moved", "a3"}, {"moved", "a1", "a3"}], p.tested(3)


def the_one_that_does_not_go_together_steps_aside(p):
    """2 clashes with 1. While 1 is still tested, 3 finds its place behind 1, and 2 starts over later."""
    p.pull(0, {"areas/a0": ""}, hold=True)
    p.pull(1, {"areas/x": ""})
    p.pull(2, {"areas/y": ""})
    p.pull(3, {"areas/a3": ""})
    p.until(lambda: "Stepping aside" in p.log(2))
    p.until(lambda: "Every check passed" in p.log(3))
    p.go(0)
    assert p.outcome() == ["direct", "0", "1", "3"]
    assert "not together with #0, #1" in p.log(2) and "Fix them and run this again." in p.log(2)
    assert p.running[2].returncode == 1


def one_that_steps_aside_lands_when_the_other_leaves(p):
    p.pull(0, {"areas/a0": ""}, hold=True)
    p.pull(1, {"areas/x": ""})
    p.pull(2, {"areas/y": ""})
    p.until(lambda: "Stepping aside" in p.log(2))
    p.running[1].terminate()
    p.go(0)
    assert p.outcome() == ["direct", "0", "2"]


def a_conflict_stops_only_the_later_one(p):
    p.pull(1, {"shared": "1\nA\n3\n"}, hold=True)
    p.pull(2, {"shared": "1\nB\n3\n"})
    p.pull(3, {"areas/a3": ""})
    p.until(lambda: "conflicts with something ahead" in p.log(2))
    p.go(1)
    assert p.outcome() == ["direct", "1", "3"]
    assert "conflicts with main" in p.log(2)


def a_conflict_with_main_is_told_at_once(p):
    p.pull(1, {"areas/a1": ""}, hold=True)
    p.pull(2, {"shared": "1\nB\n3\n"}, hold=True)
    p.commit(p.dir / "seed", {"shared": "1\nA\n3\n"}, "HEAD:main")
    p.until(lambda: p.running[2].poll() is not None)
    assert p.running[1].poll() is None and "conflicts with main" in p.log(2)
    p.go(1)
    assert p.outcome() == ["direct", "direct", "1"]


def the_line_moves_on_when_scripts_die_and_main_moves(p):
    p.pull(1, {"areas/a1": ""}, hold=True)
    p.pull(2, {"areas/a2": ""}, hold=True)
    p.pull(3, {"areas/a3": ""})
    p.running[1].terminate()
    p.running[2].kill()
    p.commit(p.dir / "seed", {"areas/direct": ""}, "HEAD:main")
    assert p.outcome() == ["direct", "direct", "3"]
    assert p.tested(3)[-1] == {"moved", "direct", "a3"}, p.tested(3)


def github_lands_it_unless_it_changes_workflows(p):
    p.pull(1, {"areas/a1": ""}, here="")
    assert p.running[1].returncode == 0 and "Labelled" in p.log(1), p.log(1)
    assert (p.dir / "asked").read_text().split("\n")[:2] == ["POST issues/1/labels", "POST actions/workflows/land.yml/dispatches"]
    p.pull(2, {".github/workflows/x.yml": ""}, here="")
    assert p.outcome() == ["2"]
    assert p.tested(1) == []


def main():
    tests = [github_lands_it_unless_it_changes_workflows,
             a_group_lands_after_one_test_together, one_that_fails_by_itself_never_joins,
             lines_added_to_a_list_go_together,
             the_one_that_does_not_go_together_steps_aside, one_that_steps_aside_lands_when_the_other_leaves,
             a_conflict_stops_only_the_later_one, a_conflict_with_main_is_told_at_once,
             the_line_moves_on_when_scripts_die_and_main_moves]

    def one(test):
        practice = Practice()
        try:
            test(practice)
            return f"PASS  {test.__name__}", True
        except Exception as e:  # so that the others still report
            logs = "\n".join(f"-- {n}\n{practice.log(n)}" for n in practice.running)
            return f"FAIL  {test.__name__}: {type(e).__name__} {e}\n{logs}", False
        finally:
            for process in practice.running.values():
                if process.poll() is None:
                    process.terminate()
                    process.wait()
            shutil.rmtree(practice.dir, ignore_errors=True)

    with ThreadPoolExecutor(len(tests)) as pool:
        results = list(pool.map(one, tests))
    print("\n".join(text for text, _ in results))
    sys.exit(not all(good for _, good in results))


if __name__ == "__main__":
    main()
