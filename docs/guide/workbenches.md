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

What a workbench can reach is little. It can read this repository, and nothing else that you may see or do. It has no secrets. For now it cannot push. It reaches only the addresses that its workflow names.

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
