<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: code

Everything that can be done with code. [The guide](../guide/code.md) explains how it fits together.

## Who owns a file

Who owns a file, and which parts of it are critical and why, by what the same version of the repository says.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_about_path` |
| Command line | `plumbline code about-path` |
| API | `POST /api/v1/ORGANIZATION/code.about_path` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. |
| `path` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `owners` | list of {member}\|{team} |  |
| `critical` | list of {path, reason, symbol, lines} | The parts of it that are critical. |

```sh
plumbline code about-path shop prices/total.py
```

## Accept change to rules

Accepts exactly one change to a file that decides what automation may do, such as a workflow that asks for more than it had. A person who manages the repository has to do this. Until then the earlier version stays in force.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_accept` |
| Command line | `plumbline code accept` |
| API | `POST /api/v1/ORGANIZATION/code.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `path` | text |  |
| `from` | text | Optional. The identifier of the file's contents before, as Git gives it. Absent if there is no file. |
| `to` | text | Optional. And after. Absent if the change deletes the file. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `path` | text |  |
| `from` | text | Optional. What the file holds before. Absent if there is none. |
| `to` | text | Optional. And after. Absent if the change deletes it. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |

```sh
plumbline code accept shop .forge/workflows/deploy.toml   # refused
```

## Add key

Adds a public key. Commits signed with it show who signed them, and an SSH key also lets you clone, fetch and push over SSH. A key belongs to one member.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_add_key` |
| Command line | `plumbline code add-key` |
| API | `POST /api/v1/ORGANIZATION/code.add_key` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | What to call it, such as the computer it is on. |
| `key` | text | The public key: a line that starts with `ssh-ed25519` or similar, or an OpenPGP public key block. |
| `member` | text | Optional. You if left out, or an agent you answer for. |

It answers:

| Field | Value | |
|---|---|---|
| `fingerprint` | text | Tells it apart from every other key. |
| `member` | text | Optional. Whose it is. Absent for the key Plumbline signs with. |
| `name` | text | What its owner calls it. |
| `key` | text | The public key itself. |
| `names` | list of text | How signatures refer to it. |
| `added_at` | number | Milliseconds since 1970, as is the other. |
| `added_by` | {member, client, run} |  |
| `removed_at` | number | Optional. Absent while it counts. |
| `last_used` | number | Optional. When someone last connected to Git with it, to within an hour. |
| `caps` | list of {elsewhere, places, operations} | Optional. What connecting with it is limited to: the same as the access token it was added with. |
| `until` | number | Optional. Connecting with it ends with the access token it was added with. |

```sh
KEY=$(plumbline code add-key "My laptop" "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIItNTRxb45nrZbehk1vhYKuNMm+d698hhgWXhn++hMLF" --only fingerprint)
```

## Allow credential

Lets a credential be in the repository, or all of those that one push brought, with a reason that stays on record. For what was replaced, or opens nothing. Needs manage access.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_allow_secret` |
| Command line | `plumbline code allow-secret` |
| API | `POST /api/v1/ORGANIZATION/code.allow_secret` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `secret` | text | The code of the credential, from the refusal or from `code.secrets`. A refusal of several also has one code that stands for exactly those. |
| `reason` | text | Why it does no harm, such as that it was replaced or is only for a test. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text |  |
| `seen` | {id, kind, object, line} | Optional. Where it was seen first. Absent if it was allowed before it came. |
| `at` | number | Milliseconds since 1970. |
| `allowed` | {by, at, reason} | Optional. |

```sh
plumbline code allow-secret shop k3f9ak3f9ak3f9ak "Only for a test"   # refused
```

## Archive repository

Keeps a repository as it is: it can be read and not changed, until someone opens it again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_archive` |
| Command line | `plumbline code archive` |
| API | `POST /api/v1/ORGANIZATION/code.archive` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code archive my-website
```

## Repositories on their way

The repositories you took over from other organizations lately, and whether they are here.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_arrivals` |
| Command line | `plumbline code arrivals` |
| API | `POST /api/v1/ORGANIZATION/code.arrivals` |

```sh
plumbline code arrivals
```

## Who wrote each line

For each line of a file, the commit that wrote it, also where the file has moved since.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_blame` |
| Command line | `plumbline code blame` |
| API | `POST /api/v1/ORGANIZATION/code.blame` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |
| `path` | text | Optional. From the top of the repository, such as `src/main.rs`. The top itself if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `pieces` | list of {line, count, commit, path, line_then} |  |
| `commits` | JSON |  |
| `brought` | JSON | The pull requests that brought them, with their tickets, by commit. |

```sh
plumbline code blame web --at cakes --path shop/menu.toml
```

## Branches

A repository's branches, by name, with the commit each is at.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_branches` |
| Command line | `plumbline code branches` |
| API | `POST /api/v1/ORGANIZATION/code.branches` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `starting` | text | Optional. Only names that start with this. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, commit, default, protected, decided_by, moved_by, moved_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code branches web --starting release/
plumbline code branches web
```

## Cancel transfer

Makes the code for taking over a repository useless. Nothing changes if nobody used it yet.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_cancel_transfer` |
| Command line | `plumbline code cancel-transfer` |
| API | `POST /api/v1/ORGANIZATION/code.cancel_transfer` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

```sh
plumbline code cancel-transfer website
```

## Commit

One commit: its message, who wrote it, who signed it, and which files it changed.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_commit` |
| Command line | `plumbline code commit` |
| API | `POST /api/v1/ORGANIZATION/code.commit` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | The commit, or enough of its first digits. A branch or tag also works. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `title` | text | The first line of its message. |
| `body` | text | The rest of its message. |
| `author` | {name, email, at} |  |
| `committer` | {name, email, at} | Optional. Who put it where it is, if it was not the author. |
| `parents` | list of text |  |
| `signed` | {state}\|{state, member, key}\|{state}\|{state, member, key}\|{state, key} |  |
| `changes` | {files, total} | Against its first parent. |
| `branches` | list of text | Branches that are exactly here now. |
| `brought` | {subject, title, by, tickets} | Optional. The pull request that brought it, with its tickets. |

```sh
plumbline code commit web $LAST
```

## Lines changed by a commit

The lines of one file that a commit changed, against its first parent.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_commit_diff` |
| Command line | `plumbline code commit-diff` |
| API | `POST /api/v1/ORGANIZATION/code.commit_diff` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | The commit, or enough of its first digits. A branch or tag also works. |
| `path` | text | Where the file is after the commit, or was if it is gone. |
| `around` | number | Optional. How many lines to show around each change. 3 if left out. |
| `ignore_space` | yes or no | Optional. Do not show lines where only spaces changed. |

It answers:

