<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: deployments

Everything that can be done with deployments. [The guide](../guide/deployments.md) explains how it fits together.

## Approve deployment

Approves or refuses exactly this deployment: its version, its target, and the parts it goes out in.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `deployments_approve` |
| Command line | `plumbline deployments approve` |
| API | `POST /api/v1/ORGANIZATION/deployments.approve` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `commit` | text | The commit you looked at. Refused if the deployment is of another one. |
| `approve` | yes or no |  |
| `why` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments approve $URGENT $FIRST true   # refused
```

## Deployment

One deployment: what it changes, how far it is, who approved it, and what it would go back to.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `deployments_get` |
| Command line | `plumbline deployments get` |
| API | `POST /api/v1/ORGANIZATION/deployments.get` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `deployment` | {id, place, target, state, note, reason, hurried, taken_back_by, run, at, step, workflow, version, name, contents, asked_by, parts, done, next, not_before, doing, runs, urgent, approvals, previous, created_at, created_seq, began_at, live_at, ended_at, failed_at, given} |  |
| `previous` | {id, place, target, state, note, reason, hurried, taken_back_by, run, at, step, workflow, version, name, contents, asked_by, parts, done, next, not_before, doing, runs, urgent, approvals, previous, created_at, created_seq, began_at, live_at, ended_at, failed_at, given} | Optional. What it would go back to. |
| `commits` | list of text | The commits that it brings, newest first, since the version that was live before. Empty for those who cannot read the code. |
| `brings` | list of {pull, tickets, title, by, is_risky, because, wanted} | The pull requests those commits came from, and the tickets that they closed. |
| `undoes` | list of text | Commits of the live version that it does not have, so that it would undo them. |
| `approvals_needed` | number |  |
| `can_approve` | yes or no |  |

```sh
plumbline deployments get $DEPLOYMENT
```

## Deployments

The deployments to a target, newest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `deployments_list` |
| Command line | `plumbline deployments list` |
| API | `POST /api/v1/ORGANIZATION/deployments.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `target` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, target, state, note, reason, hurried, taken_back_by, run, at, step, workflow, version, name, contents, asked_by, parts, done, next, not_before, doing, runs, urgent, approvals, previous, created_at, created_seq, began_at, live_at, ended_at, failed_at, given} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
URGENT=$(plumbline deployments list team:core production --only items.0.id)
NEWER=$(plumbline deployments list team:core production --only items.0.id)
DEPLOYMENT=$(plumbline deployments list team:core production --only items.0.id)
```

## Pause deployment

Stops a deployment from going further. The part that has begun is finished.

| Through | Call |
|---|---|
| MCP | `deployments_pause` |
| Command line | `plumbline deployments pause` |
| API | `POST /api/v1/ORGANIZATION/deployments.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `why` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments pause $DEPLOYMENT "Orders look slow."
```

## Promote deployment

Goes on to everyone now, without the parts and the waiting between.

| Through | Call |
|---|---|
| MCP | `deployments_promote` |
| Command line | `plumbline deployments promote` |
| API | `POST /api/v1/ORGANIZATION/deployments.promote` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments promote $DEPLOYMENT
```

## Put deployment first

Puts an urgent deployment ahead of the others that wait. One that waits for approval steps back in line.

| Through | Call |
|---|---|
| MCP | `deployments_put_first` |
| Command line | `plumbline deployments put-first` |
| API | `POST /api/v1/ORGANIZATION/deployments.put_first` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `why` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments put-first $URGENT "It repairs the checkout."
```

## Where it is live

Whether a merged pull request, or what closed a ticket, runs in production yet, and which deployment brought it there.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `deployments_reach` |
| Command line | `plumbline deployments reach` |
| API | `POST /api/v1/ORGANIZATION/deployments.reach` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | A pull request or a ticket, such as `pull:12` or `ticket:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `places` | list of {place, target, state, deployment, at} | Where people depend on the code that it changed. Empty if it is not merged, or if that code is deployed nowhere that counts as production. |

```sh
plumbline deployments reach ticket:$DONE
```

## Report health

Tells a deployment that is on its way or live whether it is healthy, for services that watch it. If it is not, it is paused or rolled back, as its workflow says.

| Through | Call |
|---|---|
| MCP | `deployments_report` |
| Command line | `plumbline deployments report` |
| API | `POST /api/v1/ORGANIZATION/deployments.report` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `healthy` | yes or no |  |
| `note` | text | Optional. What is wrong. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments report $DEPLOYMENT true
```

## Resume deployment

Lets a paused deployment go on. If it was paused because something failed, that is tried again.

| Through | Call |
|---|---|
| MCP | `deployments_resume` |
| Command line | `plumbline deployments resume` |
| API | `POST /api/v1/ORGANIZATION/deployments.resume` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments resume $DEPLOYMENT
```

## Roll back deployment

Restores the version that was live before this deployment.

| Through | Call |
|---|---|
| MCP | `deployments_roll_back` |
| Command line | `plumbline deployments roll-back` |
| API | `POST /api/v1/ORGANIZATION/deployments.roll_back` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `why` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments roll-back $NEWER "Orders fail."
```

## Withdraw deployment

Takes a deployment that has not begun out of the line.

| Through | Call |
|---|---|
| MCP | `deployments_withdraw` |
| Command line | `plumbline deployments withdraw` |
| API | `POST /api/v1/ORGANIZATION/deployments.withdraw` |

It takes:

| Field | Value | |
|---|---|---|
| `deployment` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `target` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |
| `note` | text | Optional. In words, what it waits for or why it ended. |
| `reason` | text | Optional. Why it went back, or did not finish. |
| `hurried` | yes or no | Optional. Someone said that it goes to everyone without waiting between its parts. |
| `taken_back_by` | {member, client, run} | Optional. Whoever took it back by hand. Absent if it went back by itself. |
| `run` | text | The run and the step that asked for it. |
| `at` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `name` | text |  |
| `contents` | {repo, commit} |  |
| `asked_by` | {member, client, run} | The person or agent behind it. |
| `parts` | list of number | The parts it goes out in, in percent. |
| `done` | number | How many of them are out and healthy. |
| `next` | part\|health\|back | What it does next, unless something is being done. |
| `not_before` | number | Optional. Not before then. |
| `doing` | text | Optional. The run that carries out the current part. |
| `runs` | list of {run, phase, percent} | Optional. Every run that it started, in order. |
| `urgent` | yes or no |  |
| `approvals` | list of {by, at, approved, why} | Optional. |
| `previous` | text | Optional. What was live when this one began, and what it can go back to. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `began_at` | number | Optional. |
| `live_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `failed_at` | number | Optional. Since when it is paused because something failed. Absent when it goes on. |
| `given` | JSON | What the steps before it gave, for its commands. Going back to it needs the same again. |

```sh
plumbline deployments withdraw $URGENT
```
