"""Merges a pull request from the machine it runs on: scripts/land.sh NUMBER [CHECKS].

It brings main in, runs the checks for what the pull request touches, or the ones named, pushes, and
merges. When main moves meanwhile it is brought in again, but not checked again. So two changes that
do not go together can break main. That is accepted, to keep everyone moving: all checks run on main
again and again, and what they find is fixed there.
"""

import json
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path.cwd()  # land.sh runs a copy of this file, from the top of the repository
# What tools write. A conflict here is settled by writing them again.
MADE = ["Cargo.lock", "docs/reference", "web/src/api/ops.gen.ts", "web/package-lock.json"]
# Which files each check is for. e2e takes long, so it only runs when named.
TOUCHED = {
    "rust": r"crates/|Cargo|rust-toolchain|clippy",
    "web": r"web/|crates/|docs/reference",
    "evidence": r"proof/|scripts/|docs/(?!reference)|crates/xtask|PRODUCT.md",
    "kani": r"crates/rules/",
    "spec": r"spec/|PRODUCT.md|crates/rules/",
    "runner": r"crates/runner/",
    "postgres": r"crates/store-pg/",
}


def run(*cmd, ok=False):
    done = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True)
    if done.returncode and not ok:
        sys.exit(f"{' '.join(cmd[:4])} failed:\n{done.stdout}{done.stderr}")
    return done


def git(*args):
    return run("git", *args).stdout.strip()


def made(file):
    return any(file == m or file.startswith(m + "/") for m in MADE)


def bring_in_main():
    """Merges the newest main, and says which commit that is."""
    git("fetch", "-q", "origin", "main")
    main = git("rev-parse", "origin/main")
    if run("git", "merge-base", "--is-ancestor", main, "HEAD", ok=True).returncode == 0:
        return main
    if run("git", "merge", "-q", "--no-edit", main, ok=True).returncode:
        left = git("diff", "--name-only", "--diff-filter=U").splitlines()
        if not left or not all(map(made, left)):
            run("git", "merge", "--abort", ok=True)
            sys.exit(f"Your branch conflicts with main in {', '.join(f for f in left if not made(f))}. "
                     "Run git merge origin/main, resolve it, and run this again.")
        for f in left:
            if run("git", "checkout", "--theirs", "--", f, ok=True).returncode:
                git("rm", "-q", "--", f)
            else:
                git("add", "--", f)
        git("commit", "-q", "--no-edit")
    # Lists where both lines were kept, see .gitattributes, may be out of order.
    run("cargo", "fmt", "--all", ok=True)
    run("npm", "--prefix", "web", "install", "--package-lock-only", "--ignore-scripts", ok=True)
    generate = run("cargo", "xtask", "generate", ok=True)
    if generate.returncode:
        sys.exit(f"Together with main, cargo xtask generate fails. Fix it, commit, and run this again.\n{generate.stdout}{generate.stderr}")
    if git("status", "--porcelain"):
        git("add", "-A")
        git("commit", "-q", "-m", "Generate again")
    return main


def main():
    if len(sys.argv) < 2 or not sys.argv[1].isdigit():
        sys.exit("Usage: scripts/land.sh PULL_REQUEST_NUMBER [CHECKS]")
    url = git("remote", "get-url", "origin")
    repo = "/".join(re.split(r"[:/]", re.sub(r"(\.git)?/?$", "", url))[-2:])
    address = f"repos/{repo}/pulls/{sys.argv[1]}"

    def pull():
        return json.loads(run("gh", "api", address).stdout)

    branch = git("branch", "--show-current")
    if not branch or pull()["head"]["ref"] != branch:
        sys.exit(f"Pull request {sys.argv[1]} is not for the branch that is checked out here.")
    if git("status", "--porcelain"):
        sys.exit("Commit your changes first.")

    bring_in_main()
    files = git("diff", "--name-only", "origin/main...HEAD").splitlines()
    checks = sys.argv[2:] or [c for c, what in TOUCHED.items() if any(re.match(what, f) for f in files)]
    if checks == ["none"]:  # for when you just ran what is needed yourself
        checks = []
    print("Checking:", " ".join(checks) or "nothing", flush=True)
    if checks and subprocess.run(["scripts/check.sh", *checks], cwd=ROOT).returncode:
        sys.exit("Not merged. Fix this and run it again. If main itself is broken there, name only the other checks.")

    for _ in range(10):
        bring_in_main()
        git("push", "-q", "origin", f"HEAD:refs/heads/{branch}")
        head = git("rev-parse", "HEAD")
        # GitHub needs a moment after a push to work out whether it can merge.
        for _ in range(30):
            now = pull()
            if now["head"]["sha"] == head and now["mergeable"] is not None:
                break
            time.sleep(2)
        merged = run("gh", "api", "-X", "PUT", f"{address}/merge", "-f", "merge_method=squash", "-f", f"sha={head}", ok=True)
        if merged.returncode == 0:
            print("Merged.")
            return
    sys.exit(f"GitHub does not merge it: {merged.stdout}{merged.stderr}")


if __name__ == "__main__":
    main()