| Field | Value | |
|---|---|---|
| `path` | text |  |
| `moved_from` | text | Optional. |
| `parts` | list of list of {before, after, text} | Optional. Groups of lines that changed, each with some around it. Absent if the file is not text or too large. |
| `cut` | yes or no | Not all changed lines are here. |

```sh
plumbline code commit-diff web $LAST shop/prices.toml
```

## Commits

The commits that led to a branch, tag or commit, newest first. With a path, only those that changed it, and where the file was before if it has moved.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_commits` |
| Command line | `plumbline code commits` |
| API | `POST /api/v1/ORGANIZATION/code.commits` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |
| `path` | text | Optional. Only commits that changed this file or folder. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, title, body, author, committer, parents} |  |
| `next` | text | Optional. |
| `gave_up` | yes or no | The search stopped before the beginning of history, so older commits may be missing. |
| `moved_from` | {path, at} | Optional. The file came from another path in the last of these commits. Its history goes on there. |

```sh
LAST=$(plumbline code commits web --only items.0.id)
plumbline code commits web --at cakes --path shop/menu.toml
COMMIT=$(plumbline code commits web --only items.0.id)
```

## Compare

What one branch, tag or commit has that another does not: commits, and the files that differ.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_compare` |
| Command line | `plumbline code compare` |
| API | `POST /api/v1/ORGANIZATION/code.compare` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `from` | text | Optional. The older side: a branch, a tag or a commit. The default branch if left out. |
| `to` | text | The newer side. |
| `directly` | yes or no | Optional. Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. |

It answers:

| Field | Value | |
|---|---|---|
| `from` | text |  |
| `to` | text |  |
| `parted` | text | Optional. Where the two parted. Absent if they have nothing in common. |
| `commits` | list of {id, title, body, author, committer, parents} | Commits that only `to` has, newest first, up to 250. |
| `ahead` | number | How many commits only `to` has. Counted up to 10,000. |
| `behind` | number | How many commits only `from` has. Counted up to 10,000. |
| `changes` | {files, total} |  |

```sh
plumbline code compare web cakes
```

## Compare with original

How far a branch of a fork is behind the original, and what only the fork has.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_compare_fork` |
| Command line | `plumbline code compare-fork` |
| API | `POST /api/v1/ORGANIZATION/code.compare_fork` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The copy. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `original` | text | The original. |
| `branch` | text |  |
| `behind` | number | Commits the copy does not have yet. At most 10,000 are counted. |
| `ahead` | number | Commits only the copy has. |

```sh
plumbline code compare-fork my-website
```

## New repository

Creates a repository, with you managing it. It is empty, or begins with the files, rules, workflows and labels of a `template`, which `code.template` lists. Push to it with Git, or add files here.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_create` |
| Command line | `plumbline code create` |
| API | `POST /api/v1/ORGANIZATION/code.create` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | Such as `payments`. Used in its address. |
| `description` | text | Optional. |
| `visibility` | public\|organization\|private\|sealed | Optional. Who can read it without being invited. `organization` if left out. |
| `default_branch` | text | Optional. `main` if left out, or what it is called in the template. |
| `template` | text | Optional. A repository to begin with. This one gets its files, rules, workflows and labels, and not its history. |
| `without_rules` | yes or no | Optional. Leave out the rules of the template. Only a person can bring them along. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code create web --description "The shop's website" --visibility private
REPO=$(plumbline code create web --visibility private --only id)
APP=$(plumbline code create app --visibility private --only id)
```

## New release

Releases a version of the repository, with a tag, notes and files to download. Makes the tag if there is none. Everyone who can read the repository sees it, unless it is a draft.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_create_release` |
| Command line | `plumbline code create-release` |
| API | `POST /api/v1/ORGANIZATION/code.create_release` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `tag` | text |  |
| `title` | text | Optional. |
| `notes` | text | Optional. Markdown. |
| `early` | yes or no | Optional. Try it before others rely on it. |
| `files` | list of text | Optional. Files to download: identifiers of uploads of yours, or of files it has already. |
| `at` | text | Optional. The branch or commit to release, if the tag does not exist yet. The tag is then made, and signed. |
| `draft` | yes or no | Optional. Only save it, for those who can write. Publish it later with `code.edit_release`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `tag` | text |  |
| `title` | text |  |
| `notes` | text | Markdown. |
| `files` | list of {id, place, name, media, size, hash, by, at} |  |
| `early` | yes or no | Try it before others rely on it. |
| `commit` | text | Optional. The commit it is made of. Absent for a draft whose tag does not exist yet. |
| `since` | text | Optional. The release that it says what changed since. |
| `pulls` | list of {subject, title, by, tickets} | The merged pull requests in it, as they were when it was published. |
| `made_by` | {member, client, run} |  |
| `made_at` | number | Milliseconds since 1970. |
| `published_at` | number | Optional. Absent for a draft, which only those who can write see. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline code create-release shop v1.0 --title "The first menu" --notes "Tea." --files $FILE --at main --draft
```

## Critical code

What the repository marks as critical in .forge/critical, each with the reason: files, definitions by name, or lines. Changes to it can need more approvals and stronger evidence.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_critical` |
| Command line | `plumbline code critical` |
| API | `POST /api/v1/ORGANIZATION/code.critical` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `marks` | list of {line, pattern, part, reason} |  |
| `problems` | list of {line, text} |  |

```sh
plumbline code critical shop
```

## Delete repository

Takes a repository away from everyone, with its pull requests, tickets and releases. Those who managed it can restore it for 30 days. Then it is gone for good.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_delete` |
| Command line | `plumbline code delete` |
| API | `POST /api/v1/ORGANIZATION/code.delete` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `confirm` | text | The name of the repository, to confirm that you mean this one. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `name` | text |  |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970, as is the other. |
| `until` | number | Until when it can be restored. |

```sh
plumbline code delete website website
```

## Delete release

Deletes a release with its notes and files. The tag and the commits stay.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_delete_release` |
| Command line | `plumbline code delete-release` |
| API | `POST /api/v1/ORGANIZATION/code.delete_release` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text | Its tag, or its identifier. |

```sh
plumbline code delete-release shop v1.0
```

## Deleted repositories

