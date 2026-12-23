<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: projects

Everything that can be done with projects.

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
| `after` | list of text | Optional. All the projects that have to be done before this one can be. |
| `goal` | text | Optional. |
| `initiative` | text | Optional. |
| `lead` | text | Optional. The person who leads it. |
| `milestones` | list of {date, id, name} | Optional. All of its milestones. Those with a known identifier keep their tickets. |
| `name` | text |  |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `state` | active\|paused\|done\|cancelled\|planned | Optional. |
| `target` | text | Optional. `YYYY-MM-DD`. |
| `teams` | list of text | The team that leads it first, then others that work on it. |

It answers:

| Field | Value | |
|---|---|---|
| `after` | list of text | Projects that have to be done before this one can be. |
| `changed_at` | number |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `ended_at` | number | Optional. |
| `goal` | text | What should be true when it is done. |
| `health` | on_track\|at_risk\|off_track | Optional. From the latest update. |
| `id` | text |  |
| `initiative` | text | Optional. The larger goal it serves. |
| `lead` | text | Optional. |
| `milestones` | list of {date, id, name} |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `start` | text | Optional. |
| `state` | active\|paused\|done\|cancelled\|planned |  |
| `target` | text | Optional. |
| `teams` | list of text | The teams that work on it, the one that leads it first. |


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
| `after` | list of text | Optional. All the projects that have to be done before this one can be. |
| `clear` | list of text | Optional. Fields to empty: `lead`, `start`, `target`, `initiative`. |
| `goal` | text | Optional. |
| `initiative` | text | Optional. |
| `lead` | text | Optional. The person who leads it. |
| `milestones` | list of {date, id, name} | Optional. All of its milestones. Those with a known identifier keep their tickets. |
| `name` | text | Optional. |
| `project` | text |  |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `state` | active\|paused\|done\|cancelled\|planned | Optional. |
| `target` | text | Optional. `YYYY-MM-DD`. |
| `teams` | list of text | Optional. All of its teams, the one that leads it first. |

It answers:

| Field | Value | |
|---|---|---|
| `after` | list of text | Projects that have to be done before this one can be. |
| `changed_at` | number |  |
| `created_at` | number |  |
| `created_by` | text |  |
| `ended_at` | number | Optional. |
| `goal` | text | What should be true when it is done. |
| `health` | on_track\|at_risk\|off_track | Optional. From the latest update. |
| `id` | text |  |
| `initiative` | text | Optional. The larger goal it serves. |
| `lead` | text | Optional. |
| `milestones` | list of {date, id, name} |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `start` | text | Optional. |
| `state` | active\|paused\|done\|cancelled\|planned |  |
| `target` | text | Optional. |
| `teams` | list of text | The teams that work on it, the one that leads it first. |


## Project

A project with its goal, how far it has come by merged changes and supported criteria, when it is likely to be done, what is most likely to delay it, and the latest updates.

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
| `delays` | list of {cause, subject, title, why} | What is most likely to delay it, first. |
| `forecast` | {because, early, late, left, of_teams, once, weeks} | Optional. Absent where too little has been finished to say. |
| `likely_late` | yes or no | It is likely to be later than its target date. |
| `milestones` | list of {date, id, name, progress} |  |
| `progress` | {changes, criteria, done, done_without_support, hidden, merged, percent, supported, tickets} |  |
| `project` | {after, changed_at, created_at, created_by, ended_at, goal, health, id, initiative, lead, milestones, name, origin, start, state, target, teams} |  |
| `untrusted` | yes or no | Its text came from outside, and nobody here has accepted it. |
| `updates` | list of {at, by, health, origin, project, seq, text} | The latest first. |
| `version` | number |  |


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
| `after` | text | Optional. |
| `over` | yes or no | Optional. Done and cancelled ones, instead. |
| `team` | text | Optional. Only those this team works on. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {forecast, likely_late, percent, project, tickets} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |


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
| `health` | on_track\|at_risk\|off_track |  |
| `project` | text |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `at` | number |  |
| `by` | text |  |
| `health` | on_track\|at_risk\|off_track |  |
| `origin` | {hash, untrusted} |  |
| `project` | text |  |
| `seq` | number |  |
| `text` | text |  |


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
