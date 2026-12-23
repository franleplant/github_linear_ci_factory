"""Holds the workflows to what keeps GitHub from sending emails: no run ends as failed or cancelled.

Run it as python3 scripts/workflows_test.py. What this does not cover: a file GitHub can not read at all
fails at the start and does send one, and so does a run that a person cancels.
"""

import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from line import PARTS  # noqa: E402

for path in sorted((HERE.parent / ".github/workflows").glob("*.y*ml")):
    text = re.sub(r"^\s*#.*\n", "", path.read_text(), flags=re.M)
    head, jobs = text.split("\njobs:\n")
    for name, job in re.findall(r"^  ([\w-]+):\n((?:    .*\n|\n)+)", jobs + "\n", re.M):
        assert "\n    continue-on-error: true\n" in "\n" + job, f"{path.name}: a failure in {name} would fail the run"
    assert "cancel-in-progress" not in text, f"{path.name} would cancel runs"
    assert text.count("concurrency:") == text.count("queue: max"), f"{path.name} would cancel runs that wait"
    assert "pull_request_target" not in head, f"{path.name}: GitHub lets this not even start in a public repository"
    for stages in re.findall(r"^ +stage: \[(.+)\]", jobs, re.M):
        assert len(stages.split(",")) == PARTS, f"{path.name} does not have {PARTS} parts, which line.py counts"
        reported = re.findall(r"needs\.check\.outputs\.part(\d)", jobs)
        assert reported == [str(n) for n in range(PARTS)], f"{path.name} does not look at every part"
        assert all(f"part{n}: ${{{{ steps.passed.outputs.part{n} }}}}" in jobs for n in range(PARTS)), path.name
    assert not re.search(r"needs\.check\.result(?! == 'cancelled')", jobs), f"{path.name}: this does not say whether checks passed"
    print("PASS ", path.name)

# While the newest commit is another, a check stops. Otherwise it runs, and its result counts.
work = Path(tempfile.mkdtemp(prefix="newest-"))


def git(*args):
    return subprocess.run(["git", "-c", "user.name=p", "-c", "user.email=p@example.com", *args], cwd=work, check=True, text=True, capture_output=True).stdout.strip()


def commit():
    git("commit", "-q", "--allow-empty", "-m", "x")
    return git("rev-parse", "HEAD")


def start(sha, *command, branch="b"):
    (work / "env").write_text("")
    env = os.environ | {"BRANCH": branch, "SHA": sha, "URL": str(work), "GITHUB_ENV": str(work / "env"), "LOOK": "1"}
    return subprocess.Popen([HERE / "while_newest.sh", *command], env=env, stdout=subprocess.DEVNULL)


def ended(process):
    return process.wait(20), (work / "env").read_text().strip()


git("init", "-q", "-b", "b")
first = commit()
assert ended(start(first, "true")) == (0, "")
assert ended(start(first, "bash", "-c", "sleep 2; exit 3")) == (3, "")
assert ended(start("", "false", branch="")) == (1, "")
assert ended(start(first, "false", branch="gone")) == (1, "")
running = start(first, "bash", "-c", f"sleep 6; touch {work}/went-on")
time.sleep(1)
second = commit()
assert ended(running) == (0, "OLD=yes")
assert ended(start(first, "touch", str(work / "went-on"))) == (0, "OLD=yes")
time.sleep(6)
assert not (work / "went-on").exists(), "what it ran went on"
assert ended(start(second, "false")) == (1, "")
print("PASS  a check stops when something newer was pushed")
