<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: code

Everything that can be done with code. [The guide](../guide/code.md) explains how it fits together.

## Who wrote each line

For each line of a file, the commit that wrote it, also where the file has moved since.

Changes nothing.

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

```sh
plumbline code blame web --at cakes --path shop/menu.toml
```

## Branches

A repository's branches, by name, with the commit each is at.

Changes nothing.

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
| `items` | list of {name, commit, default, protected, moved_by, moved_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code branches web --starting release/
plumbline code branches web
```

## Commit

One commit: its message, who wrote it, and which files it changed.

Changes nothing.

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
| `changes` | {files, total} | Against its first parent. |
| `branches` | list of text | Branches that are exactly here now. |

```sh
plumbline code commit web $LAST
```

## Lines changed by a commit

The lines of one file that a commit changed, against its first parent.

Changes nothing.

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
```

## Compare

What one branch, tag or commit has that another does not: commits, and the files that differ.

Changes nothing.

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

## New repository

Creates an empty repository, with you managing it. Push to it with Git, or add files here.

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
| `default_branch` | text | Optional. `main` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `description` | text |  |
| `default_branch` | text |  |
| `state` | active\|archived\|deleted |  |
| `created_by` | text |  |
| `created_at` | number | Milliseconds since 1970. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |

```sh
plumbline code create web --description "The shop's website" --visibility private
REPO=$(plumbline code create web --visibility private --only id)
WEB=$(plumbline code create web --visibility private --only id)
```

## Changed lines

The lines of one file that differ between two branches, tags or commits.

Changes nothing.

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

## File

One file at a branch, tag or commit, with its text.

Changes nothing.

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

```sh
plumbline code file web --path shop/prices.toml
```

## All files

The paths of all files under a folder at a branch, tag or commit.

Changes nothing.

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

## Move branches

Creates, moves or deletes branches and tags, to commits that are already in the repository. The rules for each branch apply, as with git push.

Has consequences that are hard to undo. Preview it first.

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

## Remove branch rule

Ends a rule. The branches it covered can then change without it. What it said stays on record.

Has consequences that are hard to undo. Preview it first.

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

```sh
plumbline code remove-rule web $RULE
```

## Repositories

The repositories you can read, by name.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `code_repositories` |
| Command line | `plumbline code repositories` |
| API | `POST /api/v1/ORGANIZATION/code.repositories` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, description, default_branch, state, created_by, created_at, visibility, access, empty} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code repositories
```

## Repository

One repository: its settings, who can see it, and what you can do in it.

Changes nothing.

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
| `state` | active\|archived\|deleted |  |
| `created_by` | text |  |
| `created_at` | number | Milliseconds since 1970. |
| `visibility` | public\|organization\|private\|sealed |  |
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `empty` | yes or no | Whether anything has been pushed yet. |

```sh
plumbline code repository web
```

## Rule history

Every version of a branch rule, oldest first, with who set it and when.

Changes nothing.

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
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, evidence, approvals, review, method, linear, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |

```sh
plumbline code rule-history web $RULE
```

## Branch rules

What has to be true before branches change: who can push, checks, approvals, evidence, and the merge queue.

Changes nothing.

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
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, evidence, approvals, review, method, linear, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |

```sh
plumbline code rules web --branch main
```

## Set branch rule

Adds a rule for branches, or changes one. All rules that cover a branch apply together. Every change is recorded.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `code_set_rule` |
| Command line | `plumbline code set-rule` |
| API | `POST /api/v1/ORGANIZATION/code.set_rule` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text | Optional. The rule to change. A new one, if left out. |
| `rule` | {pattern, report_only, push, queue, checks, evidence, approvals, review, method, linear, allow_rewrite, allow_delete, bypass} |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `version` | number | Goes up by one with each change. |
| `pattern` | text | The branches it covers: a name, or a pattern such as `release/*`. |
| `report_only` | yes or no | Optional. Say what it would have refused, and refuse nothing. |
| `push` | managers\|writers\|{only}\|nobody | Optional. |
| `queue` | yes or no | Optional. The merge queue is the only way in. |
| `checks` | list of text | Optional. Checks that have to pass on exactly the contents the branch would have. |
| `evidence` | list of {paths, at_least} | Optional. |
| `approvals` | number | Optional. How many approvals a pull request needs. |
| `review` | {agents, same_sponsor, not_by_askers, keep, threads, allow_untrusted} | Optional. |
| `method` | merge\|squash\|rebase | Optional. Left out: squash where merge commits are not allowed, and a merge commit elsewhere. Where several rules say, the one set last counts. |
| `linear` | yes or no | Optional. No merge commits. |
| `allow_rewrite` | yes or no | Optional. Let a push take commits off the branch. |
| `allow_delete` | yes or no | Optional. |
| `bypass` | list of {member}\|{team} | Optional. Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. |
| `set_by` | text |  |
| `set_at` | number | Milliseconds since 1970. |
| `removed` | yes or no | Optional. This version ended the rule. |

```sh
plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 2, "report_only": true}' --id $RULE
RULE=$(plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 1}' --only id)
plumbline code set-rule web '{"pattern": "main", "queue": true, "checks": ["test"]}'
```

## Tags

A repository's tags, by name.

Changes nothing.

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
| `items` | list of {name, target, moved_by, moved_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code tags web
```
