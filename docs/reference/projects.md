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

## What goes first

Whether a project was put first, or what would happen if it were: which of its tickets agents take next, what they wait on elsewhere, how many agents are free, and which projects wait longer. Changes nothing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_first` |
| Command line | `plumbline projects first` |
| API | `POST /api/v1/ORGANIZATION/projects.first` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `first` | {project, why, by, at, until, teams, ended_at, ended_by, origin} | Optional. Absent if it is not first now. The rest then says what would happen. |
| `ready` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Its tickets that someone can take now, in the order they are taken. |
| `needs` | list of {ticket, counts} | What they wait on that belongs to something else. |
| `needs_unseen` | number | How many more such tickets there are that you cannot see. |
| `free` | list of text | Agents of the teams that hold no ticket, and would take one next. |
| `working` | number | How many agents of the teams hold one now. |
| `soonest` | text | Optional. `YYYY-MM-DD`. When it could be done at the earliest if its teams did nothing else, as fast as in their good weeks. Absent where nothing honest can be said. |
| `forecast` | {early, late, because, left, weeks, of_teams, once, more_hands, not_before} | Optional. When it is likely to be done as things go now. |
| `later` | list of {project, name, lead, target, ready} | Projects of the same teams whose tickets wait longer, the one with the most of them first. |
| `beside` | list of text | Others that were put first in the same teams, such as `project:…`. They share the first place. |
| `teams` | list of text | The teams it counts in, or would. |
| `not` | list of text | Teams of the project where you cannot change tickets, so that nothing changes there. |
| `may` | yes or no | You can put it first, and end that. |

```sh
plumbline projects first $PROJECT
```

## Project

A project with its goal, whether it moves, waits for a person or is stuck, who works on it, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates. Once every ticket is closed, also what came of them: which were cancelled and why, and what each finished one rests on.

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
| `now` | {stand, workers, silent, held_up, waiting, waits_for, for_you, on_agents, ready, stopped, stopped_at, could_not_begin, could_not_begin_at, blocked, quiet_since, doubt, after, comes_later, behind, until} | Whether it moves, waits for a person or is stuck, and who works on it. |
| `progress` | {percent, tickets, done, done_without_support, on_word, criteria, supported, changes, merged, hidden} |  |
| `forecast` | {early, late, because, left, weeks, of_teams, once, more_hands, not_before} | Optional. Absent where too little has been finished to say. |
| `likely_late` | yes or no | It is likely to be later than its target date. |
| `delays` | list of {subject, title, why, cause} | What is most likely to delay it, first. |
| `milestones` | list of {id, name, date, progress} |  |
| `updates` | list of {project, seq, at, by, health, text, origin} | The latest first. |
| `untrusted` | yes or no | Its text came from outside, and nobody here has accepted it. |
| `version` | number |  |
| `proposals` | list of {id, goal, state, writer} | Tickets that were proposed for it and that nobody has decided about, latest first. |
| `slip` | {late, grown, waited, moved} | Optional. By how much it is likely to miss its target, and what moved it away from the plan. |
| `kept` | {by, at} | Optional. Someone knows that it will be late, and said that its target stays. |
| `left_out` | list of {ticket, at, member} | Optional. Open tickets that were taken out of it, latest first. |
| `first` | {project, why, by, at, until, teams, ended_at, ended_by, origin} | Optional. Someone put it first, so agents take its tickets before others. |
| `goes_after` | list of text | Optional. Other projects of its teams that were put first, such as `project:…`. Its own tickets wait for theirs. |
| `outcome` | {settled, outdated, cancelled, finished, hidden} | Optional. What came of its tickets. Only once every one of them is closed or an agent says that it is over, for a person to say whether the goal is reached. |
| `look_again` | {project, on, at, what, agent, by, set_at, due, run, not_started, origin, went, found} | Optional. Someone said that it is too early to tell whether the goal is reached, and when to look again. |

```sh
plumbline projects get $PROJECT --only slip
plumbline projects get $PROJECT
```

## Keep the target

Says that a project keeps its target although it will be late, so that it no longer needs whoever leads it. Everyone still sees that it is late. It comes back only if the project gets much later or its target changes. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_keep_target` |
| Command line | `plumbline projects keep-target` |
| API | `POST /api/v1/ORGANIZATION/projects.keep_target` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `by` | {member, client, run} |  |
| `at` | number |  |

```sh
plumbline projects keep-target $PROJECT   # refused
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
| `items` | list of {project, now, percent, tickets, forecast, likely_late, slip, first} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline projects list --over
plumbline projects list --team core
```

## Look again later