Repositories deleted in the last 30 days that you can restore.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_deleted` |
| Command line | `plumbline code deleted` |
| API | `POST /api/v1/ORGANIZATION/code.deleted` |

```sh
plumbline code deleted
```

## Dependencies

The packages that the default branch uses, with their versions and licenses, from the lock files in it. Reads Cargo, npm, pnpm, Yarn, Go, Python, Ruby, PHP, NuGet, Gradle and Maven files.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_dependencies` |
| Command line | `plumbline code dependencies` |
| API | `POST /api/v1/ORGANIZATION/code.dependencies` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `search` | text | Optional. Only packages with this in their name. |
| `license` | text | Optional. Only packages with this license, as given by `licenses`. An empty text is for those whose license is not known. |
| `direct` | yes or no | Optional. Only packages that a file of the repository asks for by name. |
| `skip` | number | Optional. How many to leave out from the start. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {ecosystem, name, version, direct, license, files} | At most 100, by name. |
| `total` | number | How many fit what was asked for. |
| `licenses` | list of {license, packages} | Over all packages, the most frequent first. |
| `files` | list of {path, packages, unreadable} | Those that were read, on the default branch. |
| `reading` | yes or no | The code changed, and this is from before. |

```sh
plumbline code dependencies shop
```

## Describe a part

Says in plain words what a part of a repository does. What a person wrote is only changed by a person. What a program wrote is marked as such, and either is marked as out of date once the code changes.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_describe_part` |
| Command line | `plumbline code describe-part` |
| API | `POST /api/v1/ORGANIZATION/code.describe_part` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `part` | text | Its folder, as `code.map` gives it. Empty for everything that is in no other part. |
| `text` | text | What it does, in a few plain sentences. Leave it empty to go back to what the code says. |

It answers:

| Field | Value | |
|---|---|---|
| `path` | text | Its folder. Empty for everything that is in no other part. |
| `package` | text | Optional. The package it is, if it is one. |
| `files` | number |  |
| `does` | {text, written_by, by, at, model, commit, path, line, out_of_date} | Optional. Absent while nobody said, and its code does not either. |
| `uses` | list of text | The parts it depends on, by their folders. |
| `used_by` | list of text | The parts that depend on it. |
| `claims` | {supported, failing, open} | What should always hold for it. |
| `changes` | number | How many changes it had in the last 30 days, and when the last one was. |
| `changed_at` | number | Optional. |
| `looked` | {how, at, by, subject} | Optional. The last time that a person read, reviewed or approved something in it. |
| `unseen` | number | Optional. It changes often, and no person looked at it for a week or longer: how many changes nobody has seen. |
| `commit` | text |  |
| `reading` | yes or no | The code changed, and this is from before. |
| `uses_at` | list of {part, files, path, line} | Each use, with one place that shows it. |
| `used_at` | list of {part, files, path, line} |  |
| `holds` | list of {claim, text, state, good, paths} |  |
| `latest` | list of {commit, title, at, brought} | The latest changes of the last 90 days, at most 20, with what brought each. |
| `looks` | list of {how, at, by, subject} | The last time that a person read, reviewed and approved something in it. |

```sh
plumbline code describe-part web shop "Prices and what is on the menu."
```

## Changed lines

The lines of one file that differ between two branches, tags or commits.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_diff` |
| Command line | `plumbline code diff` |
| API | `POST /api/v1/ORGANIZATION/code.diff` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `from` | text | Optional. The older side: a branch, a tag or a commit. The default branch if left out. |
| `to` | text | The newer side. |
| `directly` | yes or no | Optional. Compare the two as they are. Otherwise only what `to` added since they parted is shown, as in a pull request. |
| `path` | text | Where the file is in `to`, or was if it is gone. |
| `around` | number | Optional. How many lines to show around each change. 3 if left out. |
| `ignore_space` | yes or no | Optional. Do not show lines where only spaces changed. |

It answers:

| Field | Value | |
|---|---|---|
| `path` | text |  |
| `moved_from` | text | Optional. |
| `parts` | list of list of {before, after, text} | Optional. Groups of lines that changed, each with some around it. Absent if the file is not text or too large. |
| `cut` | yes or no | Not all changed lines are here. |

```sh
plumbline code diff web cakes shop/menu.toml --directly
```

## Dismiss vulnerability

Says that a known vulnerability does no harm in this repository, with a reason that stays on record. It stays dismissed when the version changes. Needs write access.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_dismiss_vulnerability` |
| Command line | `plumbline code dismiss-vulnerability` |
| API | `POST /api/v1/ORGANIZATION/code.dismiss_vulnerability` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `vulnerability` | text | Its `id`, from `code.vulnerabilities`. |
| `reason` | text | Why it does no harm here, such as that the part with the problem is never used. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text | The first name it was published under, and a code for the package. It stays the same when the version changes. |
| `ecosystem` | crates.io\|npm\|Go\|PyPI\|RubyGems\|Packagist\|NuGet\|Maven |  |
| `package` | text |  |
| `names` | list of text | Under which it was published, such as its CVE number. |
| `advisory` | text | Optional. The advisory of a repository here, by identifier, if that is where it was published. |
| `summary` | text |  |
| `severity` | unknown\|low\|medium\|high\|notice\|critical |  |
| `published` | text | When it was published, as in `2026-12-22T09:45:02Z`. |
| `uses` | list of {version, fixed_in, files} |  |
| `found_at` | number |  |
| `gone_at` | number | Optional. Since when no vulnerable version is used any more. |
| `dismissed` | {by, at, reason} | Optional. |

```sh
plumbline code dismiss-vulnerability shop GHSA-0000-0000-0000 "We never open files with it."   # refused
```

## Draft release notes

Writes a first version of the notes for a release, from the pull requests and tickets merged since the one before. Saves nothing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_draft_notes` |
| Command line | `plumbline code draft-notes` |
| API | `POST /api/v1/ORGANIZATION/code.draft_notes` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `tag` | text | The tag it will have. It need not exist yet. |
| `at` | text | Optional. The branch or commit to release, if the tag does not exist. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `since` | text | Optional. The tag of the release before it. Absent for the first one. |
| `notes` | text | Markdown, from the titles of what was merged since. |

```sh
plumbline code draft-notes shop v1.0
```

## Edit files

Changes, adds, moves and deletes files as one signed commit, on a branch or on a new one. The rules for the branch apply, as with git push. To propose a change, give new_branch and open a pull request from it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_edit` |
| Command line | `plumbline code edit` |
| API | `POST /api/v1/ORGANIZATION/code.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. The branch to change, or to start from. The default branch if left out. |
| `from` | text | Optional. The commit you were looking at. The edit is refused if a file it touches has changed on the branch since. Leave it out only while the repository is empty. |
| `new_branch` | text | Optional. Puts the commit on a new branch with this name and leaves the other as it is. For proposing a change, and for branches you cannot push to. |
| `message` | text | What the change is for. The first line is its title. |
| `changes` | list of {do, path, text}\|{do, path, file}\|{do, path, to}\|{do, path} | Made in this order, as one commit. At most 1,000. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `branch` | text |  |

