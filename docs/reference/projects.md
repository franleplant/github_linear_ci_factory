<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: projects

Everything that can be done with projects. [The guide](../guide/projects.md) explains how it fits together.

## New project

Creates a project for one or more teams, with a goal and, if you like, dates, milestones, and projects that come first.

| Through | Call |
|---|---|
| MCP | `projects_create` |
| Command line | `plumbline projects create` |
| API | `POST /api/v1/ORGANIZATION/projects.create` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `teams` | list of text | The team that leads it first, then others that work on it. |
| `goal` | text | Optional. |
| `lead` | text | Optional. The person who leads it. They can change it from then on, if whoever names them may give access. |
| `state` | active\|paused\|done\|cancelled\|planned | Optional. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `target` | text | Optional. `YYYY-MM-DD`. |
| `milestones` | list of {id, name, date} | Optional. All of its milestones. Those with a known identifier keep their tickets. |
| `initiative` | text | Optional. |
| `after` | list of text | Optional. All the projects that have to be done before this one can be. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `goal` | text | What should be true when it is done. |
| `teams` | list of text | The teams that work on it, the one that leads it first. |
| `lead` | text | Optional. |
| `state` | active\|paused\|done\|cancelled\|planned |  |
| `start` | text | Optional. |
| `target` | text | Optional. |
| `milestones` | list of {id, name, date} |  |
| `initiative` | text | Optional. The larger goal it serves. |
| `after` | list of text | Projects that have to be done before this one can be. |
| `health` | on_track\|at_risk\|off_track | Optional. From the latest update. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_at` | number |  |
| `ended_at` | number | Optional. |
| `state_by` | {member, client, run} | Optional. Who set its state, and when. Absent if nobody has since it was created. |
| `state_at` | number | Optional. |
| `wanted` | number | Optional. How many customers want it. |
| `origin` | {hash, untrusted} |  |

```sh
NEXT=$(plumbline projects create "Checkout in the app" --teams core --after $PROJECT --only id)
PROJECT=$(plumbline projects create "Faster checkout" --teams core --goal "Paying takes one page" --target 2030-06-28 --milestones '[{"name": "Try it with ten shops", "date": "2030-05-31"}]' --only id)
PROJECT=$(plumbline projects create "Pay by card" --teams core --goal "People anywhere can pay by card" --only id)
```

## Edit project

Changes what you give and leaves the rest. Tickets in a milestone that you leave out stay in the project.

| Through | Call |
|---|---|
| MCP | `projects_edit` |
| Command line | `plumbline projects edit` |
| API | `POST /api/v1/ORGANIZATION/projects.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `name` | text | Optional. |
| `teams` | list of text | Optional. All of its teams, the one that leads it first. |
| `goal` | text | Optional. |
| `lead` | text | Optional. The person who leads it. They can change it from then on, if whoever names them may give access. |
| `state` | active\|paused\|done\|cancelled\|planned | Optional. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `target` | text | Optional. `YYYY-MM-DD`. |
| `milestones` | list of {id, name, date} | Optional. All of its milestones. Those with a known identifier keep their tickets. |
| `initiative` | text | Optional. |
| `after` | list of text | Optional. All the projects that have to be done before this one can be. |
| `clear` | list of text | Optional. Fields to empty: `lead`, `start`, `target`, `initiative`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `goal` | text | What should be true when it is done. |
| `teams` | list of text | The teams that work on it, the one that leads it first. |
| `lead` | text | Optional. |
| `state` | active\|paused\|done\|cancelled\|planned |  |
| `start` | text | Optional. |
| `target` | text | Optional. |
| `milestones` | list of {id, name, date} |  |
| `initiative` | text | Optional. The larger goal it serves. |
| `after` | list of text | Projects that have to be done before this one can be. |
| `health` | on_track\|at_risk\|off_track | Optional. From the latest update. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_at` | number |  |
| `ended_at` | number | Optional. |
| `state_by` | {member, client, run} | Optional. Who set its state, and when. Absent if nobody has since it was created. |
| `state_at` | number | Optional. |
| `wanted` | number | Optional. How many customers want it. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline projects edit $NEXT --state cancelled
plumbline projects edit $PROJECT --after $NEXT   # refused
plumbline projects edit $PROJECT --clear target
```

## Project

