<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: workflows

Everything that can be done with workflows. [The guide](../guide/workflows.md) explains how it fits together.

## Accept workflow

Accepts a change to a workflow in a repository that lets it do more than before. Until then the earlier version runs.

| Through | Call |
|---|---|
| MCP | `workflows_accept` |
| Command line | `plumbline workflows accept` |
| API | `POST /api/v1/ORGANIZATION/workflows.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `version` | number | Exactly the version you looked at. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `id` | text |  |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `missed` | number | Events that matched while it was paused. |
| `name` | text |  |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `place` | text | The team, repository or organization it belongs to. |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |


## Check a workflow

Finds the mistakes in a workflow's text without saving it, and says in words what it could do.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_check` |
| Command line | `plumbline workflows check` |
| API | `POST /api/v1/ORGANIZATION/workflows.check` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `text` | text | The workflow in TOML. |

It answers:

| Field | Value | |
|---|---|---|
| `abilities` | list of text | What it could do if it were turned on. |
| `definition` | {about, inputs, limits, may, name, on, outputs, steps, subject, when} | Optional. The same workflow as data, if the text could be read. |
| `problems` | list of {field, line, message, step} |  |

```sh
plumbline workflows check team:core - < follow-up.toml
```

## Workflow

One workflow: its text, the same as data, what it may do, and what it may do in words.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_get` |
| Command line | `plumbline workflows get` |
| API | `POST /api/v1/ORGANIZATION/workflows.get` |

It takes:

| Field | Value | |
|---|---|---|
| `version` | number | Optional. The current one if left out. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `abilities` | list of text |  |
| `next_at` | number | Optional. When its next schedule is due, if it has one and is on. |
| `version` | {at, by, definition, number, place, text, workflow} |  |
| `workflow` | {about, created_at, created_by, id, latest, listens, missed, name, owner, path, place, status, version} |  |

```sh
plumbline workflows get $FLOW --version 1
```

## What it considered

The events a workflow looked at, newest first, with the run each started or the reason it did not.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_history` |
| Command line | `plumbline workflows history` |
| API | `POST /api/v1/ORGANIZATION/workflows.history` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `missed` | yes or no | Optional. Only events missed while it was paused and not replayed yet, oldest first. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {at, event, id, outcome, place, replayed, seq, workflow} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
MISSED=$(plumbline workflows history $FLOW --missed --only items.0.id)
plumbline workflows history $FLOW
```

## Workflows in code

The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_in_code` |
| Command line | `plumbline workflows in-code` |
| API | `POST /api/v1/ORGANIZATION/workflows.in_code` |

It takes:

| Field | Value | |
|---|---|---|
| `branch` | text | Optional. Also what this branch says differently. |
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `files` | list of {path, problem, repo, waits, workflow} |  |
| `on_branch` | list of {branch, by, path, repo, version, widens, workflow} |  |


## Workflows

The workflows of a team, a repository or the organization, by name.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_list` |
| Command line | `plumbline workflows list` |
| API | `POST /api/v1/ORGANIZATION/workflows.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `place` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, created_at, created_by, id, latest, listens, missed, name, owner, path, place, status, version} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows list team:core
```

## Pause workflow

Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed.

| Through | Call |
|---|---|
| MCP | `workflows_pause` |
| Command line | `plumbline workflows pause` |
| API | `POST /api/v1/ORGANIZATION/workflows.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `id` | text |  |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `missed` | number | Events that matched while it was paused. |
| `name` | text |  |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `place` | text | The team, repository or organization it belongs to. |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |

```sh
plumbline workflows pause $FLOW
```

## Receive a web request

For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account.

| Through | Call |
|---|---|
| MCP | `workflows_receive` |
| Command line | `plumbline workflows receive` |
| API | `POST /api/v1/ORGANIZATION/workflows.receive` |

It takes:

| Field | Value | |
|---|---|---|
| `body` | text | The request's body, exactly as it was signed. At most 64 KB. |
| `name` | text | The name of the request in the workflow. |
| `signature` | text | HMAC-SHA256 of the body with the shared secret, in hexadecimal, with or without `sha256=`. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `received` | yes or no | Whether a run started, or why not, is for those who can see the workflow. |

```sh
plumbline workflows receive $HOOK deployed '{"version": "1.4"}' $SIGNATURE
```

## Remove workflow

