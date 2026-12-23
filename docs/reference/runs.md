<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: runs

Everything that can be done with runs. [The guide](../guide/runs.md) explains how it fits together.

## Cancel run

Stops a run. Its cleanup steps still run.

| Through | Call |
|---|---|
| MCP | `runs_cancel` |
| Command line | `plumbline runs cancel` |
| API | `POST /api/v1/ORGANIZATION/runs.cancel` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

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
plumbline runs cancel $RUN
```

## Why it failed

The likely cause of each failed step, with the log lines, tests and changed files that support it. It is a suggestion and can be wrong.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_explain` |
| Command line | `plumbline runs explain` |
| API | `POST /api/v1/ORGANIZATION/runs.explain` |

It takes:

| Field | Value | |
|---|---|---|
| `base` | text | Optional. The version to look for changes since, such as where the branch began. The one before the run's own, if left out. |
| `run` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `causes` | list of {at, attempt, files, item, kind, lines, step, tests, text} |  |
| `suggestion` | yes or no | Always true: this was worked out from signs, and nobody has confirmed it. |


## Files of a run

The files that the steps of a run left behind, and until when each is kept.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_files` |
| Command line | `plumbline runs files` |
| API | `POST /api/v1/ORGANIZATION/runs.files` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `run` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, at, attempt, file, format, hash, item, media, name, place, run, size, step, until} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline runs files $RUN
```

## Run

One run: what started it, every step with its state and output, what it cost, and the runs it led to.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_get` |
| Command line | `plumbline runs get` |
| API | `POST /api/v1/ORGANIZATION/runs.get` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `at` | number | Pass as `expect` when changing the run. |
| `definition` | {about, inputs, limits, may, name, on, outputs, steps, subject, when} |  |
| `led_to` | list of {about, alarm, asked_by, cases, cause, cleanup_aside, contents, created_at, created_seq, depth, draws, edited, ended_at, has_agent, id, inputs, limits, name, note, output, pause, place, since, started, started_at, state, untrusted, version, worked, workflow} |  |
| `money` | {aside, id, limit, period, place, since, spent} | Optional. What it spent and what is set aside, in millionths of a dollar. |
| `run` | {about, alarm, asked_by, cases, cause, cleanup_aside, contents, created_at, created_seq, depth, draws, edited, ended_at, has_agent, id, inputs, limits, name, note, output, pause, place, since, started, started_at, state, untrusted, version, worked, workflow} |  |
| `steps` | list of {aside, at, attempt, awaits, child, cost, decision, each, ended_at, failures, hold, id, item, items, kind, machines, name, note, offered, output, place, reused_from, run, runner, started_at, state, until} |  |

```sh
plumbline runs get $DOUBT --only run.note
plumbline runs get $RUN --only run.note
plumbline runs get $RUN
```

## Runs

Runs of a workflow or of a place, newest first. Give one of them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_list` |
| Command line | `plumbline runs list` |
| API | `POST /api/v1/ORGANIZATION/runs.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `open` | yes or no | Optional. Only those that have not ended, oldest first. |
| `place` | text | Optional. |
| `workflow` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, alarm, asked_by, cases, cause, cleanup_aside, contents, created_at, created_seq, depth, draws, edited, ended_at, has_agent, id, inputs, limits, name, note, output, pause, place, since, started, started_at, state, untrusted, version, worked, workflow} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline runs list --place team:core --open
```

## Log

What a step wrote, by line. Starts at its first error if asked, and can search.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_log` |
| Command line | `plumbline runs log` |
| API | `POST /api/v1/ORGANIZATION/runs.log` |

It takes:

| Field | Value | |
|---|---|---|
| `at` | number | The step's position, from `runs.get`. |
| `at_error` | yes or no | Optional. Start a little before the first error instead, if there is one. |
| `attempt` | number | Optional. The newest attempt if left out. |
| `from` | number | Optional. The first line to show, counted from 1. |
| `item` | number | Optional. |
| `limit` | number | Optional. At most 5000 lines. 1000 if left out. |
| `run` | text |  |
| `search` | text | Optional. Only lines with this text, or that fit it as a pattern with `*`. Capitals do not matter. |

It answers:

| Field | Value | |
|---|---|---|
| `cut` | yes or no |  |
| `first_error` | number | Optional. |
| `lines` | list of {error, n, text} |  |
| `next` | number | Optional. Ask again from here for more. Absent when the step has ended and this was all of it. |
| `total` | number |  |

```sh
plumbline runs log $RUN 0 --search "warning*"
plumbline runs log $RUN 0 --at-error
```

## Pause run

Stops a run for now. What was being done starts again when it is resumed.

| Through | Call |
|---|---|
| MCP | `runs_pause` |
| Command line | `plumbline runs pause` |
| API | `POST /api/v1/ORGANIZATION/runs.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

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
plumbline runs pause $RUN
```

## Say what happened

For a step whose result nobody knows, such as an interrupted call: records whether it was done, so the run can go on.

| Through | Call |
|---|---|
| MCP | `runs_record_step` |
| Command line | `plumbline runs record-step` |
| API | `POST /api/v1/ORGANIZATION/runs.record_step` |

It takes:

| Field | Value | |
|---|---|---|
| `at` | number | The step's position, from `runs.get`. |
| `done` | yes or no |  |
| `item` | number | Optional. |
| `run` | text |  |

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
plumbline runs record-step $DOUBT 0 true
```

## Run again

Makes a new run like a finished one, from the start or only from what did not succeed. The first run's record does not change.

| Through | Call |
|---|---|
| MCP | `runs_rerun` |
| Command line | `plumbline runs rerun` |
| API | `POST /api/v1/ORGANIZATION/runs.rerun` |

It takes:

| Field | Value | |
|---|---|---|
| `from_failed` | yes or no | Optional. Keep the results of the steps that succeeded. |
| `run` | text |  |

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
AGAIN=$(plumbline runs rerun $RUN --from-failed --only id)
```

## Resume run

Lets a paused run go on from where it was.

| Through | Call |
|---|---|
| MCP | `runs_resume` |
| Command line | `plumbline runs resume` |
| API | `POST /api/v1/ORGANIZATION/runs.resume` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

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
plumbline runs resume $RUN
```
