"""Lands a pull request. Run it as scripts/land.sh NUMBER.

It labels the pull request, and GitHub Actions lands it: see line.py. The rest of this file lands
from the machine it runs on. That is for changes to .github/workflows, which GitHub lets no workflow
land, and for when Actions does not work: LAND_HERE=1 scripts/land.sh NUMBER.

The rule is the one Plumbline's own merge queue keeps: main only moves to contents that were tested
exactly as they land.

A pull request first has to pass every check on main by itself. Then it joins a line. There, each
one is tested on its author's machine on top of main and of everything ahead of it, all at the same
time. When those ahead land as expected, the contents that were tested are the contents that land,
and it goes straight in. When something ahead drops out, or main moves in another way, whoever is
behind tests again without it.

A test that fails while others are ahead does not say who is at fault. Each one shows its result, so
the first in line whose test fails is the one that does not go together with those before it. It
steps aside until they have landed or left, and starts over. Those behind it keep their places and
are tested again without it. The failed checks also run again on main and this pull request alone,
because main may have moved since it passed. If they fail there, it is out.

The line is hidden at the end of the description of each open pull request: since when it waits, when
it was last seen, and its result. One not seen for five minutes has lost its place. The line only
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

ROOT = Path.cwd()  # land.sh runs a copy of this file, from the top of the repository
# What tools write. A conflict here is settled by writing them again.
MADE = ["Cargo.lock", "docs/reference", "web/src/api/ops.gen.ts", "web/package-lock.json"]
MARK = re.compile(r"\n?<!-- landing (turn|waiting) since=(\d+) seen=(\d+) -->")
RESULT = re.compile(r"\n?<!-- landing-test (passed|failed) (\w+) -->")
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
        self.result = None  # of testing this one with those ahead: passed or failed, and what
        self.results = {}  # the same for everyone else in line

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
        body = RESULT.sub("", MARK.sub("", (self.pull()["body"] or "").replace("\r", "")))
        if not state:
            self.since = self.result = None
        if state:
            self.since = self.since or int(time.time())
            body += f"\n<!-- landing {state} since={self.since} seen={int(time.time())} -->"
            if self.result:
                body += f"\n<!-- landing-test {' '.join(self.result)} -->"
        self.api("-X", "PATCH", f"repos/{self.repo}/pulls/{self.number}", "-f", f"body={body}")
        self.seen = time.time()

    def ahead(self):
        """The (number, commit) of every pull request ahead of this one, first in line first. Of
        everyone in line, when this one is not."""
        line, self.results = [], {}
        for page in range(1, 20):
            pulls = self.api(f"repos/{self.repo}/pulls?state=open&per_page=100&page={page}")
            for p in pulls:
                mark = MARK.search(p["body"] or "")
                if p["number"] == self.number:
                    if self.since is None:
                        continue
                    line.append((not mark or mark[1] != "turn", self.since, p["number"], None))
                elif mark and int(mark[3]) > time.time() - FORGOTTEN:
                    line.append((mark[1] != "turn", int(mark[2]), p["number"], p["head"]["sha"]))
                    if result := RESULT.search(p["body"]):
                        self.results[p["number"]] = result.groups()
            if len(pulls) < 100:
                break
        line = [(number, sha) for _, _, number, sha in sorted(line, key=lambda p: p[:3])]
        if self.since is None:
            return line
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
    if not merge(sha):
        return False
    # Lists where both lines were kept, see .gitattributes, may be out of order.
    run("cargo", "fmt", "--all", ok=True)
    if git("status", "--porcelain"):
        git("commit", "-q", "-a", "-m", "Format")
    return True


def merge(sha):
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
    """Writes again what tools write. Committed, because a check is only remembered for committed files.
    Returns what the generator said when it failed. The checks then fail too, with less to go by."""
    run("cargo", "metadata", "-q", "--format-version", "1", ok=True)
    if (ROOT / "web/package.json").exists():
        run("npm", "--prefix", "web", "install", "--package-lock-only", "--ignore-scripts", ok=True)
    generate = run("cargo", "xtask", "generate", ok=True)
    if git("status", "--porcelain"):
        git("add", "-A", "--", *[m for m in MADE if (ROOT / m).exists()])
        git("commit", "-q", "-m", "Generate again")
    return generate.returncode and (generate.stdout + generate.stderr).strip()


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
        self.mine = written("HEAD")  # what the next in line has as the step for this one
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

    def pass_alone(self):
        """Every check on main and this pull request, before anyone else has to build on it."""
        alone = Together(self.main(), [], self.mine)
        if not alone.fits:
            raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
        say("Testing on main by itself.")
        self.check = Check()
        while (failed := self.check.result()) is None:
            time.sleep(LOOK)
        if failed:
            print(self.check.output(), flush=True)
            raise Stop(f"Failed: {' '.join(failed)}. Fix them and run this again.")
        self.drop_check()
        self.passed.add(alone.tree)

    def land(self):
        while True:
            self.pass_alone()
            git("push", "-q", "origin", f"{self.mine}:refs/heads/{self.branch}")
            self.github.place("waiting")
            clashing = self.wait_in_line()
            if not clashing:
                return
            say(f"It passes alone but not together with {names(clashing)}, which did pass without it. "
                "Stepping aside until those have landed or left.")
            self.drop_check()
            self.github.place(None)
            while {n for n, _ in self.github.ahead()} & set(clashing):
                time.sleep(ASK)

    def at_fault(self, together):
        """Whether the clash is between this pull request and those ahead. None while not known."""
        for (number, _), step in zip(together.ahead, together.steps[1:]):
            if self.github.results.get(number) == ("failed", step):
                return False
        if self.github.results.get(together.ahead[-1][0]) == ("passed", together.steps[-1]):
            return True
        return None

    def wait_in_line(self):
        """Returns when this has landed, or with the ones ahead that it does not go together with."""
        main = self.main()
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
            alone, clash, odd = False, "", None  # odd: since when main and the line do not fit what is tested
            if self.github.result:
                self.github.result = None
                self.github.place("waiting")
            while True:
                failed = self.check.result() if self.check else None
                if failed == [] and not alone:
                    self.passed.add(together.tree)
                    self.drop_check()
                    self.show("passed", together)
                    say("Every check passed." if not ahead else "Every check passed. Waiting for those ahead to land.")
                elif failed == []:
                    self.drop_check()
                    say("They pass without the ones ahead. Waiting to see whose test fails first.")
                elif failed:
                    say(f"Failed: {' '.join(failed)}")
                    if alone or all(p in together.left_out for p in ahead):
                        print(self.check.output(), flush=True)
                        raise Stop("These checks fail on main with only this pull request. Fix them and run this again.")
                    clash = self.check.output()
                    self.drop_check()
                    self.show("failed", together)
                    say("Trying those on main with only this pull request.")
                    if not Together(main, [], self.mine).fits:
                        raise Stop("Your branch conflicts with main. Merge main, resolve it, and run this again.")
                    self.check, alone = Check([] if failed == ["everything"] else failed), True

                if clash and self.at_fault(together):
                    print(clash, flush=True)
                    return [n for n, _ in together.ahead]
                if not ahead and together.tree in self.passed and self.finish(main, together):
                    return []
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

    def show(self, result, together):
        """Tells those behind how the test of everything up to and with this one ended."""
        if together.ahead:
            self.github.result = (result, together.mine)
            self.github.place("waiting")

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

    def hand_over(self):
        """Leaves the landing to GitHub Actions. False when it has to happen here."""
        main = self.main()
        if os.environ.get("LAND_HERE") or git("diff", "--name-only", f"{main}...HEAD", "--", ".github/workflows"):
            return False
        git("push", "-q", "origin", f"HEAD:refs/heads/{self.branch}")
        self.github.api("-X", "POST", f"repos/{self.github.repo}/issues/{self.github.number}/labels", "-f", "labels[]=land")
        # For when its checks have passed already. If not, their end starts it.
        run("gh", "api", "-X", "POST", f"repos/{self.github.repo}/actions/workflows/land.yml/dispatches", "-f", "ref=main", ok=True)
        say("Labelled. GitHub lands it when its checks there have passed, with this machine on or off. "
            "If it can not, it says why in a failed check called \"landing\" on the commit. What you push until then lands too.")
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
        if not landing.hand_over():
            landing.land()
    except Stop as why:
        print(why, file=sys.stderr)
        sys.exit(1)
    finally:
        if landing:
            landing.leave()


if __name__ == "__main__":
    main()
