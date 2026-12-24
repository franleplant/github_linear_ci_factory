<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: fleet

Everything that can be done with fleet.

## All agents

Every agent there is, wherever it runs: what it is for, who answers for it, what it is doing now, what it did last, what it cost, and what came of its work. It points out agents that do the same, that do nothing, or that cost much, and who answers for more agents than they keep up with.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_roster` |
| Command line | `plumbline fleet roster` |
| API | `POST /api/v1/ORGANIZATION/fleet.roster` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. Only agents in this team, or that it answers for. |
| `sponsor` | text | Optional. Only agents that this member answers for. |
| `state` | working\|waiting\|idle\|paused\|unknown | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of {member, purpose, teams, outside, state, work, more, last, cost, record, notes} | By name. |
| `behind` | list of {sponsor, agents, waiting} | People and teams who answer for more agents than they keep up with. |

```sh
plumbline fleet roster
plumbline fleet roster --state waiting
```