Removes a workflow and stops its runs. The record of its runs is kept.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `workflows_remove` |
| Command line | `plumbline workflows remove` |
| API | `POST /api/v1/ORGANIZATION/workflows.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

```sh
plumbline workflows remove $FLOW
```

## Replay event

Starts a workflow on purpose from an event it considered before, such as one it missed while paused.

| Through | Call |
|---|---|
| MCP | `workflows_replay` |
| Command line | `plumbline workflows replay` |
| API | `POST /api/v1/ORGANIZATION/workflows.replay` |

It takes:

| Field | Value | |
|---|---|---|
| `considered` | text | The identifier from the workflow's history. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text | Runs about the same subject take turns. |
| `alarm` | number | Optional. When it next looks at its own time limits. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `cases` | list of {seed, step, test} | Optional. Failures of earlier runs that this one has to try again. |
| `cause` | {by, event, member, repeats, replays, run} |  |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `contents` | {commit, repo} | Optional. The contents its checks speak about. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `depth` | number | How many runs led to this one. |
| `draws` | list of text | The budgets it draws on, its own first. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `ended_at` | number | Optional. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `id` | text |  |
| `inputs` | JSON |  |
| `limits` | {at_once, dollars, minutes, overlap, paused_hours, per_hour} |  |
| `name` | text |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `pause` | {at, by, cause, until, was_cancelling} | Optional. |
| `place` | text |  |
| `since` | number | Optional. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `started_at` | number | Optional. |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `version` | number |  |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `workflow` | text |  |

```sh
plumbline workflows replay $MISSED
```

## Save workflow

Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on.

| Through | Call |
|---|---|
| MCP | `workflows_save` |
| Command line | `plumbline workflows save` |
| API | `POST /api/v1/ORGANIZATION/workflows.save` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Where to create it, such as `team:core`. It cannot be moved later. |
| `text` | text | The workflow in TOML. `workflows.check` says what is wrong with it, if anything. |
| `workflow` | text | Optional. Leave out to create one. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `id` | text |  |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `missed` | number | Events that matched while it was paused. |
| `name` | text |  |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `place` | text | The team, repository or organization it belongs to. |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |

```sh
HOOK=$(plumbline workflows save --place team:core - --only id < deployed.toml)
plumbline workflows save --workflow $FLOW - < follow-up.toml
FLOW=$(plumbline workflows save --place team:core - --only id < follow-up.toml)
```

## Start

Starts a workflow by hand with values for its inputs, if the workflow allows that.

| Through | Call |
|---|---|
| MCP | `workflows_start` |
| Command line | `plumbline workflows start` |
| API | `POST /api/v1/ORGANIZATION/workflows.start` |

It takes:

| Field | Value | |
|---|---|---|
| `contents` | {commit, repo} | Optional. The exact version its checks are about, if it has any. |
| `inputs` | JSON | Optional. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text | Runs about the same subject take turns. |
| `alarm` | number | Optional. When it next looks at its own time limits. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `cases` | list of {seed, step, test} | Optional. Failures of earlier runs that this one has to try again. |
| `cause` | {by, event, member, repeats, replays, run} |  |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `contents` | {commit, repo} | Optional. The contents its checks speak about. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `depth` | number | How many runs led to this one. |
| `draws` | list of text | The budgets it draws on, its own first. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `ended_at` | number | Optional. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `id` | text |  |
| `inputs` | JSON |  |
| `limits` | {at_once, dollars, minutes, overlap, paused_hours, per_hour} |  |
| `name` | text |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `pause` | {at, by, cause, until, was_cancelling} | Optional. |
| `place` | text |  |
| `since` | number | Optional. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `started_at` | number | Optional. |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `version` | number |  |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `workflow` | text |  |

```sh
RUN=$(plumbline workflows start $FLOW --inputs '{"what": "the new checkout"}' --only id)
plumbline workflows start $FLOW
RUN=$(plumbline workflows start $FLOW --only id)
```

## Take over

Makes you accountable for a workflow. From then on it can do no more than you can.

| Through | Call |
|---|---|
| MCP | `workflows_take_over` |
| Command line | `plumbline workflows take-over` |
| API | `POST /api/v1/ORGANIZATION/workflows.take_over` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `id` | text |  |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `missed` | number | Events that matched while it was paused. |
| `name` | text |  |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `place` | text | The team, repository or organization it belongs to. |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |

```sh
plumbline workflows take-over $FLOW
```

## Turn on

Lets a workflow start runs. Whoever first turns it on becomes accountable for it.

| Through | Call |
|---|---|
| MCP | `workflows_turn_on` |
| Command line | `plumbline workflows turn-on` |
| API | `POST /api/v1/ORGANIZATION/workflows.turn_on` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `id` | text |  |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `missed` | number | Events that matched while it was paused. |
| `name` | text |  |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `place` | text | The team, repository or organization it belongs to. |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |

```sh
plumbline workflows turn-on $HOOK
plumbline workflows turn-on $FLOW
plumbline workflows turn-on $TELL
```

## Versions

Every saved version of a workflow, oldest first. To restore one, save its text again.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_versions` |
| Command line | `plumbline workflows versions` |
| API | `POST /api/v1/ORGANIZATION/workflows.versions` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {at, by, number} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows versions $FLOW
```

## Why it did or did not start

For one event, given by its log position: which workflows considered it, and what stopped each that did not run.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_why` |
| Command line | `plumbline workflows why` |
| API | `POST /api/v1/ORGANIZATION/workflows.why` |

It takes:

| Field | Value | |
|---|---|---|
| `seq` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `considered` | list of {at, event, id, outcome, place, replayed, seq, workflow} |  |

```sh
plumbline workflows why 12
```
