<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: usage

Everything that can be done with usage. [The guide](../guide/usage.md) explains how it fits together.

## Usage

Time, cost, waiting time and results of runs, by workflow, place and day, with suggestions for reducing them.

Changes nothing.

Not settled yet: it can still change without notice.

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
