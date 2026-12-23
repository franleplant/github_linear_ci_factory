"""Lands pull requests with line.py in a practice repository, with a stand-in for GitHub.

Run it as python3 scripts/line_test.py. The practice checks fail when any area says "broken", or when
x and y are both there. What this does not cover is .github/workflows/land.yml itself.
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
work = Path(tempfile.mkdtemp(prefix="line-"))
os.environ |= {f"GIT_{a}_{b}": "practice@example.com" for a in ("AUTHOR", "COMMITTER") for b in ("NAME", "EMAIL")}
os.environ |= {"GITHUB_REPOSITORY": "o/r", "GITHUB_OUTPUT": str(work / "output"), "PATH": f"{work}/bin:{os.environ['PATH']}"}


def sh(*args, at=None):
    return subprocess.run(args, cwd=at or work / "runner", check=True, text=True, capture_output=True).stdout.strip()


(work / "bin").mkdir()
(work / "bin/cargo").write_text("""#!/usr/bin/env bash
if [ "$1 $2" = "xtask generate" ]; then
  if [ -e areas/name1 ] && [ -e areas/name2 ]; then echo "Two have the same name."; exit 1; fi
  mkdir -p docs/reference; ls areas | sort >docs/reference/index
fi
""")
(work / "bin/cargo").chmod(0o755)
sh("git", "init", "-q", "--bare", "-b", "main", "origin.git", at=work)
sh("git", "clone", "-q", "origin.git", "runner", at=work)
sh("git", "clone", "-q", "origin.git", "author", at=work)
os.chdir(work / "runner")
sys.path.insert(0, str(HERE))
import line  # noqa: E402, because it works on the directory it starts in


class Hub:
    """What line.py asks of GitHub, and what it told it."""

    def __init__(self):
        self.pulls, self.told, self.waiting, self.asked, self.red, self.running = {}, {}, [], [], set(), set()

    def open(self, number, files, labels=("land",), fork=False, red=False, base="origin/main"):
        author = work / "author"
        sh("git", "fetch", "-q", "origin", at=author)
        sh("git", "checkout", "-q", "-B", f"b{number}", base, at=author)
        write(author, files)
        sh("git", "push", "-q", "-f", "origin", f"b{number}", at=author)
        sha = sh("git", "rev-parse", "HEAD", at=author)
        if red:
            self.red.add(sha)
        self.pulls[number] = {"number": number, "title": f"Add {number}", "draft": False, "labels": [{"name": x} for x in labels],
                              "head": {"sha": sha, "repo": {"full_name": "someone/r" if fork else "o/r"}}}

    def labels(self, number):
        return {x["name"] for x in self.pulls[number]["labels"]}

    def api(self, path, *args):
        new = args[-1].split("=", 1)[1] if "-f" in args else None
        if path.startswith("pulls?"):
            merged = sh("git", "rev-list", "main", at=work / "origin.git").split()
            return [p for p in self.pulls.values() if p["head"]["sha"] not in merged]
        if m := re.fullmatch(r"pulls/(\d+)", path):
            return self.pulls[int(m[1])]
        if m := re.match(r"commits/(\w+)/check-runs", path):
            return {"check_runs": [{"id": 1, "app": {"slug": "github-actions"}, "conclusion": "failure" if m[1] in self.red else None if m[1] in self.running else "success"}]}
        if path == "check-runs":
            said = dict(x.split("=", 1) for x in args if "=" in x)
            number = next(n for n, p in self.pulls.items() if p["head"]["sha"] == said["head_sha"])
            self.told[number] = said["output[summary]"]
            assert (said["name"], said["conclusion"]) == ("landing", "failure")
            return None
        if "/runs?" in path:
            return {"workflow_runs": [{"id": n} for n in self.waiting] if "status=pending" in path else []}
        if path.startswith("actions/"):
            self.asked.append(path.split("/")[2])
            return None
        number, what = re.match(r"issues/(\d+)/(.+)", path).groups()
        pull = self.pulls[int(number)]
        assert what != "comments", "A comment sends an email."
        if new:
            pull["labels"].append({"name": new})
        elif "DELETE" in args:
            pull["labels"] = [x for x in pull["labels"] if x["name"] != what.split("/")[1]]
        else:
            return pull["labels"]


def write(where, files):
    for name, text in files.items():
        (where / name).parent.mkdir(parents=True, exist_ok=True)
        (where / name).write_text(text)
    sh("cargo", "xtask", "generate", at=where)
    sh("git", "add", "-A", at=where)
    sh("git", "commit", "-q", "-m", "work", at=where)


def on_main(path="areas"):
    return sh("git", "ls-tree", "-r", "--name-only", "main", path, at=work / "origin.git").split()


def turn(hub, meanwhile=None, bad=None):
    """One run of the workflow. Returns who was tested together. bad replaces what the parts say."""
    line.api = hub.api
    sh("git", "fetch", "-q", "origin")
    sh("git", "checkout", "-q", "--detach", "origin/main")
    (work / "output").write_text("")
    line.pick()
    out = dict(x.split("=", 1) for x in (work / "output").read_text().splitlines())
    if out["numbers"]:
        tested = sh("git", "ls-tree", "-r", "--name-only", out["top"], "areas").split()
        content = "".join(sh("git", "show", f"{out['top']}:{f}") for f in tested)
        good = "broken" not in content and not {"areas/x", "areas/y"} <= set(tested)
        index = sh("git", "show", f"{out['top']}:docs/reference/index").split()
        if {"areas/name1", "areas/name2"} <= set(tested):
            good = False
        else:
            assert index == sorted(Path(f).name for f in tested), index
    else:
        good = None
    if meanwhile:
        meanwhile()
    if out["numbers"] or out["conflicts"]:
        os.environ |= {"NUMBERS": out["numbers"], "CONFLICTS": out["conflicts"], "MAIN": out["main"], "TOP": out["top"],
                       "PARTS": bad or {True: "passed passed passed passed", False: "passed passed  passed", None: "   "}[good],
                       "CANCELLED": "false", "LINK": "https://example.com/run"}
        line.finish()
    Path("landing.bundle").unlink(missing_ok=True)
    return [int(n) for n in out["numbers"].split()]


def those_ready_land_in_one_step(hub):
    hub.open(1, {"areas/a1": ""})
    hub.open(2, {"areas/a2": ""})
    hub.open(3, {"areas/a3": ""}, labels=())
    hub.open(4, {"areas/a4": ""}, fork=True)
    hub.open(5, {"areas/a5": ""}, red=True)
    hub.open(6, {".github/workflows/x.yml": ""})
    assert turn(hub) == [1, 2]
    assert on_main() == ["areas/a1", "areas/a2", "areas/base"]
    log = sh("git", "log", "--first-parent", "--format=%s", "main", at=work / "origin.git").splitlines()
    assert log[:2] == ["Add 2 (#2)", "Add 1 (#1)"], log
    assert hub.asked == ["check.yml", "land.yml"]
    assert turn(hub) == []


def the_one_at_fault_is_found_and_the_others_land(hub):
    for n in range(11, 16):
        hub.open(n, {f"areas/b{n}": "broken" if n == 14 else ""})
    turns = [turn(hub) for _ in range(6)]
    assert turns == [[11, 12, 13, 14, 15], [11, 12], [13, 14, 15], [13], [14, 15], [14]], turns
    assert "fail on main with only this pull request" in hub.told[14] and not hub.labels(14)
    assert turn(hub) == [15]
    assert "areas/b14" not in on_main() and "areas/b15" in on_main()


def two_that_clash_land_one(hub):
    hub.open(21, {"areas/x": ""})
    hub.open(22, {"areas/y": ""})
    assert [turn(hub) for _ in range(3)] == [[21, 22], [21], [22]]
    assert list(hub.told) == [22] and "areas/x" in on_main() and "areas/y" not in on_main()

    def solve():
        hub.open(23, {"areas/z": ""})

    hub.open(23, {"areas/y": ""})
    assert turn(hub, solve) == [23] and 23 not in hub.told
    assert turn(hub) == [23] and "areas/z" in on_main()


def a_conflict_waits_for_the_one_before_and_is_told_later(hub):
    hub.open(31, {"shared": "A\n"})
    hub.open(32, {"shared": "B\n"})
    assert turn(hub) == [31] and not hub.told


    def solve():
        hub.open(33, {"shared": "A\nC\n"})

    hub.open(33, {"shared": "C\n"}, base="origin/main~1")
    assert turn(hub, solve) == [] and "conflicts with main" in hub.told[32] and hub.labels(32) == {"land-first"}
    assert 33 not in hub.told and turn(hub) == [33]


def who_lost_to_a_conflict_goes_before_those_it_conflicts_with(hub):
    hub.open(51, {"other": "A\n"})
    hub.open(52, {"areas/d1": ""})
    hub.open(53, {"other": "B\n"}, labels=("land", "land-first"))
    sha = hub.pulls[53]["head"]["sha"]
    hub.running.add(sha)
    assert turn(hub) == [52] and not hub.told
    hub.running.clear()
    assert turn(hub) == [53] and turn(hub) == [] and 51 in hub.told
    # It does not hold up another that lost.
    hub.open(56, {"third": "A\n"}, labels=("land", "land-first"))
    hub.open(57, {"third": "B\n"}, labels=("land", "land-first"))
    hub.running.add(hub.pulls[57]["head"]["sha"])
    assert turn(hub) == [56]
    hub.running.clear()
    assert turn(hub) == [] and hub.pulls.pop(57)
    # One whose checks fail holds up nobody.
    hub.open(54, {"other": "C\n"})
    hub.open(55, {"other": "D\n"}, labels=("land", "land-first"), red=True)
    assert turn(hub) == [54]


def what_can_not_be_generated_is_told_at_once(hub):
    hub.open(61, {"areas/name1": ""})
    hub.open(62, {"areas/name2": ""})
    assert [turn(hub) for _ in range(3)] == [[61, 62], [61], []]
    assert "`cargo xtask generate` fails" in hub.told[62] and hub.labels(62) == {"land-first"}


def nothing_lands_when_main_moved_meanwhile(hub):
    hub.open(41, {"areas/c1": ""})

    def move():
        sh("git", "checkout", "-q", "--detach", "origin/main", at=work / "author")
        write(work / "author", {"areas/direct": ""})
        sh("git", "push", "-q", "origin", "HEAD:main", at=work / "author")

    assert turn(hub, move) == [41]
    assert "areas/direct" in on_main() and "areas/c1" not in on_main()
    assert turn(hub) == [41] and "areas/c1" in on_main()


def it_only_lands_when_every_part_said_that_it_passed(hub):
    before = on_main()
    for n, bad in enumerate(("   ", " passed passed passed", "passed passed passed ", "passed passed passed failed", "passed passed passed", "success"), 71):
        hub.open(n, {f"areas/e{n}": ""})
        assert turn(hub, bad=bad) == [n] and n in hub.told and on_main() == before, bad
    hub.open(79, {"areas/e79": ""})
    assert turn(hub) == [79] and "areas/e79" in on_main()


def of_those_that_wait_only_the_last_works(hub):
    line.api = hub.api
    os.environ["GITHUB_RUN_ID"] = "5"
    for hub.waiting, go in (([], "yes"), ([4], "yes"), ([4, 6], "")):
        (work / "output").write_text("")
        line.newest()
        assert (work / "output").read_text() == f"go={go}\n"


write(work / "author", {"areas/base": "", "shared": "1\n"})
sh("git", "push", "-q", "origin", "HEAD:main", at=work / "author")
sh("git", "fetch", "-q", "origin", at=work / "author")
for test in (those_ready_land_in_one_step, the_one_at_fault_is_found_and_the_others_land, two_that_clash_land_one,
             a_conflict_waits_for_the_one_before_and_is_told_later,
             who_lost_to_a_conflict_goes_before_those_it_conflicts_with,
             what_can_not_be_generated_is_told_at_once, nothing_lands_when_main_moved_meanwhile,
             it_only_lands_when_every_part_said_that_it_passed, of_those_that_wait_only_the_last_works):
    sh("git", "fetch", "-q", "origin", at=work / "author")
    test(Hub())
    print("PASS ", test.__name__)