```sh
FIRST=$(plumbline code edit shop "Begin" '[{"do": "add", "path": "deploy", "text": "echo Deployed\n"}]' --only commit)
SECOND=$(plumbline code edit shop "Say more" '[{"do": "write", "path": "deploy", "text": "echo Deployed again\n"}]' --from $FIRST --only commit)
BASE=$(plumbline code edit shop "Write down the prices" '[{"do": "add", "path": "prices.toml", "text": "coffee = 12\ntea = 9\n"}]' --only commit)
```

## Edit release

Changes the title, notes and files of a release, or publishes a draft. The tag of a published release stays as it is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_edit_release` |
| Command line | `plumbline code edit-release` |
| API | `POST /api/v1/ORGANIZATION/code.edit_release` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text | Its tag, or its identifier. |
| `tag` | text |  |
| `title` | text | Optional. |
| `notes` | text | Optional. Markdown. |
| `early` | yes or no | Optional. Try it before others rely on it. |
| `files` | list of text | Optional. Files to download: identifiers of uploads of yours, or of files it has already. |
| `publish` | yes or no | Optional. Make a draft visible to everyone who can read the repository. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `tag` | text |  |
| `title` | text |  |
| `notes` | text | Markdown. |
| `files` | list of {id, place, name, media, size, hash, by, at} |  |
| `early` | yes or no | Try it before others rely on it. |
| `commit` | text | Optional. The commit it is made of. Absent for a draft whose tag does not exist yet. |
| `since` | text | Optional. The release that it says what changed since. |
| `pulls` | list of {subject, title, by, tickets} | The merged pull requests in it, as they were when it was published. |
| `made_by` | {member, client, run} |  |
| `made_at` | number | Milliseconds since 1970. |
| `published_at` | number | Optional. Absent for a draft, which only those who can write see. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline code edit-release shop v1.0 v1.0 --title "The first menu" --notes "Tea, and only tea." --files $FILE --publish
```

## Edit repository

Renames a repository, changes its description or default branch, or has branches deleted once they merged. Links and Git addresses with the old name keep working.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_edit_repository` |
| Command line | `plumbline code edit-repository` |
| API | `POST /api/v1/ORGANIZATION/code.edit_repository` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `name` | text | Optional. The old name goes on leading here. |
| `description` | text | Optional. |
| `default_branch` | text | Optional. Another branch that people see first, and that new work starts from. Owners, critical code and workflows are then read from it. |
| `delete_merged` | yes or no | Optional. Whether a branch is deleted by itself once all that is on it has merged and nothing open builds on it. Protected branches stay. This holds for what merges from now on. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code edit-repository shop --delete-merged true
plumbline code edit-repository web --name website --description "What visitors see"
```

## File

One file at a branch, tag or commit, with its text.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_file` |
| Command line | `plumbline code file` |
| API | `POST /api/v1/ORGANIZATION/code.file` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |
| `path` | text | Optional. From the top of the repository, such as `src/main.rs`. The top itself if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text | The commit this is from. Use it to come back to exactly this. |
| `path` | text |  |
| `what` | folder\|file\|program\|link\|submodule |  |
| `id` | text | The same for the same contents, wherever they are. |
| `size` | number | In bytes. |
| `media` | text | What a browser would call it, such as `image/png`. |
| `text` | text | Optional. Absent if it is not text or too large to show. It can be downloaded either way. |
| `large` | yes or no | Optional. It is kept with Git LFS, and all this is about its real contents. False if those were never uploaded, so there is only a pointer to them. |

```sh
plumbline code file web --path shop/prices.toml
```

## Locked files

Files that someone has locked because changes to them cannot be merged, such as drawings.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_file_locks` |
| Command line | `plumbline code file-locks` |
| API | `POST /api/v1/ORGANIZATION/code.file_locks` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

```sh
plumbline code file-locks shop
```

## All files

The paths of all files under a folder at a branch, tag or commit.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_files` |
| Command line | `plumbline code files` |
| API | `POST /api/v1/ORGANIZATION/code.files` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |
| `path` | text | Optional. From the top of the repository, such as `src/main.rs`. The top itself if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `paths` | list of text |  |
| `more` | yes or no | There are more files than this. |

```sh
plumbline code files web --at cakes
```

## Find a branch or tag

Branches and tags whose names contain some text, up to 50 of each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_find_version` |
| Command line | `plumbline code find-version` |
| API | `POST /api/v1/ORGANIZATION/code.find_version` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `text` | text | Optional. Part of the name. |

It answers:

| Field | Value | |
|---|---|---|
| `branches` | list of text |  |
| `tags` | list of text |  |

```sh
plumbline code find-version web --text cak
```

## Folder

What is in a folder at a branch, tag or commit, and which commit last changed each thing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_folder` |
| Command line | `plumbline code folder` |
| API | `POST /api/v1/ORGANIZATION/code.folder` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |
| `path` | text | Optional. From the top of the repository, such as `src/main.rs`. The top itself if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text | The commit this is from. Use it to come back to exactly this. |
| `items` | list of {name, what, id, changed} | Folders first, then by name. |
| `commits` | JSON | The commits that `changed` names. |
| `readme` | text | Optional. The path of the file that introduces this folder, if it has one. |

```sh
plumbline code folder web --path shop
```

## Fork repository

Makes a copy that you manage, with all branches and tags. A guest, or someone from outside, can push to theirs and delete it. Change it as you like, and propose changes back with a pull request. Its workflows run when you push to it, but not for someone outside the organization.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_fork` |
| Command line | `plumbline code fork` |
| API | `POST /api/v1/ORGANIZATION/code.fork` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | What to copy. |
| `name` | text | Optional. The name of the copy. The original's name with yours, if left out. |
| `visibility` | public\|organization\|private\|sealed | Optional. As open as the original if left out, and never more. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code fork website --name my-website
```

## Forks

The copies of a repository that you can read.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_forks` |
| Command line | `plumbline code forks` |
| API | `POST /api/v1/ORGANIZATION/code.forks` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

```sh
plumbline code forks website
```

## One release

A release with its notes, files, and the pull requests in it. Each pull request has the evidence for its change.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_get_release` |
| Command line | `plumbline code get-release` |
| API | `POST /api/v1/ORGANIZATION/code.get_release` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text | Its tag, or its identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `tag` | text |  |
| `title` | text |  |
| `notes` | text | Markdown. |
| `files` | list of {id, place, name, media, size, hash, by, at} |  |
| `early` | yes or no | Try it before others rely on it. |
| `commit` | text | Optional. The commit it is made of. Absent for a draft whose tag does not exist yet. |
| `since` | text | Optional. The release that it says what changed since. |
| `pulls` | list of {subject, title, by, tickets} | The merged pull requests in it, as they were when it was published. |
| `made_by` | {member, client, run} |  |
| `made_at` | number | Milliseconds since 1970. |
| `published_at` | number | Optional. Absent for a draft, which only those who can write see. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline code get-release shop v1.0
```

