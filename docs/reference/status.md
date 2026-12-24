<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: status

Everything that can be done with status. [The guide](../guide/status.md) explains how it fits together.

## Status

Whether each part of the service works, and what waits while one does not. Anyone can read it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `status_get` |
| Command line | `plumbline status get` |
| API | `POST /api/v1/ORGANIZATION/status.get` |

It answers:

| Field | Value | |
|---|---|---|
| `all_working` | yes or no |  |
| `parts` | list of {name, holds_up, areas, state, last_worked} |  |

```sh
plumbline status get
```
