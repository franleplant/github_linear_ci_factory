"""Lands a pull request. Run it as scripts/land.sh NUMBER.

The rule is the one Plumbline's own merge queue keeps: main only moves to contents that were tested
exactly as they land.

Pull requests wait in a line. Each one is tested on its author's machine on top of main and of
everything ahead of it, all at the same time. When those ahead land as expected, the contents that
were tested are the contents that land, and it goes straight in. When something ahead drops out, or
main moves in another way, whoever is behind tests again without it.

A test that fails while others are ahead does not say who is at fault. So the failed checks run
again on main and this pull request alone. If they fail, it drops out. If they pass, it keeps its
place until something ahead lands or leaves, and is tested again then. First in line, there is
nobody else to blame.

The line is a hidden last line in the description of each open pull request. It says since when it
waits and when it was last seen. One not seen for five minutes has lost its place. The line only
decides who goes when: the rule at the top is checked at the end without trusting it.
"""

import hashlib
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# What tools write. A conflict here is settled by writing them again.
MADE = ["Cargo.lock", "docs/reference", "web/src/api/ops.gen.ts"]
MARK = re.compile(r"\n?<!-- landing (turn|waiting) since=(\d+) seen=(\d+) -->")
FORGOTTEN = int(os.environ.get("LAND_FORGOTTEN", "300"))
LOOK = float(os.environ.get("LAND_LOOK", "5"))  # seconds between looks at main
ASK = float(os.environ.get("LAND_ASK", "30"))  # and at the line, which counts against GitHub's limit
SEEN = FORGOTTEN * 0.3
SETTLE = float(os.environ.get("LAND_SETTLE", "20"))  # GitHub shows a landing on main and in the list of pull requests at different moments


class Stop(Exception):
    """This pull request leaves the line, for the reason given."""


def run(*cmd, ok=False):
    done = subprocess.run(cmd, cwd=ROOT, text=True, capture_output=True)
    if done.returncode and not ok:
        raise Stop(f"{' '.join(cmd[:4])} failed:\n{done.stdout}{done.stderr}")
    return done


def git(*args):
    return run("git", *args).stdout.strip()


def say(text):
    print(time.strftime("%H:%M:%S"), text, flush=True)


def names(numbers):
    return ", ".join(f"#{n}" for n in numbers) or "nothing"


class GitHub:
    def __init__(self, number):
        url = git("remote", "get-url", "origin")
        self.repo = "/".join(re.split(r"[:/]", re.sub(r"(\.git)?/?$", "", url))[-2:])
        self.number = number
        self.since = None
        self.seen = 0.0

    def api(self, *args, tries=5):
        for n in range(tries):
            done = subprocess.run(["gh", "api", *args], text=True, capture_output=True)
            if done.returncode == 0:
                return json.loads(done.stdout)
            time.sleep(LOOK * n)
        raise Stop(f"GitHub did not answer: {done.stdout}{done.stderr}")

    def pull(self):
        return self.api(f"repos/{self.repo}/pulls/{self.number}")

    def place(self, state):
        """Takes or keeps the place in line. With None, leaves it."""
        body = MARK.sub("", (self.pull()["body"] or "").replace("\r", ""))
        if state:
            self.since = self.since or int(time.time())
            body += f"\n<!-- landing {state} since={self.since} seen={int(time.time())} -->"
        self.api("-X", "PATCH", f"repos/{self.repo}/pulls/{self.number}", "-f", f"body={body}")
        self.seen = time.time()

    def ahead(self):
        """The (number, commit) of every pull request ahead of this one, first in line first."""
        line = []
        for page in range(1, 20):
            pulls = self.api(f"repos/{self.repo}/pulls?state=open&per_page=100&page={page}")
            for p in pulls:
                mark = MARK.search(p["body"] or "")
                if p["number"] == self.number:
                    line.append((not mark or mark[1] != "turn", self.since, p["number"], None))
                elif mark and int(mark[3]) > time.time() - FORGOTTEN:
                    line.append((mark[1] != "turn", int(mark[2]), p["number"], p["head"]["sha"]))
            if len(pulls) < 100:
                break
        line = [(number, sha) for _, _, number, sha in sorted(line, key=lambda p: p[:3])]
        if self.number not in [n for n, _ in line]:
            raise Stop("This pull request is not open any more.")
        return line[: [n for n, _ in line].index(self.number)]

    def merge(self, head):
        # GitHub needs a moment after a push to work out whether it can merge.
        for _ in range(30):
            p = self.pull()
            if p["head"]["sha"] == head and p["mergeable"]:
                break
            time.sleep(2)
        self.api("-X", "PUT", f"repos/{self.repo}/pulls/{self.number}/merge",
                 "-f", "merge_method=squash", "-f", f"sha={head}", tries=1)


