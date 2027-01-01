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
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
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
| `run` | {id, cases, deploys, behind, trial, workflow, version, place, name, state, note, cause, about, ahead, contents, inputs, output, partly, depth, asked_by, answers, audience, within, under, untrusted, began_untrusted, edited, rehearsal, started, pause, stands, created_at, created_seq, started_at, ended_at, worked, waited, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `steps` | list of {run, at, item, place, id, name, kind, state, note, each, items, attempt, failures, offered, offered_at, machines, size, also_pays, hold, runner, started_at, ended_at, directly, reached, until, output, awaits, child, deployment, door, rest, stood, decision, aside, cost, reused_from, would} |  |
| `definition` | {name, about, help, on, when, inputs, subject, limits, may, environments, steps, outputs} |  |
| `money` | {id, place, limit, spent, aside, period, since, told, extra, first} | Optional. What it spent and what is set aside, in millionths of a dollar. |
| `led_to` | list of {id, cases, deploys, behind, trial, workflow, version, place, name, state, note, cause, about, ahead, contents, inputs, output, partly, depth, asked_by, answers, audience, within, under, untrusted, began_untrusted, edited, rehearsal, started, pause, stands, created_at, created_seq, started_at, ended_at, worked, waited, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `led_by` | list of {run, name} | The runs that led to this one, the first of them first. |
| `hidden` | yes or no | The run read something you cannot, so what its steps put out is left out here. |
| `at` | number | Pass as `expect` when changing the run. |

```sh
plumbline runs get $DOUBT --only run.note
plumbline runs get $RUN --only run.note
plumbline runs get $RUN
```

## Who can fix it

The workflows that let an agent look at a run that failed. Start one with workflows.start, and give it the run's identifier as the input called run.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_helpers` |
| Command line | `plumbline runs helpers` |
| API | `POST /api/v1/ORGANIZATION/runs.helpers` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, owner, name, about, status, version, latest, reviewed, waits, path, of_agent, listens, everywhere, uses, shared, held, paused_by, repairs, missed, created_at, created_by} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline runs helpers $RUN
```

## Runs

Runs of a workflow or of a place, newest first. All that you can see, if you name neither.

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
| `items` | list of {id, cases, deploys, behind, trial, workflow, version, place, name, state, note, cause, about, ahead, contents, inputs, output, partly, depth, asked_by, answers, audience, within, under, untrusted, began_untrusted, edited, rehearsal, started, pause, stands, created_at, created_seq, started_at, ended_at, worked, waited, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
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

## What a run made

The tickets, pull requests, messages and other things that a run made or changed, as far as you can see them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `runs_made` |
| Command line | `plumbline runs made` |
| API | `POST /api/v1/ORGANIZATION/runs.made` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, subject, place, new, did, at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline runs made $RUN
```

## Open terminal

Opens a terminal in the environment of a step that has ended: the same image, code, files and services, but none of its secrets. Who opens it, and when, is recorded.

| Through | Call |
|---|---|
| MCP | `runs_open_terminal` |
| Command line | `plumbline runs open-terminal` |
| API | `POST /api/v1/ORGANIZATION/runs.open_terminal` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position, from `runs.get`. |
| `item` | number | Optional. |
| `minutes` | number | Optional. How long it stays open. 30 if left out, and 240 at most. |
| `command_first` | yes or no | Optional. Runs the step's command first, so that what it left behind can be looked at. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
TERMINAL=$(plumbline runs open-terminal $RUN 0 --minutes 20 --only id)
```

## Pause run

Stops a run for now. The machine of an agent in it holds still with its files for up to two hours, and the agent goes on there when the run is resumed. After that, and for every other step, what was being done starts again on a new machine.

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
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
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

A person has to confirm it with their own sign-in.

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
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline runs record-step $DOUBT 0 true   # refused, so do it on its page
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
| `changed` | yes or no | Optional. Go by the workflow as it is now, once someone repaired it, and not as it was then. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline runs rerun $RUN --from-failed --changed
AGAIN=$(plumbline runs rerun $RUN --from-failed --only id)
plumbline runs rerun $RUN
```

## Resume run

Lets a paused run go on from where it was. If something else keeps it paused too, it goes on once that is gone, and the answer says what it is.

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
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline runs resume $RUN
```
