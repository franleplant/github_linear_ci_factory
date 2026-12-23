"""Merges pull requests with land.py in a practice repository, with a stand-in for GitHub.

Run it as python3 scripts/land_test.py. What this does not cover is GitHub itself.
"""

import os
import shutil
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
work = Path(tempfile.mkdtemp(prefix="landing-"))
up = work / "up/origin.git"
STAND_INS = {
    "gh": f'''#!/usr/bin/env python3
import json, os, subprocess, sys
def git(*c):
    return subprocess.run(["git", "-C", "{up}", *c], text=True, capture_output=True, check=True).stdout.strip()
head = git("rev-parse", "mine")
if sys.argv[-1].startswith("sha="):
    late = "{work}/late"
    if os.path.exists(late):  # main moves just before the merge
        git("update-ref", "refs/heads/main", open(late).read())
        os.remove(late)
        sys.exit("it conflicts")
    assert sys.argv[-1] == "sha=" + head
    tree = git("merge-tree", "--write-tree", "main", head).split()[0]
    git("update-ref", "refs/heads/main", git("commit-tree", tree, "-p", "main", "-m", "1"))
print(json.dumps({{"mergeable": True, "head": {{"ref": "mine", "sha": head}}}}))
''',
    "cargo": '#!/usr/bin/env bash\nif [ "$1" = xtask ]; then mkdir -p docs/reference; ls areas | sort >docs/reference/index; fi\n',
    "npm": "#!/usr/bin/env bash\n",
}
(work / "bin").mkdir()
for name, text in STAND_INS.items():
    (work / "bin" / name).write_text(text)
    (work / "bin" / name).chmod(0o755)
env = os.environ | {f"GIT_{a}_{b}": "practice@example.com" for a in ("AUTHOR", "COMMITTER") for b in ("NAME", "EMAIL")}
env["PATH"] = f"{work}/bin:{env['PATH']}"
here, other = work / "here", work / "other"


def git(where, *args):
    return subprocess.run(["git", *args], cwd=where, env=env, check=True, text=True, capture_output=True).stdout.strip()


def commit(where, files):
    for name, text in files.items():
        (where / name).parent.mkdir(parents=True, exist_ok=True)
        (where / name).write_text(text)
    subprocess.run(["cargo", "xtask", "generate"], cwd=where, env=env, check=True)
    git(where, "add", "-A")
    git(where, "commit", "-q", "-m", "work")


def others(files, push=True):
    """Someone else changes main."""
    git(other, "fetch", "-q")
    git(other, "checkout", "-q", "--detach", "origin/main")
    commit(other, files)
    git(other, "push", "-q", "origin", "HEAD:main" if push else "HEAD:refs/heads/late")
    return git(other, "rev-parse", "HEAD")


def land(files, *checks):
    """What land.sh says about a branch with these files, made from main as this copy last saw it."""
    git(here, "checkout", "-q", "-B", "mine", "origin/main")
    commit(here, files)
    git(here, "push", "-q", "-f", "origin", "mine")
    done = subprocess.run(["scripts/land.sh", "1", *checks], cwd=here, env=env, text=True, capture_output=True)
    return done.stdout + done.stderr


def on_main():
    return git(up, "ls-tree", "-r", "--name-only", "main", "areas").replace("areas/", "").split()


(work / "up").mkdir()
git(work, "init", "-q", "--bare", "-b", "main", str(up))
git(work, "clone", "-q", str(up), "other")
(other / "scripts").mkdir()
for name in ("land.sh", "land.py"):
    shutil.copy(HERE / name, other / "scripts" / name)
(other / "scripts/env.sh").write_text(":\n")
(other / "scripts/check.sh").write_text('#!/usr/bin/env bash\necho "ran $*"\n! grep -rqs broken areas\n')
(other / "scripts/check.sh").chmod(0o755)
commit(other, {"areas/base": "", "shared": "1\n"})
git(other, "push", "-q", "origin", "HEAD:main")
git(work, "clone", "-q", str(up), "here")

others({"areas/b": ""})
said = land({"areas/a": "", "crates/runner/x": ""})
assert "ran rust web runner\n" in said and said.endswith("Merged.\n"), said
assert on_main() == ["a", "b", "base"]
assert git(up, "show", "main:docs/reference/index").split() == ["a", "b", "base"], "what tools write is written again"
print("PASS  merges with main, checks what was touched, and settles what tools write")

said = land({"areas/c": "broken"}, "evidence")
assert "ran evidence\n" in said and "Not merged." in said and "c" not in on_main(), said
print("PASS  a failing check does not merge")

git(here, "fetch", "-q")
others({"shared": "2\n"})
said = land({"shared": "3\n"})
assert "conflicts with main in shared" in said and not git(here, "status", "--porcelain"), said
print("PASS  a conflict is told, and leaves the branch as it was")

git(here, "fetch", "-q")
(work / "late").write_text(others({"areas/d": ""}, push=False))
said = land({"areas/e": ""})
assert said.count("ran ") <= 1 and said.endswith("Merged.\n") and {"d", "e"} <= set(on_main()), said
assert "ran " not in land({"areas/f": "", "crates/x": ""}, "none") and "f" in on_main()
print("PASS  main moving meanwhile is brought in without checking again")