## What a change of visibility means

What would happen if a repository became public, visible to the organization, or private. Read this before you change it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_if_visibility` |
| Command line | `plumbline code if-visibility` |
| API | `POST /api/v1/ORGANIZATION/code.if_visibility` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |

It answers:

| Field | Value | |
|---|---|---|
| `from` | public\|organization\|private\|sealed |  |
| `to` | public\|organization\|private\|sealed |  |
| `opens` | yes or no | More people will see everything in it: code and its whole history, pull requests, evidence, check results, and tickets not marked private. What someone has copied cannot be taken back. |
| `closes` | yes or no | Fewer people will see it. Only those invited, if it becomes private. |
| `credentials` | number | Possible credentials in its history that nobody has allowed. Replace them first. |
| `forks` | number | Copies that stay as open as they are now. |
| `invited` | number | How many members and teams are invited, who keep their access. |

```sh
plumbline code if-visibility website organization
```

## Keys

The public keys a member signs commits and connects to Git over SSH with, also those removed since. Everyone in the organization can see them.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_keys` |
| Command line | `plumbline code keys` |
| API | `POST /api/v1/ORGANIZATION/code.keys` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text | Optional. Whose. Yours if left out. |

```sh
plumbline code keys
```

## Lock file

Tells others that you are changing a file that cannot be merged. Git LFS then keeps them from pushing changes to it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_lock_file` |
| Command line | `plumbline code lock-file` |
| API | `POST /api/v1/ORGANIZATION/code.lock_file` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `path` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `path` | text |  |
| `member` | text |  |
| `at` | number | Milliseconds since 1970. |

```sh
LOCK=$(plumbline code lock-file shop logo.png --only id)
```

## Look up name

Where a name is defined and where it is used, for Rust, TypeScript, JavaScript, Python, Go, Java and Lean. Goes by names and not by types, so it lists every definition with that name, the likeliest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_look_up` |
| Command line | `plumbline code look-up` |
| API | `POST /api/v1/ORGANIZATION/code.look_up` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `name` | text | The name, such as `pay` or `Wallet.pay`. |
| `path` | text | Optional. The file it was read in, which decides the language and what is nearest. |

It answers:

| Field | Value | |
|---|---|---|
| `defined` | list of {repo, repo_name, commit, path, lines, more, symbol} | Where it is defined, the likeliest first. |
| `used` | list of {repo, repo_name, commit, path, lines, more, symbol} | Where else it is written in code, in this repository. |
| `more` | yes or no | There are more uses than are listed. |

```sh
plumbline code look-up shop tea --path src/orders.py
```

## Map

The parts of a repository in plain words: what each does, which others it uses, what should always hold for it, how often it changes, and when a person last looked. Read it before working in a repository you do not know.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_map` |
| Command line | `plumbline code map` |
| API | `POST /api/v1/ORGANIZATION/code.map` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text | Optional. The version of the default branch it is from. Absent until the first one was read. |
| `reading` | yes or no | The code changed, and this is from before. |
| `parts` | list of {path, package, files, does, uses, used_by, claims, changes, changed_at, looked, unseen} | Those that people should look at first, then by folder. |
| `whole` | {supported, failing, open} | What should always hold for the whole repository, and not for one part. |
| `has_model` | yes or no | A model can describe parts, because the organization has connected one and lets it. |
| `writing` | number | How many parts a model is describing now. |
| `problem` | text | Optional. Why a model could not describe some of them when it was last asked. |

```sh
plumbline code map web
```

## Mirror now

Brings a mirror in step now, without waiting for the next time.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_mirror_now` |
| Command line | `plumbline code mirror-now` |
| API | `POST /api/v1/ORGANIZATION/code.mirror_now` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to |  |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | from\|to |  |
| `host` | text | Such as `github.com`. |
| `state` | waiting\|in_step\|failing |  |
| `branches` | list of text | Patterns for the branches it is for. All branches and tags if empty. |
| `known` | number | How many branches and tags are in step. |
| `tried_at` | number | Optional. Milliseconds since 1970, as are the other times. |
| `good_at` | number | Optional. |
| `set_by` | {member, client, run} |  |
| `problem` | text | Optional. What went wrong, and what to do. For those who can write. |
| `url` | text | Optional. The whole address, for those who manage the repository. |
| `user` | text | Optional. |

```sh
plumbline code mirror-now my-website to
```

## Mirrors

The other Git hosts a repository is kept in step with, in which direction, and whether that works.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_mirrors` |
| Command line | `plumbline code mirrors` |
| API | `POST /api/v1/ORGANIZATION/code.mirrors` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

```sh
plumbline code mirrors my-website
```

## Note that you read a file

Tells the map of a repository that a person read something there. Plumbline does this by itself while you have a file open. It keeps when, and never who. What a program reads is not noted.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_note_read` |
| Command line | `plumbline code note-read` |
| API | `POST /api/v1/ORGANIZATION/code.note_read` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `path` | text | The file that was read. |

It answers:

| Field | Value | |
|---|---|---|
| `by_person` | yes or no | Whether it was noted: only what a person reads on screen is, because the map says when people looked. |

```sh
plumbline code note-read web shop/prices.toml
```

## Transfer repository

Makes a code with which someone in another organization can take a repository over, within 7 days. Once they do, it is theirs: code, branches, releases and rules move, old addresses lead there, and nobody here can change it. Pull requests and tickets stay here, and open pull requests are closed.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_offer_transfer` |
| Command line | `plumbline code offer-transfer` |
| API | `POST /api/v1/ORGANIZATION/code.offer_transfer` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. You keep the secret. The code to give to the new owner is the name of this organization in addresses, a dot, and the secret. |
| `confirm` | text | The name of the repository, to confirm that you mean this one. |

It answers:

| Field | Value | |
|---|---|---|
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970, as is the other. |
| `until` | number | When the code stops working. |

```sh
plumbline code offer-transfer website $HASH website   # refused
```

## Offered transfer

Whether a repository can be taken over by another organization right now, and who offered that. For those who manage it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_offered_transfer` |
| Command line | `plumbline code offered-transfer` |
| API | `POST /api/v1/ORGANIZATION/code.offered_transfer` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

```sh
plumbline code offered-transfer website
```

## Code owners

