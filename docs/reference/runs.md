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
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, member, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, until, was_cancelling} | Optional. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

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
| `run` | text |  |
| `base` | text | Optional. The version to look for changes since, such as where the branch began. The one before the run's own, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `suggestion` | yes or no | Always true: this was worked out from signs, and nobody has confirmed it. |
| `causes` | list of {at, item, attempt, step, kind, text, lines, files, tests} |  |

```sh
plumbline runs explain $RUN
```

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
| `run` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {file, run, at, item, attempt, step, place, name, media, size, hash, format, about, until} |  |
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
| `run` | {id, cases, workflow, version, place, name, state, note, cause, about, contents, inputs, output, depth, asked_by, audience, within, untrusted, edited, rehearsal, started, pause, created_at, created_seq, started_at, ended_at, worked, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `steps` | list of {run, at, item, place, id, name, kind, state, note, each, items, attempt, failures, offered, machines, size, also_pays, hold, runner, started_at, ended_at, until, output, awaits, child, rest, decision, aside, cost, reused_from} |  |
| `definition` | {name, about, on, when, inputs, subject, limits, may, steps, outputs} |  |
| `money` | {id, place, limit, spent, aside, period, since} | Optional. What it spent and what is set aside, in millionths of a dollar. |
| `led_to` | list of {id, cases, workflow, version, place, name, state, note, cause, about, contents, inputs, output, depth, asked_by, audience, within, untrusted, edited, rehearsal, started, pause, created_at, created_seq, started_at, ended_at, worked, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `hidden` | yes or no | The run read something you cannot, so what its steps put out is left out here. |
| `at` | number | Pass as `expect` when changing the run. |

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
| `workflow` | text | Optional. |
| `place` | text | Optional. |
| `open` | yes or no | Optional. Only those that have not ended, oldest first. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, cases, workflow, version, place, name, state, note, cause, about, contents, inputs, output, depth, asked_by, audience, within, untrusted, edited, rehearsal, started, pause, created_at, created_seq, started_at, ended_at, worked, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline runs list --place team:core --open
RUN=$(plumbline runs list --place repo:$WEB --only items.0.id)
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
| `run` | text |  |
| `at` | number | The step's position, from `runs.get`. |
| `item` | number | Optional. |
| `attempt` | number | Optional. The newest attempt if left out. |
| `from` | number | Optional. The first line to show, counted from 1. |
| `at_error` | yes or no | Optional. Start a little before the first error instead, if there is one. |
| `search` | text | Optional. Only lines with this text, or that fit it as a pattern with `*`. Capitals do not matter. |
| `limit` | number | Optional. At most 5000 lines. 1000 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `lines` | list of {n, text, error} |  |
| `total` | number |  |
| `first_error` | number | Optional. |
| `next` | number | Optional. Ask again from here for more. Absent when the step has ended and this was all of it. |
| `cut` | yes or no |  |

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
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, member, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, until, was_cancelling} | Optional. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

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
| `run` | text |  |
| `at` | number | The step's position, from `runs.get`. |
| `item` | number | Optional. |
| `done` | yes or no |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, member, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, until, was_cancelling} | Optional. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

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
| `run` | text |  |
| `from_failed` | yes or no | Optional. Keep the results of the steps that succeeded. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, member, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, until, was_cancelling} | Optional. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
AGAIN=$(plumbline runs rerun $RUN --from-failed --only id)
plumbline runs rerun $RUN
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
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, member, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, until, was_cancelling} | Optional. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline runs resume $RUN
```
