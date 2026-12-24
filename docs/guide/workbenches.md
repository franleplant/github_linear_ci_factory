# Workbenches

A workbench is a running environment on a branch, with the repository's dependencies ready and a terminal. Nothing has to be installed on your own computer.

## Open one

You need write access to the repository, or read access where [policy](policy.md) lets readers open one too. A reader can try and change everything in it and take that out, and cannot push. In a browser, choose Open workbench above its files. A workbench is yours alone, because what is done there is done in your name. Others can have their own on the same branch.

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

What a workbench can reach is little. It can read this repository and push to its own branch, and nothing else that you may see or do. It has [no secrets](#secrets) unless someone allows one. It reaches only the addresses that its workflow names.

## Use your own editor

An editor on your own computer can work in a workbench of yours. It connects over SSH, which VS Code, the editors of JetBrains, Zed, Vim and many others speak. Sign in with the [command line program](command-line.md), and add these settings for SSH once:

```text
plumbline connect --setup >> ~/.ssh/config
```

From then on every workbench has a name that SSH knows: its identifier, and `.workbench` after it. Its page shows the name, and has a button for VS Code. The files are in `/work`.

```text
ssh k3f9x2m7q1ab.workbench
scp notes.txt k3f9x2m7q1ab.workbench:
ssh -L 3000:localhost:3000 k3f9x2m7q1ab.workbench
```

The last one shows you on your own computer what a program serves on port 3000 of the workbench. Editors do this by themselves.

You are in the same container as with the terminal on its page, with the same files, settings and limits. No key is needed, because the connection goes through Plumbline, which lets in only you. If you lose access, it ends within a minute.

An editor puts a part of itself in the workbench. VS Code fetches that part itself, or sends it from your computer if the workbench may not. For extensions, add `marketplace.visualstudio.com` and `*.gallerycdn.vsassets.io` to `reach` in the workflow. That part needs an image with the usual system libraries, so it may not start on small ones such as Alpine.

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

It stops when nobody typed and nothing was shown for 30 minutes, and after 8 hours in any case. An editor that is connected says something all the time, so close it when you stop working. You can close it earlier. Until then it costs what any step on such a machine costs, and the money comes from the same budgets.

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

## Secrets

A workbench has no secrets. A person who manages the repository can allow one for one person, on the page of the secrets, signed in to Plumbline. That person and every program in their workbench can then read the value, so allow it only for someone who may keep it.

```sh
ME=$(plumbline access me --only id)
openssl rand -hex 32 | plumbline secrets set repo:$REPO SHOP_KEY --value -
plumbline workbenches allow-secret $REPO $ME SHOP_KEY --they-can-read-it   # refused, so do it on its page
plumbline workbenches secrets --place repo:$REPO
```

The workbench has it from the next time it is opened, as an environment variable. It never has any if something from outside that nobody accepted is on the branch. If what workbenches of the repository are like changes, each secret has to be allowed again, because the change decides which programs get it.

```sh
plumbline workbenches take-secret $REPO $ME SHOP_KEY
```

An open workbench keeps it until it stops. Someone who could read a secret still knows it, so save a new value if they must not.

## Agents

An agent that works in a run can open a workbench as well, if it may use `workbenches.open`, run commands or change files, and can change the repository. A person has to have opened one there first, because that says what they are like.

```toml
# coder.toml
name = "Coder"
about = "Changes the shop"
tools = ["workbenches.open", "previews.close", "code.*"]
hands = ["read", "change", "run"]
may = { write = ["team:core"] }
instructions = "Open a workbench on the branch, make the change, run the tests, and push."
```

```sh
plumbline agents check --text - < coder.toml
```

From then on, the commands and files of the agent are those in the workbench. It is a part of the agent's run: it stays within what the agent may do, spends from the same budgets, and what is done there is on the page of the run. It closes when that run ends or is paused, or when the agent closes it and goes back to a machine of its own. What it did not push is there the next time that this agent opens a workbench on the branch, in any run. It gets no secrets.

An agent that runs elsewhere, such as in your editor, has a place to work already, so it cannot open one.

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
