<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: usage

Everything that can be done with usage. [The guide](../guide/usage.md) explains how it fits together.

## Costs

What was spent on models and machines, by team, repository, workflow, agent and person, how much is stored, and how far budgets are used up.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `usage_costs` |
| Command line | `plumbline usage costs` |
| API | `POST /api/v1/ORGANIZATION/usage.costs` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. A team or repository, such as `team:core`. Everything you can see, if left out. |
| `days` | number | Optional. Up to today. 30 if left out, and 366 at most. |
| `goal` | text | Optional. Only for this goal, such as `project:k3f9`: `goals` then has all that was ever spent on it. |

It answers:

| Field | Value | |
|---|---|---|
| `all` | {models, machines} |  |
| `teams` | list of {id, name, cost} | The most expensive first, here and in the lists below. |
| `repositories` | list of {id, name, cost} |  |
| `workflows` | list of {id, name, cost} |  |
| `agents` | list of {id, name, cost} |  |
| `people` | list of {id, name, cost} | Whoever asked for the work or started it, or answers for the agent or workflow that did. |
| `goals` | list of {id, name, cost, done} | Optional. The goals that runs worked for when they spent it. |
| `days` | list of {at, cost} | The oldest first. Days that cost nothing are left out. |
| `storage` | {at, places} |  |
| `budgets` | list of {id, place, limit, spent, aside, period, since, told, extra, first} | Those that are most used up first. |

```sh
plumbline usage costs --goal project:roadmap
plumbline usage costs --place team:core --days 7
plumbline usage costs
```

## This cost is expected

Says that an agent or workflow is meant to cost as much as it does now. Nobody is told again unless a day costs twice as much as the dearest one so far, or four weeks have passed. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `usage_expected` |
| Command line | `plumbline usage expected` |
| API | `POST /api/v1/ORGANIZATION/usage.expected` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | `agent:…` or `workflow:…`. |

It answers:

| Field | Value | |
|---|---|---|
| `of` | text |  |

```sh
plumbline usage expected agent:helper   # refused
```

## Usage

Time, cost, waiting time and results of runs, by workflow, place and day, with suggestions for reducing them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `usage_get` |
| Command line | `plumbline usage get` |
| API | `POST /api/v1/ORGANIZATION/usage.get` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Everything you can see, if you name neither a place nor a workflow. |
| `workflow` | text | Optional. |
| `days` | number | Optional. Up to today. 30 if left out, and 366 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `all` | {runs, succeeded, failed, cancelled, worked, waited, cost} |  |
| `by_workflow` | list of {id, name, sum} | The most expensive first, and by time where the cost is the same. |
| `by_place` | list of {id, name, sum} |  |
| `by_day` | list of {at, sum} | The oldest first. Days without a run are left out. |
| `suggestions` | list of {workflow, name, text} |  |

```sh
plumbline usage get --place team:core --days 7
plumbline usage get
```

## Costs far more than usual

Agents and workflows that cost at least five times as much in one day as they usually do, and at least a dollar more. You see those that you answer for or manage, until someone pauses them, limits them, or says that it is expected.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `usage_jumps` |
| Command line | `plumbline usage jumps` |
| API | `POST /api/v1/ORGANIZATION/usage.jumps` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | Optional. Only this one, such as `agent:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {of, name, at, since, usual, most, sum} | What cost most first. |

```sh
plumbline usage jumps
```