def tree(commit):
    return git("rev-parse", f"{commit}^{{tree}}")


def written(commit):
    """A name for everything people wrote in a commit, which leaves out what tools make of it."""
    lines = git("ls-tree", "-r", commit).splitlines()
    kept = [x for x in lines if not any(x.split("\t")[1] == m or x.split("\t")[1].startswith(m + "/") for m in MADE)]
    return hashlib.sha256("\n".join(kept).encode()).hexdigest()


def have(sha):
    if run("git", "cat-file", "-e", f"{sha}^{{commit}}", ok=True).returncode:
        git("fetch", "-q", "origin", sha)


def bring_in(sha):
    """Merges a commit into what is checked out. False, with nothing changed, when it conflicts."""
    have(sha)
    if run("git", "merge", "-q", "--no-edit", sha, ok=True).returncode == 0:
        return True
    left = git("diff", "--name-only", "--diff-filter=U").splitlines()
    if not left or any(not any(f == m or f.startswith(m + "/") for m in MADE) for f in left):
        run("git", "merge", "--abort", ok=True)
        return False
    for f in left:
        if run("git", "checkout", "--theirs", "--", f, ok=True).returncode:
            run("git", "rm", "-q", "--", f, ok=True)
        else:
            git("add", "--", f)
    git("commit", "-q", "--no-edit")
    return True


def make():
    """Writes again what tools write. Committed, because a check is only remembered for committed files."""
    run("cargo", "metadata", "-q", "--format-version", "1", ok=True)
    run("cargo", "xtask", "generate", ok=True)  # if it does not build, the checks say why
    if git("status", "--porcelain"):
        git("add", "-A", "--", *[m for m in MADE if (ROOT / m).exists()])
        git("commit", "-q", "-m", "Generate again")


class Together:
    """Main, the pull requests ahead, and this one, as one set of contents."""

    def __init__(self, main, ahead, mine):
        git("checkout", "-q", "--detach", main)
        self.main, self.ahead, self.left_out = main, [], []
        self.steps = [written(main)]
        for number, sha in ahead:
            if bring_in(sha):
                self.ahead.append((number, sha))
                self.steps.append(written("HEAD"))
            else:
                self.left_out.append((number, sha))
        self.fits = bring_in(mine)
        if self.fits:
            make()
        self.head = git("rev-parse", "HEAD")
        self.tree = tree("HEAD")

    def still_holds(self, main, ahead):
        """Whether main and the line, as they are now, still lead to these contents."""
        ahead = [p for p in ahead if p not in self.left_out]
        landed = len(self.ahead) - len(ahead)
        if landed < 0 or written(main) != self.steps[landed]:
            return False
        for i, ((was, old), (now, new)) in enumerate(zip(self.ahead[landed:], ahead)):
            if was != now:
                return False
            if old != new:  # it is about to land and brought main in
                have(new)
                if written(new) != self.steps[landed + i + 1]:
                    return False
        return True


class Check:
    """scripts/check.sh on what is checked out, in the background."""

    def __init__(self, stages=()):
        self.log = tempfile.NamedTemporaryFile("w+", prefix="land-", suffix=".log", delete=False)
        # Enters the environment again, because what was brought in may pin another one.
        env = {k: v for k, v in os.environ.items() if k != "IN_DEV_ENV"} | {"REUSE": "1"}
        self.process = subprocess.Popen(
            ["scripts/check.sh", *stages], cwd=ROOT, env=env, stdout=self.log, stderr=subprocess.STDOUT, start_new_session=True)

    def result(self):
        """None while it runs, then the names of the checks that failed."""
        if self.process.poll() is None:
            return None
        if self.process.returncode == 0:
            return []
        failed = re.findall(r"^Failed: (.+)$", self.output(), re.M)
        return failed[-1].split() if failed else ["everything"]

    def output(self):
        return Path(self.log.name).read_text(errors="replace")

    def stop(self):
        if self.process.poll() is None:
            os.killpg(self.process.pid, signal.SIGTERM)
            try:
                self.process.wait(30)
            except subprocess.TimeoutExpired:
                os.killpg(self.process.pid, signal.SIGKILL)
                self.process.wait()
        os.unlink(self.log.name)


