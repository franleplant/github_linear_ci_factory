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
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, evidence, approvals, linear, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |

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
| `rules` | list of {id, repo, version, pattern, report_only, push, queue, checks, evidence, approvals, linear, allow_rewrite, allow_delete, bypass, set_by, set_at, removed} |  |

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
| `rule` | {pattern, report_only, push, queue, checks, evidence, approvals, linear, allow_rewrite, allow_delete, bypass} |  |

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
