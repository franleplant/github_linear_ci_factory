# Workbenches

A workbench is a running environment on a branch, with the repository's dependencies ready and a terminal. Nothing has to be installed on your own computer.

## Open one

You need write access to the repository. In a browser, choose Open workbench above its files. A workbench is yours alone, because what is done there is done in your name. Others can have their own on the same branch.

```sh
REPO=$(plumbline code create shop --visibility private --only id)
git clone $SERVER/git/acme/shop
cd shop
git commit --allow-empty -m "Begin the shop"
git push origin HEAD:main
WORKBENCH=$(plumbline workbenches open $REPO --branch main --only id)
plumbline workbenches list --mine
plumbline previews get $WORKBENCH
```

Asking again gives the same one. Its terminal is on its page.

What a workbench can reach is little. It can read this repository and push to its own branch, and nothing else that you may see or do. It has no secrets. It reaches only the addresses that its workflow names.

## Push

`git push` works as on your own computer, for the branch that the workbench is on and if you may push there. The rules for the branch hold as they always do. For another branch, make that one first and open a workbench on it.

Programs that run in a workbench can push there too, because they run as you do. So a workbench that has something from outside that nobody accepted cannot push at all. That is so on a branch that came from someone without access. In any other workbench such branches are not listed, and `git fetch` leaves them out. If you fetch one by the identifier of its commit all the same, nothing stops you.

## Take out what is not pushed

You can go on with your work on your own computer, and for a workbench that cannot push this is the way. Its page has a file to download for you alone, which any Git reads. In a copy of the repository, these commands put the files there as they were:

```text
git fetch origin
git fetch ~/Downloads/main.bundle refs/unpushed
git restore --source FETCH_HEAD --staged --worktree :/
```

Look at them with `git diff --cached` before you commit and push. Branches that you had are in the file too: `git fetch ~/Downloads/main.bundle 'refs/heads/*:refs/remotes/workbench/*'`. The machine sends the file about once a minute, so what you did just now can still be missing.

## When it stops

It stops when nobody typed and nothing was shown for 30 minutes, and after 8 hours in any case. You can close it earlier. Until then it costs what any step on such a machine costs, and the money comes from the same budgets.

What you did not push is kept for 14 days after that: commits, branches, tags, stashes, and files that are changed or new. The machine sends it about once a minute, so little is lost if the machine itself fails. Files that Git ignores are not kept, and neither is anything outside the repository's folder. After opening it again, changes that were staged are there and not staged.

```sh
plumbline previews close $WORKBENCH
plumbline workbenches open $REPO --branch main
plumbline previews close $WORKBENCH
```

To remove one with everything in it that was not pushed:

```sh
plumbline workbenches remove $WORKBENCH
```

## Say what it is like

The first workbench of a repository makes a workflow called Workbenches, from what is in the repository. It says which image to use, how to get the dependencies, and what may be reached. Change it like any other workflow. Whoever opens a workbench next gets the new one.

```toml
# workbenches.toml
name = "Workbenches"

[may]
reach = ["pypi.org", "files.pythonhosted.org"]

[[steps]]
id = "workbench"
image = "docker.io/library/python:3.13"
setup = "pip install -r requirements.txt"
size = "medium"
workbench = { idle = 60, keep = 30, hours = 4 }

[limits]
dollars = 10
```

```sh
plumbline workflows check --place repo:$REPO - < workbenches.toml
```

The image needs Git for you to use it there. A workbench needs a machine with containers.
