<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: agents

Everything that can be done with agents. [The guide](../guide/agents.md) explains how it fits together.

## Check an agent

Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_check` |
| Command line | `plumbline agents check` |
| API | `POST /api/v1/ORGANIZATION/agents.check` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. |
| `definition` | {name, about, model, fallback, effort, tools, may, limits, instructions} | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `text` | text |  |
| `definition` | {name, about, model, fallback, effort, tools, may, limits, instructions} | Optional. Absent if the text cannot be read. |
| `problems` | list of {line, field, message} |  |

```sh
plumbline agents check --text - < triage.toml
```

## Agent

One agent: how it should work, its model, what it may use and where, its limits, and who answers for it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_get` |
| Command line | `plumbline agents get` |
| API | `POST /api/v1/ORGANIZATION/agents.get` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number | Optional. An earlier version. The one it works by now if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | {id, name, kind, role, sponsor, created_by, account, active} |  |
| `agent` | {id, version, definition} | Optional. Absent for an agent that works outside Plumbline. |
| `text` | text | Optional. Its text. Absent if it names places you cannot see. |
| `paused` | yes or no |  |
| `can_change` | yes or no |  |

```sh
plumbline agents get $TRIAGE --version 1
```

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

## Agents

The agents of the organization: what each is for, the model it thinks with, and who answers for it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_list` |
| Command line | `plumbline agents list` |
| API | `POST /api/v1/ORGANIZATION/agents.list` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {member, about, model, outside, paused} |  |
| `can_think` | yes or no | Whether any model provider is connected. Without one, agents that Plumbline runs cannot work. |

```sh
plumbline agents list
```

## Save agent

Creates an agent from its text, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there.

| Through | Call |
|---|---|
| MCP | `agents_save` |
| Command line | `plumbline agents save` |
| API | `POST /api/v1/ORGANIZATION/agents.save` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. To change an agent there is. A new one if left out. |
| `text` | text |  |
| `sponsor` | {member}\|{team} | Optional. Who answers for a new agent. You, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | {id, version, definition} |  |
| `waits_for` | list of text | Places the agent asks for and cannot reach yet, because you do not manage them. Someone who does can give it access. |

```sh
plumbline agents save --agent $TRIAGE --text - < triage.toml
TRIAGE=$(plumbline agents save --text - --only agent.id < triage.toml)
```

## Change an agent's limit

Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold.

| Through | Call |
|---|---|
| MCP | `agents_set_limit` |
| Command line | `plumbline agents set-limit` |
| API | `POST /api/v1/ORGANIZATION/agents.set_limit` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `dollars` | number | The most this step may cost in all, what it cost already included. |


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
| `place` | text |  |
| `by` | text |  |
| `at` | number |  |

```sh
plumbline agents stop-all team:core
```

## Tell a working agent

Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task.

| Through | Call |
|---|---|
| MCP | `agents_tell` |
| Command line | `plumbline agents tell` |
| API | `POST /api/v1/ORGANIZATION/agents.tell` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `text` | text |  |


## Record of an agent

Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_transcript` |
| Command line | `plumbline agents transcript` |
| API | `POST /api/v1/ORGANIZATION/agents.transcript` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `from` | number | Optional. Begin at this line, counted from 0. |
| `search` | text | Optional. Only lines with this text in them, in upper or lower case. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, at, item, number, time, part} |  |
| `next` | number | Optional. Where to go on, if there is more. |


## Versions of an agent

Every version of an agent, newest first, with who saved it and when.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_versions` |
| Command line | `plumbline agents versions` |
| API | `POST /api/v1/ORGANIZATION/agents.versions` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number | Optional. An earlier version. The one it works by now if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {number, by, at} |  |

```sh
plumbline agents versions $TRIAGE
```

## Agent at work

How far an agent is with its step of a run: its plan, what it does now, and what it cost so far.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_work` |
| Command line | `plumbline agents work` |
| API | `POST /api/v1/ORGANIZATION/agents.work` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |

It answers:

| Field | Value | |
|---|---|---|
| `work` | {agent, agent_version, model, phase, plan, now, cost, limit, used, requests, entries, started_at, ended_at, can_steer} | Optional. Absent if the agent has not begun. |
