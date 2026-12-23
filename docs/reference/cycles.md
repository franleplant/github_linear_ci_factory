<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: cycles

Everything that can be done with cycles. [The guide](../guide/cycles.md) explains how it fits together.

## Cycle

One cycle of a team, and how much is planned and finished in it. Use tickets.list with the cycle in the filter for its tickets.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `cycles_get` |
| Command line | `plumbline cycles get` |
| API | `POST /api/v1/ORGANIZATION/cycles.get` |

It takes:

| Field | Value | |
|---|---|---|
| `cycle` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Such as `core-12`. |
| `team` | text |  |
| `number` | number |  |
| `start` | text | The first day, `YYYY-MM-DD`. |
| `end` | text | The last day. |
| `capacity` | number | Optional. How much fits, in estimates, or in tickets where they have none. |
| `ended` | {finished, rolled_over} | Optional. |
| `is_current` | yes or no |  |
| `tickets` | number | Tickets in it, without cancelled ones and duplicates. |
| `finished` | number |  |
| `planned` | number | The work in it, in estimates, where a ticket without one counts as 1. |
| `finished_work` | number |  |

```sh
plumbline cycles get core-1
```

## Cycles

The cycles of a team, latest first: the ones to come, the current one, and those before it, with how much is planned and finished in each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `cycles_list` |
| Command line | `plumbline cycles list` |
| API | `POST /api/v1/ORGANIZATION/cycles.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

```sh
plumbline cycles list core
```
