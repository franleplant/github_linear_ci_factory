<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: code

Everything that can be done with code. [The guide](../guide/code.md) explains how it fits together.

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
| `after` | text | Optional. |
| `repo` | text |  |
| `starting` | text | Optional. Only names that start with this. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {commit, default, moved_at, moved_by, name, protected} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code branches web --starting release/
plumbline code branches web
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
| `default_branch` | text | Optional. `main` if left out. |
| `description` | text | Optional. |
| `name` | text | Such as `payments`. Used in its address. |
| `visibility` | public\|organization\|private\|sealed | Optional. Who can read it without being invited. `organization` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `created_at` | number | Milliseconds since 1970. |
| `created_by` | text |  |
| `default_branch` | text |  |
| `description` | text |  |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `state` | active\|archived\|deleted |  |
| `visibility` | public\|organization\|private\|sealed |  |

```sh
plumbline code create web --description "The shop's website" --visibility private
REPO=$(plumbline code create web --visibility private --only id)
plumbline code create web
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
| `all_or_nothing` | yes or no | Optional. Make all of the moves or none. Otherwise each one is made or refused by itself. |
| `moves` | list of {from, name, to} | At most 1,000. |
| `received` | text | Optional. New commits that a `git push` just brought. Leave it out. |
| `repo` | text |  |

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
| `id` | text |  |
| `repo` | text |  |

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
| `items` | list of {access, created_at, created_by, default_branch, description, empty, id, name, state, visibility} |  |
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
| `access` | none\|read\|write\|manage | Your own level: `read`, `write` or `manage`. |
| `created_at` | number | Milliseconds since 1970. |
| `created_by` | text |  |
| `default_branch` | text |  |
| `description` | text |  |
| `empty` | yes or no | Whether anything has been pushed yet. |
| `id` | text | Never changes, unlike the name. |
| `name` | text |  |
| `state` | active\|archived\|deleted |  |
| `visibility` | public\|organization\|private\|sealed |  |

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
| `id` | text |  |
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `rules` | list of {allow_delete, allow_rewrite, approvals, bypass, checks, evidence, id, linear, pattern, push, queue, removed, repo, report_only, set_at, set_by, version} |  |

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
| `branch` | text | Optional. Only the rules that cover this branch. |
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `rules` | list of {allow_delete, allow_rewrite, approvals, bypass, checks, evidence, id, linear, pattern, push, queue, removed, repo, report_only, set_at, set_by, version} |  |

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
| `id` | text | Optional. The rule to change. A new one, if left out. |
| `repo` | text |  |
| `rule` | {allow_delete, allow_rewrite, approvals, bypass, checks, evidence, linear, pattern, push, queue, report_only} |  |

It answers:

| Field | Value | |
|---|---|---|
| `allow_delete` | yes or no | Optional. |
| `allow_rewrite` | yes or no | Optional. Let a push take commits off the branch. |
| `approvals` | number | Optional. How many approvals a pull request needs. |
| `bypass` | list of {member}\|{team} | Optional. Who may merge without the approvals or evidence, or ahead of others in the queue, giving a reason. Nobody can merge without the checks. |
| `checks` | list of text | Optional. Checks that have to pass on exactly the contents the branch would have. |
| `evidence` | list of {at_least, paths} | Optional. |
| `id` | text |  |
| `linear` | yes or no | Optional. No merge commits. |
| `pattern` | text | The branches it covers: a name, or a pattern such as `release/*`. |
| `push` | managers\|writers\|{only}\|nobody | Optional. |
| `queue` | yes or no | Optional. The merge queue is the only way in. |
| `removed` | yes or no | Optional. This version ended the rule. |
| `repo` | text |  |
| `report_only` | yes or no | Optional. Say what it would have refused, and refuse nothing. |
| `set_at` | number | Milliseconds since 1970. |
| `set_by` | text |  |
| `version` | number | Goes up by one with each change. |

```sh
plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 2, "report_only": true}' --id $RULE
RULE=$(plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 1}' --only id)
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
| `after` | text | Optional. |
| `repo` | text |  |
| `starting` | text | Optional. Only names that start with this. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {moved_at, moved_by, name, target} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline code tags web
```