Who owns which files, as said by .forge/owners or CODEOWNERS on a branch. The last line that covers a file decides. Owners are asked to review changes to it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_owners` |
| Command line | `plumbline code owners` |
| API | `POST /api/v1/ORGANIZATION/code.owners` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `at` | text | Optional. A branch, a tag or a commit. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `file` | text | Optional. The file this comes from. Absent if the repository has none. |
| `lines` | list of {line, pattern, owners} |  |
| `problems` | list of {line, text} |  |
| `unowned` | number | How many files have no owner. |

```sh
plumbline code owners shop
```

## Part of the map

One part of a repository: what it does, the places that show what it uses and what uses it, what should always hold for it, its latest changes, and who last reviewed or approved something there.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_part` |
| Command line | `plumbline code part` |
| API | `POST /api/v1/ORGANIZATION/code.part` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `part` | text | Its folder, as `code.map` gives it. For a file or folder in it, you get the part it is in. Empty for everything that is in no other part. |

It answers:

| Field | Value | |
|---|---|---|
| `path` | text | Its folder. Empty for everything that is in no other part. |
| `package` | text | Optional. The package it is, if it is one. |
| `files` | number |  |
| `does` | {text, written_by, by, at, model, commit, path, line, out_of_date} | Optional. Absent while nobody said, and its code does not either. |
| `uses` | list of text | The parts it depends on, by their folders. |
| `used_by` | list of text | The parts that depend on it. |
| `claims` | {supported, failing, open} | What should always hold for it. |
| `changes` | number | How many changes it had in the last 30 days, and when the last one was. |
| `changed_at` | number | Optional. |
| `looked` | {how, at, by, subject} | Optional. The last time that a person read, reviewed or approved something in it. |
| `unseen` | number | Optional. It changes often, and no person looked at it for a week or longer: how many changes nobody has seen. |
| `commit` | text |  |
| `reading` | yes or no | The code changed, and this is from before. |
| `uses_at` | list of {part, files, path, line} | Each use, with one place that shows it. |
| `used_at` | list of {part, files, path, line} |  |
| `holds` | list of {claim, text, state, good, paths} |  |
| `latest` | list of {commit, title, at, brought} | The latest changes of the last 90 days, at most 20, with what brought each. |
| `looks` | list of {how, at, by, subject} | The last time that a person read, reviewed and approved something in it. |

```sh
plumbline code part web shop
```

## Move branches

Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_push` |
| Command line | `plumbline code push` |
| API | `POST /api/v1/ORGANIZATION/code.push` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `moves` | list of {name, from, to} | At most 1,000. |
| `all_or_nothing` | yes or no | Optional. Make all of the moves or none. Otherwise each one is made or refused by itself. |
| `received` | text | Optional. New commits that a `git push` just brought. Leave it out. |

It answers:

| Field | Value | |
|---|---|---|
| `moves` | list of {name, refused} |  |

```sh
plumbline code push web '[{"name": "refs/heads/next", "to": "1111111111111111111111111111111111111111"}]'   # refused
plumbline code push web '[{"name": "refs/heads/finished"}]'
```

## Releases

The versions of a repository that were released, with notes, files, and the pull requests in each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_releases` |
| Command line | `plumbline code releases` |
| API | `POST /api/v1/ORGANIZATION/code.releases` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, repo, tag, title, notes, files, early, commit, since, pulls, made_by, made_at, published_at, origin} | Drafts come first, for those who can write. Then the newest. |

```sh
plumbline code releases shop
```

## Remove key

Stops recognizing a key, also for connecting to Git. Commits signed with it stay, and say that the key was removed. Administrators can remove anyone's.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_remove_key` |
| Command line | `plumbline code remove-key` |
| API | `POST /api/v1/ORGANIZATION/code.remove_key` |

It takes:

| Field | Value | |
|---|---|---|
| `fingerprint` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `fingerprint` | text | Tells it apart from every other key. |
| `member` | text | Optional. Whose it is. Absent for the key Plumbline signs with. |
| `name` | text | What its owner calls it. |
| `key` | text | The public key itself. |
| `names` | list of text | How signatures refer to it. |
| `added_at` | number | Milliseconds since 1970, as is the other. |
| `added_by` | {member, client, run} |  |
| `removed_at` | number | Optional. Absent while it counts. |
| `last_used` | number | Optional. When someone last connected to Git with it, to within an hour. |
| `caps` | list of {elsewhere, places, operations} | Optional. What connecting with it is limited to: the same as the access token it was added with. |
| `until` | number | Optional. Connecting with it ends with the access token it was added with. |

```sh
plumbline code remove-key $KEY
```

## Remove branch rule

Ends a rule, with a reason. The branches it covered can then change without it. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_remove_rule` |
| Command line | `plumbline code remove-rule` |
| API | `POST /api/v1/ORGANIZATION/code.remove_rule` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text |  |
| `reason` | text | Why it is not needed any more. |

```sh
plumbline code remove-rule web $RULE "Nobody needs it any more"   # refused
```

## Repositories

The repositories you can read, by name, and if you ask for it how each is doing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_repositories` |
| Command line | `plumbline code repositories` |
| API | `POST /api/v1/ORGANIZATION/code.repositories` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `doing` | yes or no | Optional. Also say how each is doing: its last change, which checks fail, and how many pull requests are open. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, description, default_branch, state, created_by, created_at, delete_merged, visibility, access, empty, forked_from, fix_of, moved_to, doing} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code repositories --doing
plumbline code repositories
```

## Repository

One repository: its settings, who can see it, and what you can do in it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_repository` |
| Command line | `plumbline code repository` |
| API | `POST /api/v1/ORGANIZATION/code.repository` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code repository web
SHOP=$(plumbline code repository shop --only id)
REPO=$(plumbline code repository web --only id)
```

## Restore repository

Brings a deleted repository back as it was, with everyone's access.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_restore` |
| Command line | `plumbline code restore` |
| API | `POST /api/v1/ORGANIZATION/code.restore` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its identifier, from `code.deleted`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code restore $WEB
```

## Rule history

Every version of a branch rule, oldest first, with who set it and when.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_rule_history` |
| Command line | `plumbline code rule-history` |
| API | `POST /api/v1/ORGANIZATION/code.rule_history` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, reported, evidence, approvals, critical, review, method, linear, signed, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |
| `trials` | list of {repo, rule, version, refused, latest} | Optional. What those that only report would have refused so far. |

```sh
plumbline code rule-history web $RULE
```

## Branch rules

What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_rules` |
| Command line | `plumbline code rules` |
| API | `POST /api/v1/ORGANIZATION/code.rules` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. Only the rules that cover this branch. |

It answers:

| Field | Value | |
|---|---|---|
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, reported, evidence, approvals, critical, review, method, linear, signed, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |
| `trials` | list of {repo, rule, version, refused, latest} | Optional. What those that only report would have refused so far. |

```sh
RULE=$(plumbline code rules web --only rules.0.id)
plumbline code rules web --branch main
```

## Search code

Searches the default branch of every repository you can read: text, regular expressions, file paths, and definitions by name.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_search` |
| Command line | `plumbline code search` |
| API | `POST /api/v1/ORGANIZATION/code.search` |

