<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: initiatives

Everything that can be done with initiatives. [The guide](../guide/initiatives.md) explains how it fits together.

## New goal

Creates a larger goal that several projects serve.

| Through | Call |
|---|---|
| MCP | `initiatives_create` |
| Command line | `plumbline initiatives create` |
| API | `POST /api/v1/ORGANIZATION/initiatives.create` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `goal` | text | Optional. |
| `teams` | list of text | Teams that can change it. The first one leads. |
| `target` | text | Optional. `YYYY-MM-DD`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `goal` | text |  |
| `owner` | text |  |
| `target` | text | Optional. |
| `over` | yes or no |  |
| `over_by` | {member, client, run} | Optional. Who marked it as over. |
| `created_at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
GOAL=$(plumbline initiatives create "Sell in Brazil" --teams core --goal "Shops there can pay and be paid" --target 2030-12-13 --only id)
```

## Edit goal

Changes what you give and leaves the rest.

| Through | Call |
|---|---|
| MCP | `initiatives_edit` |
| Command line | `plumbline initiatives edit` |
| API | `POST /api/v1/ORGANIZATION/initiatives.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `initiative` | text |  |
| `name` | text | Optional. |
| `goal` | text | Optional. |
| `target` | text | Optional. `YYYY-MM-DD`, or empty for none. |
| `over` | yes or no | Optional. It is reached or given up. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `goal` | text |  |
| `owner` | text |  |
| `target` | text | Optional. |
| `over` | yes or no |  |
| `over_by` | {member, client, run} | Optional. Who marked it as over. |
| `created_at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
plumbline initiatives edit $GOAL --over
plumbline initiatives edit $GOAL --target 2031-02-28
```

## Goal

A larger goal, whether it moves, waits for a person or is stuck, who works on it, every project that serves it, and how far they have come.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `initiatives_get` |
| Command line | `plumbline initiatives get` |
| API | `POST /api/v1/ORGANIZATION/initiatives.get` |

It takes:

| Field | Value | |
|---|---|---|
| `initiative` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `initiative` | {id, name, goal, owner, target, over, over_by, created_at, origin} | Optional. Absent for projects that serve no larger goal. |
| `now` | {stand, workers, silent, held_up, waiting, waits_for, for_you, on_agents, ready, stopped, stopped_at, could_not_begin, could_not_begin_at, blocked, quiet_since, doubt, after, comes_later, behind, until} | Whether it moves, waits for a person or is stuck, and who works on it, over all its projects that you can see. |
| `percent` | number | The average of its projects, by how many tickets they have. |
| `projects` | list of {project, now, percent, tickets, forecast, likely_late, slip, first} |  |
| `late` | {at_least, at_most} | Optional. By how much it is likely to miss its target, by the project that ends last. Absent if it is likely to be in time, or aims for no date. |
| `moved` | list of {of, seq, at, by, from, to} | Optional. Every change of its target date, the first one first. |
| `version` | number |  |

```sh
plumbline initiatives get $GOAL
```

## Roadmap

Every larger goal and its projects, whether each moves, waits for a person or is stuck, with their dates, what each has to wait for, and when each is likely to be done.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `initiatives_roadmap` |
| Command line | `plumbline initiatives roadmap` |
| API | `POST /api/v1/ORGANIZATION/initiatives.roadmap` |

It takes:

| Field | Value | |
|---|---|---|
| `over` | yes or no | Optional. Also goals that were reached or given up, and projects that are over. |

```sh
plumbline initiatives roadmap --over
plumbline initiatives roadmap
```
