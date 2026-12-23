"""Lands the pull requests with the label "land", in GitHub Actions. See .github/workflows/land.yml.

The rule is the same as in land.py: main only moves to contents that were tested exactly as they
land. Here everyone ready goes together. Each becomes one merge commit on top of the one before, all
checks run on the last of them, and main moves to it in a single step.

    newest   says whether this run goes on, or leaves it to one that started later and waits behind it
    pick     says who goes together, and makes the commits
    tell     says at once who conflicts with main
    finish   moves main when every check passed. When one failed, the first half goes next by itself,
             which is written down with the label "land-next". One that fails alone is out, and is told.

A pull request is ready when it is labelled and GitHub's own checks passed on its newest commit.

One that lost to a conflict with main gets the label "land-first" too. Once it is solved and labelled
again, those that would conflict with it wait while its checks run, so that it does not lose twice.
Others that lost before do not wait for it: when most of them have lost, nobody would go at all.
"""

import json
import os
import subprocess
import sys

import land
from land import git, names, run

READY, NEXT, FIRST = "land", "land-next", "land-first"
REPO = os.environ.get("GITHUB_REPOSITORY", "")
WORKFLOWS = ".github/workflows"
PARTS = 4  # how many jobs the checks are split into, see land.yml


def api(path, *args):
    done = subprocess.run(["gh", "api", f"repos/{REPO}/{path}", *args], text=True, capture_output=True)
    if done.returncode:
        raise SystemExit(f"GitHub refused {path}: {done.stdout}{done.stderr}")
    return json.loads(done.stdout) if done.stdout.strip() else None


def pages(path, key=None):
    found = []
    for page in range(1, 20):
        got = api(f"{path}{'&' if '?' in path else '?'}per_page=100&page={page}")
        got = got[key] if key else got
        found += got
        if len(got) < 100:
            break
    return found


def labels(pull):
    return {x["name"] for x in pull["labels"]}


def unlabel(number, *which):
    has = {x["name"] for x in api(f"issues/{number}/labels")}
    for name in set(which) & has:
        api(f"issues/{number}/labels/{name}", "-X", "DELETE")


def out(number, sha, why):
    """Takes a pull request out of the line and says why, in a failed check called "landing" on its commit.
    That also reaches whoever watches it. A comment would send its author an email."""
    unlabel(number, READY, NEXT)
    api("check-runs", "-X", "POST", "-f", "name=landing", "-f", f"head_sha={sha}", "-f", "status=completed", "-f", "conclusion=failure",
        "-f", "output[title]=Not landed", "-f", f"output[summary]=Not landed. {why}\n\nThen run `scripts/land.sh {number}` again.")


def passed(sha):
    """Whether its own checks passed. None while they run."""
    runs = [r for r in pages(f"commits/{sha}/check-runs?check_name=checked", "check_runs") if r["app"]["slug"] == "github-actions"]
    newest = max(runs, key=lambda r: r["id"])["conclusion"] if runs else None
    return newest and newest == "success"


def ready():
    """Who goes together now, in order, and who is only waiting for its checks but goes first."""
    pulls = [p for p in pages("pulls?state=open&base=main") if READY in labels(p)
             # Only branches of this repository: a fork must not get its code onto main this way.
             and p["head"]["repo"] and p["head"]["repo"]["full_name"] == REPO and not p["draft"]]
    pulls.sort(key=lambda p: (FIRST not in labels(p), p["number"]))
    how = {p["number"]: passed(p["head"]["sha"]) for p in pulls}
    done = [p for p in pulls if how[p["number"]]]
    first = [p for p in pulls if how[p["number"]] is None and FIRST in labels(p)]
    return [p for p in done if NEXT in labels(p)] or done, first


def stack(main, pulls, first=()):
    """One commit for each on top of main. Returns the last, who is in it, and who conflicts with main."""
    top, together, conflicts = main, [], []
    kept = main  # main with those that go first
    for p in first:
        git("checkout", "-q", "--detach", kept)
        if land.bring_in(p["head"]["sha"]):
            kept = git("rev-parse", "HEAD")
    for p in pulls:
        number, sha = p["number"], p["head"]["sha"]
        land.have(sha)
        if git("diff", "--name-only", f"{main}...{sha}", "--", WORKFLOWS):
            continue  # GitHub lets no workflow change these, so land.sh lands them from where it runs
        git("checkout", "-q", "--detach", top)
        if land.bring_in(sha):
            made = land.tree("HEAD")
            git("checkout", "-q", "--detach", kept)
            if kept != main and not {FIRST, NEXT} & labels(p) and not land.bring_in(sha):
                print(f"#{number} waits, because it conflicts with one that goes first.")
                continue
            top = git("commit-tree", made, "-p", top, "-p", sha, "-m", f"{p['title']} (#{number})")
            together.append(p)
            continue
        git("checkout", "-q", "--detach", main)
        if not land.bring_in(sha):
            conflicts.append(f"{number}:{sha}")
    git("checkout", "-q", "--detach", top)
    if together:
        if why := land.make():
            print("cargo xtask generate fails:", why, sep="\n")
            if len(together) == 1:
                conflicts.append(f"{together[0]['number']}:{together[0]['head']['sha']}:generate")
                return main, [], conflicts
        if (made := land.tree("HEAD")) != land.tree(top):
            parents = [x for p in git("rev-parse", f"{top}^@").split() for x in ("-p", p)]
            top = git("commit-tree", made, *parents, "-m", git("log", "-1", "--format=%B", top))
    return top, together, conflicts