Says that it is too early to tell whether the goal of a project is reached, and on which day to look again. Until then nobody is asked. On that day whoever leads the project is asked, and an agent that you name looks it up and says what it found. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_look_again` |
| Command line | `plumbline projects look-again` |
| API | `POST /api/v1/ORGANIZATION/projects.look_again` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `on` | text | `YYYY-MM-DD`, a day after today. |
| `what` | text | Optional. What should be true then, such as "Twenty orders came this way". The goal itself, if left out. |
| `agent` | text | Optional. An agent that looks it up on that day. |

It answers:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `on` | text | `YYYY-MM-DD`. |
| `at` | number | When that day begins. |
| `what` | text | Optional. What should be true then. |
| `agent` | text | Optional. The agent that looks it up on that day. |
| `by` | {member, client, run} |  |
| `set_at` | number |  |
| `due` | yes or no | The day has come. |
| `run` | text | Optional. The run in which the agent looks it up. |
| `not_started` | text | Optional. Why the agent could not begin. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline projects look-again $PROJECT 2031-02-01 --what "Twenty orders came in January"   # refused
```

## No longer first

Has agents take tickets by their priority again, whichever project they belong to. Nobody has to drop what they hold. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_not_first` |
| Command line | `plumbline projects not-first` |
| API | `POST /api/v1/ORGANIZATION/projects.not_first` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `first` | {project, why, by, at, until, teams, ended_at, ended_by, origin} | Optional. Absent if it is not first now. The rest then says what would happen. |
| `ready` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Its tickets that someone can take now, in the order they are taken. |
| `needs` | list of {ticket, counts} | What they wait on that belongs to something else. |
| `needs_unseen` | number | How many more such tickets there are that you cannot see. |
| `free` | list of text | Agents of the teams that hold no ticket, and would take one next. |
| `working` | number | How many agents of the teams hold one now. |
| `soonest` | text | Optional. `YYYY-MM-DD`. When it could be done at the earliest if its teams did nothing else, as fast as in their good weeks. Absent where nothing honest can be said. |
| `forecast` | {early, late, because, left, weeks, of_teams, once, more_hands, not_before} | Optional. When it is likely to be done as things go now. |
| `later` | list of {project, name, lead, target, ready} | Projects of the same teams whose tickets wait longer, the one with the most of them first. |
| `beside` | list of text | Others that were put first in the same teams, such as `project:…`. They share the first place. |
| `teams` | list of text | The teams it counts in, or would. |
| `not` | list of text | Teams of the project where you cannot change tickets, so that nothing changes there. |
| `may` | yes or no | You can put it first, and end that. |

```sh
plumbline projects not-first $PROJECT   # refused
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

## Put first

Has agents take the tickets of a project, and what those wait on, before others of its teams. Priorities stay as they are, tickets added later count too, and urgent work still goes ahead. Nobody has to drop what they hold. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `projects_put_first` |
| Command line | `plumbline projects put-first` |
| API | `POST /api/v1/ORGANIZATION/projects.put_first` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `why` | text | Whoever takes one of its tickets reads it, and so do those whose work waits longer. |
| `until` | number | Optional. When it ends by itself, in milliseconds since 1970. Left out, it holds until someone ends it or the project is paused or over. |

It answers:

| Field | Value | |
|---|---|---|
| `first` | {project, why, by, at, until, teams, ended_at, ended_by, origin} | Optional. Absent if it is not first now. The rest then says what would happen. |
| `ready` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Its tickets that someone can take now, in the order they are taken. |
| `needs` | list of {ticket, counts} | What they wait on that belongs to something else. |
| `needs_unseen` | number | How many more such tickets there are that you cannot see. |
| `free` | list of text | Agents of the teams that hold no ticket, and would take one next. |
| `working` | number | How many agents of the teams hold one now. |
| `soonest` | text | Optional. `YYYY-MM-DD`. When it could be done at the earliest if its teams did nothing else, as fast as in their good weeks. Absent where nothing honest can be said. |
| `forecast` | {early, late, because, left, weeks, of_teams, once, more_hands, not_before} | Optional. When it is likely to be done as things go now. |
| `later` | list of {project, name, lead, target, ready} | Projects of the same teams whose tickets wait longer, the one with the most of them first. |
| `beside` | list of text | Others that were put first in the same teams, such as `project:…`. They share the first place. |
| `teams` | list of text | The teams it counts in, or would. |
| `not` | list of text | Teams of the project where you cannot change tickets, so that nothing changes there. |
| `may` | yes or no | You can put it first, and end that. |

```sh
plumbline projects put-first $PROJECT "The old checkout is switched off in two weeks"   # refused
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
| `forecast` | {early, late, because, left, weeks, of_teams, once, more_hands, not_before} | Optional. Absent where too little has been finished to say. |
| `late` | {at_least, at_most} | Optional. Absent if it would likely be in time. |
| `needed` | list of {ticket, waits} | Those that others wait on, which stay. Leave out both or neither. |

```sh
plumbline projects without $PROJECT $CARDS
```