It takes:

| Field | Value | |
|---|---|---|
| `query` | text | Words that all have to be in a file, and files that have them side by side come first, `"text with spaces"` or `/a regular expression/`. `symbol:name` finds definitions and `path:name` files. Narrow it down with `repo:`, `path:`, `-path:` and `lang:`. Large and small letters are the same unless you add `case:yes`. |
| `after` | text | Optional. `next` of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {repo, repo_name, commit, path, lines, more, symbol} |  |
| `next` | text | Optional. Give it as `after` for more. Absent if everything was looked through. |
| `waiting` | list of text | Repositories that are not ready to be searched yet, which takes a moment after the first push. |

```sh
plumbline code search "tea path:src"
plumbline code search "symbol:order"
```

## Credentials in code

Keys, tokens and passwords that are in the repository's history, with where they came in. The credentials themselves are not shown. Replace each at the service it is for, because everyone who can read the code has it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_secrets` |
| Command line | `plumbline code secrets` |
| API | `POST /api/v1/ORGANIZATION/code.secrets` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {repo, id, seen, at, allowed, from} | Those that need something done come first. |

```sh
plumbline code secrets shop
```

## Set mirror

Keeps a repository in step with one on another Git host. With `from`, the other host decides: its branches cannot be changed or protected here. With `to`, everything the branches contain is sent there. Large files kept with Git LFS stay where they are.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_set_mirror` |
| Command line | `plumbline code set-mirror` |
| API | `POST /api/v1/ORGANIZATION/code.set_mirror` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to | `from`: the other host decides, and its branches come here. `to`: what changes here is sent there. |
| `url` | text | The address for Git, such as https://github.com/acme/app.git. |
| `user` | text | Optional. The name to sign in with there. Many hosts take any name with an access token. |
| `secret` | text | Optional. A password or access token for the other host. It is kept sealed and never shown. Left out, the one given before for the same address and name is used. |
| `branches` | list of text | Optional. Only these branches, such as main or release/*. All branches and tags if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | from\|to |  |
| `host` | text | Such as `github.com`. |
| `state` | waiting\|in_step\|failing |  |
| `branches` | list of text | Patterns for the branches it is for. All branches and tags if empty. |
| `known` | number | How many branches and tags are in step. |
| `tried_at` | number | Optional. Milliseconds since 1970, as are the other times. |
| `good_at` | number | Optional. |
| `set_by` | {member, client, run} |  |
| `problem` | text | Optional. What went wrong, and what to do. For those who can write. |
| `url` | text | Optional. The whole address, for those who manage the repository. |
| `user` | text | Optional. |

```sh
plumbline code set-mirror my-website to https://git.example.com/acme/website.git --user sam --secret TOKEN-FROM-THERE
```

## Set branch rule

Adds a rule for branches, or changes one, with a reason. All rules that cover a branch apply together. Only a person can do this. Anyone else can propose it with `rules.propose`.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_set_rule` |
| Command line | `plumbline code set-rule` |
| API | `POST /api/v1/ORGANIZATION/code.set_rule` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, or `*` for every one there is and will be. For that you have to manage the organization. A repository can add rules of its own to it, and take nothing away. |
| `id` | text | Optional. The rule to change. A new one, if left out. |
| `rule` | {pattern, report_only, push, queue, checks, reported, evidence, approvals, critical, review, method, linear, signed, allow_rewrite, allow_delete, bypass} |  |
| `reason` | text | Why it is there, for whoever it stops. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | `*` if it holds in every repository of the organization. |
| `version` | number | Goes up by one with each change. |
| `pattern` | text | The branches it covers: a name, or a pattern such as `release/*`. |
| `report_only` | yes or no | Optional. Say what it would have refused, and refuse nothing. |
| `push` | managers\|writers\|{only}\|nobody | Optional. |
| `queue` | yes or no | Optional. The merge queue is the only way in. |
| `checks` | list of text | Optional. Checks that have to pass on exactly the contents the branch would have. |
| `reported` | list of {check, by} | Optional. Checks that another service runs and reports, which have to pass on exactly those contents too. |
| `evidence` | list of {paths, kinds, at_least, before_and_after} | Optional. |
| `approvals` | number | Optional. How many approvals a pull request needs. |
| `critical` | {approvals, evidence} | Optional. What it asks for as well when a change touches critical code. |
| `review` | {agents, same_sponsor, not_by_askers, keep, threads, allow_untrusted} | Optional. |
| `method` | merge\|squash\|rebase | Optional. Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. |
| `linear` | yes or no | Optional. No merge commits. |
| `signed` | yes or no | Optional. Every commit it gains is signed by a member, or by Plumbline for one. |
| `allow_rewrite` | yes or no | Optional. Let a push take commits off the branch. |
| `allow_delete` | yes or no | Optional. |
| `bypass` | list of {member}\|{team} | Optional. Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. |
| `set_by` | {member, client, run} |  |
| `set_at` | number | Milliseconds since 1970. |
| `removed` | yes or no | Optional. This version ended the rule. |

```sh
plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 2, "report_only": true}' "To see what two approvals would stop" --id $RULE   # refused
```

## Change visibility

Makes a repository public, visible to the organization, or private. Look at code.if_visibility first: what others have copied while it was open stays with them.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_set_visibility` |
| Command line | `plumbline code set-visibility` |
| API | `POST /api/v1/ORGANIZATION/code.set_visibility` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |
| `confirm` | text | The name of the repository, to confirm that you know what this means. |

It answers:

| Field | Value | |
|---|---|---|
| `from` | public\|organization\|private\|sealed |  |
| `to` | public\|organization\|private\|sealed |  |
| `opens` | yes or no | More people will see everything in it: code and its whole history, pull requests, evidence, check results, and tickets not marked private. What someone has copied cannot be taken back. |
| `closes` | yes or no | Fewer people will see it. Only those invited, if it becomes private. |
| `credentials` | number | Possible credentials in its history that nobody has allowed. Replace them first. |
| `forks` | number | Copies that stay as open as they are now. |
| `invited` | number | How many members and teams are invited, who keep their access. |

```sh
plumbline code set-visibility website organization website
```

## Git over SSH

Where to connect for Git over SSH, and the fingerprint of the server's key. Empty if there is only Git over HTTPS.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_ssh` |
| Command line | `plumbline code ssh` |
| API | `POST /api/v1/ORGANIZATION/code.ssh` |

```sh
plumbline code ssh
```

## Stop mirror