def tell(**values):
    with open(os.environ["GITHUB_OUTPUT"], "a") as f:
        for name, value in values.items():
            f.write(f"{name}={value}\n")


def newest():
    """A run that waits sees everything this one would, and more. So of those that wait only the last works."""
    mine = int(os.environ["GITHUB_RUN_ID"])
    waiting = [r for how in ("pending", "queued") for r in api(f"actions/workflows/land.yml/runs?status={how}&per_page=100")["workflow_runs"]]
    later = [r["id"] for r in waiting if r["id"] > mine]
    print(f"{len(later)} started later and wait.")
    tell(go="" if later else "yes")


def pick():
    pulls, first = ready()
    print("Ready:", names(p["number"] for p in pulls))
    if first:
        print("Going first once checked:", names(p["number"] for p in first))
    if not pulls:
        return tell(numbers="", conflicts="")
    main = git("rev-parse", "origin/main")
    top, together, conflicts = stack(main, pulls, first)
    print("Together:", names(p["number"] for p in together))
    if together:
        git("branch", "-f", "landing", top)
        git("bundle", "create", "landing.bundle", "origin/main..landing")
    tell(numbers=" ".join(str(p["number"]) for p in together), conflicts=" ".join(conflicts), main=main, top=top)


def tell_conflicts():
    for number, sha, *generate in (x.split(":") for x in os.environ["CONFLICTS"].split()):
        pull = api(f"pulls/{number}")
        # It may have been told already, or solved meanwhile.
        if READY in labels(pull) and pull["head"]["sha"] == sha:
            what = "Together with main, `cargo xtask generate` fails" if generate else "The branch conflicts with main"
            out(int(number), sha, f"{what}. Merge main into it and resolve that. It then goes before those it conflicts with.")
            api(f"issues/{number}/labels", "-X", "POST", "-f", f"labels[]={FIRST}")


def finish():
    """Never runs anything from a pull request, because only this part may change main."""
    numbers = [int(n) for n in os.environ["NUMBERS"].split()]
    tell_conflicts()
    if not numbers:
        return
    main, top, link = (os.environ[x] for x in ("MAIN", "TOP", "LINK"))
    if os.environ["CANCELLED"] == "true":
        return
    git("fetch", "-q", "landing.bundle", "landing")
    # Each part says itself that it passed. GitHub's own result would not do, because the workflow lets
    # no failed part fail the run.
    if os.environ["PARTS"].split(" ") == ["passed"] * PARTS:
        git("merge-base", "--is-ancestor", main, top)
        moved = run("git", "push", "origin", f"{top}:refs/heads/main", f"--force-with-lease=refs/heads/main:{main}", ok=True)
        if moved.returncode == 0:
            print("Landed", names(numbers), "exactly as tested.")
            # What a workflow pushes starts no other, so main's own checks and films are asked for.
            api("actions/workflows/check.yml/dispatches", "-X", "POST", "-f", "ref=main")
        else:
            print(moved.stderr)
            git("fetch", "-q", "origin", "main")
            if git("rev-parse", "origin/main") == main:
                raise SystemExit("GitHub refused to move main.")
            print("main moved meanwhile. Testing again.")
    elif len(numbers) == 1:
        # What was pushed meanwhile was not tested, and stays in line.
        sha = git("rev-parse", f"{top}^2")
        if api(f"pulls/{numbers[0]}")["head"]["sha"] == sha:
            out(numbers[0], sha, f"These checks fail on main with only this pull request: {link}. Fix them.")
    else:
        half = numbers[: len(numbers) // 2]
        print("They fail together. Next:", names(half))
        for number in numbers:
            if number in half:
                api(f"issues/{number}/labels", "-X", "POST", "-f", f"labels[]={NEXT}")
            else:
                unlabel(number, NEXT)
    api("actions/workflows/land.yml/dispatches", "-X", "POST", "-f", "ref=main")


if __name__ == "__main__":
    {"newest": newest, "pick": pick, "tell": tell_conflicts, "finish": finish}[sys.argv[1]]()