A project with its goal, whether it moves, waits for a person or is stuck, who works on it, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `projects_get` |
| Command line | `plumbline projects get` |
| API | `POST /api/v1/ORGANIZATION/projects.get` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `project` | {id, name, goal, teams, lead, state, start, target, milestones, initiative, after, health, created_by, created_at, changed_at, ended_at, state_by, state_at, wanted, origin} |  |
| `now` | {stand, workers, silent, waiting, waits_for, on_agents, ready, blocked, quiet_since, doubt, after} | Whether it moves, waits for a person or is stuck, and who works on it. |
| `progress` | {percent, tickets, done, done_without_support, criteria, supported, changes, merged, hidden} |  |
| `forecast` | {early, late, because, left, weeks, of_teams, once} | Optional. Absent where too little has been finished to say. |
| `likely_late` | yes or no | It is likely to be later than its target date. |
| `delays` | list of {subject, title, why, cause} | What is most likely to delay it, first. |
| `milestones` | list of {id, name, date, progress} |  |
| `updates` | list of {project, seq, at, by, health, text, origin} | The latest first. |
| `untrusted` | yes or no | Its text came from outside, and nobody here has accepted it. |
| `version` | number |  |
| `proposals` | list of {id, goal, state, writer} | Tickets that were proposed for it and that nobody has decided about, latest first. |
| `slip` | {late, grown, waited, moved} | Optional. By how much it is likely to miss its target, and what moved it away from the plan. |
| `left_out` | list of {ticket, at, member} | Optional. Open tickets that were taken out of it, latest first. |

```sh
plumbline projects get $PROJECT --only slip
plumbline projects get $PROJECT
```

## Leave out of project

Takes tickets that nobody works on out of a project and puts them in the backlog, so that nobody begins them and the project ends sooner. The project keeps a list of them, and they can be taken back.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_leave_out` |
| Command line | `plumbline projects leave-out` |
| API | `POST /api/v1/ORGANIZATION/projects.leave_out` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `tickets` | list of text | Open tickets of the project, 500 at most. |

```sh
plumbline projects leave-out $PROJECT $CARDS
```

## Projects

Projects you can see, by name, with how far each has come and when it is likely to be done. Those still going, unless you ask for the others.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `projects_list` |
| Command line | `plumbline projects list` |
| API | `POST /api/v1/ORGANIZATION/projects.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. Only those this team works on. |
| `over` | yes or no | Optional. Done and cancelled ones, instead. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {project, now, percent, tickets, forecast, likely_late, slip} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline projects list --over
plumbline projects list --team core
```

## Post update

Says how a project is going, for everyone who follows it.

| Through | Call |
|---|---|
| MCP | `projects_post_update` |
| Command line | `plumbline projects post-update` |
| API | `POST /api/v1/ORGANIZATION/projects.post_update` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `health` | on_track\|at_risk\|off_track |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `seq` | number |  |
| `at` | number |  |
| `by` | {member, client, run} |  |
| `health` | on_track\|at_risk\|off_track |  |
| `text` | text |  |
| `origin` | {hash, untrusted} |  |

```sh
plumbline projects post-update $PROJECT at_risk "The form is ready. Remembering cards waits for a review."
```

## Take back into project

Puts tickets that were left out back into the project, ready to be taken.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_take_back` |
| Command line | `plumbline projects take-back` |
| API | `POST /api/v1/ORGANIZATION/projects.take_back` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `tickets` | list of text | Open tickets of the project, 500 at most. |

```sh
plumbline projects take-back $PROJECT $CARDS
```

## Tickets of project

Every ticket in a project that you can see, also closed ones.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `projects_tickets` |
| Command line | `plumbline projects tickets` |
| API | `POST /api/v1/ORGANIZATION/projects.tickets` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

```sh
plumbline projects tickets $PROJECT
```

## Project without some tickets

When a project would likely be done if you left these tickets out of it, before you decide. Changes nothing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_without` |
| Command line | `plumbline projects without` |
| API | `POST /api/v1/ORGANIZATION/projects.without` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `tickets` | list of text | Open tickets of the project, 500 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `left` | number | How many open tickets stay. |
| `forecast` | {early, late, because, left, weeks, of_teams, once} | Optional. Absent where too little has been finished to say. |
| `late` | {at_least, at_most} | Optional. Absent if it would likely be in time. |
| `needed` | list of {ticket, waits} | Those that others wait on, which stay. Leave out both or neither. |

```sh
plumbline projects without $PROJECT $CARDS
```
