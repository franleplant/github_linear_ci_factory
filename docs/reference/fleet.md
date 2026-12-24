<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: fleet

Everything that can be done with fleet. [The guide](../guide/fleet.md) explains how it fits together.

## Open work

What an agent has open: tickets, pull requests, tasks, questions, and workflows it answers for, with what becomes of each if the agent is retired.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_open_work` |
| Command line | `plumbline fleet open-work` |
| API | `POST /api/v1/ORGANIZATION/fleet.open_work` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `work` | list of {about, title, how} | What it has open, as far as you can see it, with what becomes of each if it is retired. |
| `unseen` | number | Optional. How much more there is that you cannot see. Only for whoever may retire it. |
| `may_retire` | yes or no | Whether you may retire it. |

```sh
plumbline fleet open-work $SCOUT
```

## Retire agent

Ends an agent for good. Its access and tokens end at once, its tasks are stopped, and its open work goes to whoever you name. What it did stays, and its name is not used again. Only a person can do it: whoever answers for the agent, or manages members.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_retire` |
| Command line | `plumbline fleet retire` |
| API | `POST /api/v1/ORGANIZATION/fleet.retire` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `why` | text | Why. It stays on the agent's page. |
| `to` | text | Optional. Who takes over its open work: a person, or another agent. Tickets go to them where they can change them, and otherwise back to everyone. Nobody, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | {id, name, kind, role, sponsor, created_by, changed_by, account, active} |  |
| `work` | list of {about, title, how} | What it had open and you could see. |

```sh
plumbline fleet retire $SCOUT "There are no bugs left"   # refused
```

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
plumbline fleet roster --state waiting
plumbline fleet roster
```
