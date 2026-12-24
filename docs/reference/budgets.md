<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: budgets

Everything that can be done with budgets. [The guide](../guide/budgets.md) explains how it fits together.

## Budget

What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `budgets_get` |
| Command line | `plumbline budgets get` |
| API | `POST /api/v1/ORGANIZATION/budgets.get` |

It takes:

| Field | Value | |
|---|---|---|
| `budget` | text | `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`. |

It answers:

| Field | Value | |
|---|---|---|
| `budget` | {id, place, limit, spent, aside, period, since, told} | Optional. Absent when nobody set one, so there is no limit here. |

```sh
plumbline budgets get team:core
```

## Budgets

The budgets of teams, repositories, workflows and the organization that you can see. Those of single runs are on the run.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `budgets_list` |
| Command line | `plumbline budgets list` |
| API | `POST /api/v1/ORGANIZATION/budgets.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, limit, spent, aside, period, since, told} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline budgets list
```

## Set budget

Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost, and goes on when you raise the budget. An agent can lower a budget, and cannot raise one that its own work may count against.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `budgets_set` |
| Command line | `plumbline budgets set` |
| API | `POST /api/v1/ORGANIZATION/budgets.set` |

It takes:

| Field | Value | |
|---|---|---|
| `budget` | text | `org`, `team:…`, `repo:…`, `workflow:…`, `agent:…` or `run:…`. |
| `dollars` | number |  |
| `days` | number | Optional. Start again from nothing after this many days. 30 if left out. A run's budget never starts again. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | `run:…`, `workflow:…`, `team:…`, `repo:…`, or `org`. |
| `place` | text |  |
| `limit` | number |  |
| `spent` | number |  |
| `aside` | number |  |
| `period` | number | Optional. `spent` starts again from nothing after this many milliseconds. Never, if absent. |
| `since` | number |  |
| `told` | little\|most\|up | Optional. What those who look after it were told in this period. |

```sh
plumbline budgets set org 1000 --days 7
plumbline budgets set team:core 200
```