Ends a mirror. What was copied stays on both sides. Branches that the other host decided can be changed and protected here from now on.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_stop_mirror` |
| Command line | `plumbline code stop-mirror` |
| API | `POST /api/v1/ORGANIZATION/code.stop_mirror` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to |  |

```sh
plumbline code stop-mirror my-website to
```

## Sync fork

Brings what is new in the original to a branch of your copy. If the copy has commits of its own there, the two are merged.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_sync_fork` |
| Command line | `plumbline code sync-fork` |
| API | `POST /api/v1/ORGANIZATION/code.sync_fork` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The copy. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text | In full, such as `refs/heads/main` or `refs/tags/v1`. |
| `from` | text | Optional. Where it is now, as far as you know. Absent if it does not exist. The move is refused if it has moved since. |
| `to` | text | Optional. Where it should be. Absent to delete it. |

```sh
plumbline code sync-fork my-website
```

## Tags

A repository's tags, by name, with what each says and who signed it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_tags` |
| Command line | `plumbline code tags` |
| API | `POST /api/v1/ORGANIZATION/code.tags` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `starting` | text | Optional. Only names that start with this. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, target, message, signed, moved_by, moved_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code tags web
```

## Take over repository

Brings a repository here from another organization, with the code that someone who manages it there gave you. You manage it, and only those you invite see it. Its workflows start only once someone accepts them. Look at code.arrivals to see when it is here.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_take_over` |
| Command line | `plumbline code take-over` |
| API | `POST /api/v1/ORGANIZATION/code.take_over` |

It takes:

| Field | Value | |
|---|---|---|
| `code` | text | As you got it from whoever gives the repository away. |
| `name` | text | What it is called here. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository it becomes. |
| `name` | text |  |
| `from` | text | The organization it comes from. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `state` | arrived\|on_its_way\|refused |  |

```sh
plumbline code take-over acme.$SECRET website   # refused
```

## What a template gives

What a new repository would get if you create it from this one with `code.create`: its files, rules, workflows and labels. It also says which workflows wait for a person, and what stays behind.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_template` |
| Command line | `plumbline code template` |
| API | `POST /api/v1/ORGANIZATION/code.template` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository to create one from. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | The commit whose files are copied, which is the last of the default branch. |
| `files` | number | How many files that is. |
| `rules` | list of {title, says} |  |
| `workflows` | list of {name, path, waits_for} |  |
| `labels` | list of text | The labels it offers for tickets. |
| `rules_need_person` | yes or no | Only a person can create a repository from it with its rules. Others leave the rules out. |
| `left_out` | list of text | What stays behind. |

```sh
plumbline code template website
```

## Open archived repository

Lets an archived repository be changed again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_unarchive` |
| Command line | `plumbline code unarchive` |
| API | `POST /api/v1/ORGANIZATION/code.unarchive` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Its name or identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted\|moved |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number | Milliseconds since 1970. |
| `delete_merged` | yes or no | Optional. A branch is deleted by itself once all that is on it has merged. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `forked_from` | text | Optional. The repository this is a copy of, if you can read that. |
| `fix_of` | text | Optional. The name of the repository that this is a private copy of, in which a vulnerability is fixed. What merges here merges there too, and is no longer private then. |
| `moved_to` | {repo, org, name, at} | Optional. Where it is now, if another organization took it over. |
| `doing` | {commit, title, changed_at, failing, open_pulls} | Optional. How it is doing, if you asked for that in a list. Nothing while it is empty. |

```sh
plumbline code unarchive my-website
```

## Take back dismissal

Puts a dismissed vulnerability back among those that need something done. Needs write access.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_undismiss_vulnerability` |
| Command line | `plumbline code undismiss-vulnerability` |
| API | `POST /api/v1/ORGANIZATION/code.undismiss_vulnerability` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `vulnerability` | text | Its `id`, from `code.vulnerabilities`. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text | The first name it was published under, and a code for the package. It stays the same when the version changes. |
| `ecosystem` | crates.io\|npm\|Go\|PyPI\|RubyGems\|Packagist\|NuGet\|Maven |  |
| `package` | text |  |
| `names` | list of text | Under which it was published, such as its CVE number. |
| `advisory` | text | Optional. The advisory of a repository here, by identifier, if that is where it was published. |
| `summary` | text |  |
| `severity` | unknown\|low\|medium\|high\|notice\|critical |  |
| `published` | text | When it was published, as in `2026-12-22T09:45:02Z`. |
| `uses` | list of {version, fixed_in, files} |  |
| `found_at` | number |  |
| `gone_at` | number | Optional. Since when no vulnerable version is used any more. |
| `dismissed` | {by, at, reason} | Optional. |

```sh
plumbline code undismiss-vulnerability shop GHSA-0000-0000-0000   # refused
```

## Unlock file

Lets others change the file again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_unlock_file` |
| Command line | `plumbline code unlock-file` |
| API | `POST /api/v1/ORGANIZATION/code.unlock_file` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `lock` | text | The identifier of the lock. |
| `force` | yes or no | Optional. Also if someone else locked it. Only for those who manage the repository. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `path` | text |  |
| `member` | text |  |
| `at` | number | Milliseconds since 1970. |

```sh
plumbline code unlock-file shop $LOCK
```

## Known vulnerabilities

Published vulnerabilities in the versions of packages that the default branch uses, with the version that fixes each. Compared again every hour with what was published since, and whenever the code changes. Needs write access.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_vulnerabilities` |
| Command line | `plumbline code vulnerabilities` |
| API | `POST /api/v1/ORGANIZATION/code.vulnerabilities` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {repo, id, ecosystem, package, names, advisory, summary, severity, published, uses, found_at, gone_at, dismissed} | Those that need something done come first, the worst before the others. |
| `stands` | list of {ecosystem, at, problem} | How far what is published is known, for each place that packages come from. |
| `checking` | yes or no | Something changed, and is not compared yet. |
| `has_packages` | yes or no | Whether any file names packages. |

```sh
plumbline code vulnerabilities shop
```

## Have a model describe parts

Has the organization's model say what parts of a repository do, from their code. The organization pays for it. What it writes is marked, and replaces nothing that a person wrote. If you know the code, use code.describe_part and say it yourself.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `code_write_descriptions` |
| Command line | `plumbline code write-descriptions` |
| API | `POST /api/v1/ORGANIZATION/code.write_descriptions` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `parts` | list of text | Optional. The folders of the parts to describe, as `code.map` gives them. If left out, those that nobody has described and whose code does not say, and those where what a model wrote is out of date. |

It answers:

| Field | Value | |
|---|---|---|
| `parts` | list of text | The parts that a model describes now. The map shows each as soon as it is there. |

```sh
plumbline code write-descriptions web   # refused
```
