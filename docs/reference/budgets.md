<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: budgets

Everything that can be done with budgets. [The guide](../guide/budgets.md) explains how it fits together.

## Budget

What a team, repository, workflow, agent, run or the organization may spend, and has spent. Amounts are in millionths of a dollar.

Changes nothing.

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
| `budget` | {id, place, limit, spent, aside, period, since, told, extra, first} | Optional. Absent when nobody set one, so there is no limit here. |

```sh
plumbline budgets get team:core
```

## Let work go on

Lets work go on that waits because a budget is used up. You can add money for this period only, and say which runs go first. Everything else then waits until those are over or the budget starts again. Call it again to choose others, or with no runs to let everything go on. Only a person does this. See budgets.waiting for what waits.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `budgets_let_go_on` |
| Command line | `plumbline budgets let-go-on` |
| API | `POST /api/v1/ORGANIZATION/budgets.let_go_on` |

It takes:

| Field | Value | |
|---|---|---|
| `budget` | text | `org`, `team:…`, `repo:…`, `workflow:…` or `agent:…`. |
| `runs` | list of text | Optional. The runs that go first. All work goes on if left out. |
| `dollars` | number | Optional. So much more may be spent until the budget starts again. Nothing more if left out. |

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
| `extra` | number | Optional. As much of `limit` is only for this period, as in `budgets.let_go_on`. |
| `first` | list of text | Optional. Only the work of these runs spends from it, until they are over or it starts again. Everything does, if empty. |

```sh
plumbline budgets let-go-on team:core --dollars 20
```

## Budgets

The budgets of teams, repositories, workflows and the organization that you can see. Those of single runs are on the run.

Changes nothing.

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
| `items` | list of {id, place, limit, spent, aside, period, since, told, extra, first} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline budgets list
```

## Set budget

Limits what a team, repository, workflow, agent, run or the organization may spend. Work that does not fit is paused, not lost, and goes on when you raise the budget. An agent can lower a budget, and cannot raise one that its own work may count against.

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
| `extra` | number | Optional. As much of `limit` is only for this period, as in `budgets.let_go_on`. |
| `first` | list of text | Optional. Only the work of these runs spends from it, until they are over or it starts again. Everything does, if empty. |

```sh
plumbline budgets set org 1000 --days 7
plumbline budgets set team:core 200
```

## What waits for money

The work that waits because a budget is used up, or because other work goes first: what each cost, how far it is, what the rest may cost, and what waits for it. Let some or all of it go on with budgets.let_go_on.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `budgets_waiting` |
| Command line | `plumbline budgets waiting` |
| API | `POST /api/v1/ORGANIZATION/budgets.waiting` |

It takes:

| Field | Value | |
|---|---|---|
| `budget` | text | `org`, `team:…`, `repo:…`, `workflow:…` or `agent:…`. |

It answers:

| Field | Value | |
|---|---|---|
| `budget` | {id, place, limit, spent, aside, period, since, told, extra, first} |  |
| `left` | number | What still fits in it. |
| `can_decide` | yes or no | You can decide what goes on, with `budgets.let_go_on`. |
| `work` | list of {run, name, about, agent, title, comes_first, holds_up, cost, done, parts, rest, next, goes_first, waits, since, until} | What goes first, and then what is urgent, what others wait for, and what needs the least. |
| `unseen` | number | Optional. So many more wait that you cannot see, such as people's own assistants. Said only if you can decide. |
| `unseen_next` | number | Optional. What has to be there for the next steps of those. |

```sh
plumbline budgets waiting team:core
```
