<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: agents

Everything that can be done with agents. [The guide](../guide/agents.md) explains how it fits together.

## Lift emergency stop

Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.

| Through | Call |
|---|---|
| MCP | `agents_lift_stop` |
| Command line | `plumbline agents lift-stop` |
| API | `POST /api/v1/ORGANIZATION/agents.lift_stop` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `resume` | yes or no | Optional. Continue every run the stop paused. |

It answers:

| Field | Value | |
|---|---|---|
| `runs` | list of text | Runs that were paused by it and have not ended. |

```sh
plumbline agents lift-stop team:core --resume
```

## Stop all agents

Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `agents_stop_all` |
| Command line | `plumbline agents stop-all` |
| API | `POST /api/v1/ORGANIZATION/agents.stop_all` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org`, a team or a repository. |

It answers:

| Field | Value | |
|---|---|---|
| `at` | number |  |
| `by` | text |  |
| `place` | text |  |

```sh
plumbline agents stop-all team:core
```