class Landing:
    def __init__(self, number):
        self.github = GitHub(number)
        self.branch = git("branch", "--show-current")
        if not self.branch or self.github.pull()["head"]["ref"] != self.branch:
            raise Stop(f"Pull request {number} is not for the branch that is checked out here.")
        if git("status", "--porcelain"):
            raise Stop("Commit your changes first.")
        self.mine = git("rev-parse", "HEAD")
        self.check = None
        self.passed = set()  # contents every check passed on

    def drop_check(self):
        if self.check:
            self.check.stop()
            self.check = None

    def main(self):
        git("fetch", "-q", "origin", "main")
        return git("rev-parse", "origin/main")

    def land(self):
        main = self.main()
        if not Together(main, [], self.mine).fits:
            raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
        git("push", "-q", "origin", f"{self.mine}:refs/heads/{self.branch}")
        self.github.place("waiting")

        ahead, asked = self.github.ahead(), time.time()
        while True:
            together = Together(main, ahead, self.mine)
            say(f"In line behind {names(n for n, _ in ahead)}.")
            if together.left_out:
                say(f"Leaving out {names(n for n, _ in together.left_out)}, which conflicts with what is ahead of it.")
            if not together.fits:
                if not ahead or not Together(main, [], self.mine).fits:
                    raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
                say("Your branch conflicts with something ahead. When that lands, merge main and run this again.")
            elif together.tree not in self.passed:
                self.check = Check()
            alone, odd = False, None  # odd: since when main and the line do not fit what is tested
            while True:
                failed = self.check.result() if self.check else None
                if failed == [] and not alone:
                    self.passed.add(together.tree)
                    self.drop_check()
                    say("Every check passed." if not ahead else "Every check passed. Waiting for those ahead to land.")
                elif failed == []:
                    self.drop_check()
                    say("They pass without the ones ahead, so it keeps its place until one of those lands or leaves.")
                elif failed:
                    say(f"Failed: {' '.join(failed)}")
                    if alone or not ahead:
                        print(self.check.output())
                        raise Stop("These checks fail on main with only this pull request. Fix them and run this again.")
                    say("Trying those on main with only this pull request.")
                    if not Together(main, [], self.mine).fits:
                        raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
                    self.drop_check()
                    self.check, alone = Check([] if failed == ["everything"] else failed), True

                if not ahead and together.tree in self.passed and self.finish(main, together):
                    return
                time.sleep(LOOK)
                if time.time() - self.github.seen > SEEN:
                    self.github.place("waiting")
                now = self.main()
                if now != main or odd or time.time() - asked > ASK:
                    line, asked = self.github.ahead(), time.time()
                    if (now, line) == (main, ahead):
                        odd = None
                    else:
                        if alone or not together.fits or not together.still_holds(now, line):
                            odd = odd or time.time()
                            if time.time() - odd < SETTLE:
                                continue
                            break
                        odd = None
                        # What is being tested, or passed, is still what will land.
                        main, ahead = now, line
                        say(f"As expected. Now behind {names(n for n, _ in ahead)}.")
            self.drop_check()
            main, ahead = now, line

    def finish(self, main, together):
        """Lands what passed. False when it has to be looked at again."""
        final = together
        if together.main != main or together.ahead:
            final = Together(main, [], self.mine)
            if not final.fits:
                raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
            if final.tree not in self.passed:
                say("What tools write came out differently on the real main. Checking again.")
                together.__dict__.update(final.__dict__)
                self.check = Check()
                return False
        self.github.place("turn")
        git("checkout", "-q", "-B", self.branch, final.head)
        git("push", "-q", "origin", self.branch)
        if self.main() != main:
            self.mine = final.head
            return False
        self.github.merge(final.head)
        if tree(self.main()) != final.tree:
            raise Stop("main does not have the contents that were tested. Look at it now.")
        say("Landed exactly what was tested.")
        return True

    def leave(self):
        self.drop_check()
        if self.github.since:
            self.github.place(None)
        if git("branch", "--show-current") != self.branch:
            run("git", "merge", "--abort", ok=True)
            git("checkout", "-q", self.branch)


def main():
    if len(sys.argv) != 2 or not sys.argv[1].isdigit():
        sys.exit("Usage: scripts/land.sh PULL_REQUEST_NUMBER")

    def stopped(*_):
        raise Stop("Stopped.")

    for s in (signal.SIGTERM, signal.SIGINT, signal.SIGHUP):
        signal.signal(s, stopped)
    landing = None
    try:
        landing = Landing(int(sys.argv[1]))
        landing.land()
    except Stop as why:
        print(why, file=sys.stderr)
        sys.exit(1)
    finally:
        if landing:
            landing.leave()


if __name__ == "__main__":
    main()
