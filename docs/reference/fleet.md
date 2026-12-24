<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: fleet

Everything that can be done with fleet. [The guide](../guide/fleet.md) explains how it fits together.

## Agree to steering

Agrees to steering the work of agents in a place that you manage, or does not. While a pause holds you can change your answer for your place.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_answer_steer` |
| Command line | `plumbline fleet answer-steer` |
| API | `POST /api/v1/ORGANIZATION/fleet.answer_steer` |

It takes:

| Field | Value | |
|---|---|---|
| `steering` | text |  |
| `place` | text |  |
| `agree` | yes or no | False to leave the work there as it is, or to let it go on again. |

It answers:

| Field | Value | |
|---|---|---|
| `steering` | {id, of, kind, priority, why, by, at, until, ended_at, ended_by, places, told, did, own, itself, place, origin} | With only the places that you can see. |
| `holds` | yes or no | It is a pause and holds now. |
| `unseen` | number | How many more places it covers that you cannot see. |
| `not_caught_up` | list of {ticket, member, place} | Agents that were told and have not said since where they stand. |
| `can_resume` | yes or no | You can end the pause. |
| `can_answer` | list of text | Places where you can agree to it, or not. |

```sh
plumbline fleet answer-steer $PAUSE team:core false
```

## What it would cover

Shows which work of agents pausing, stopping or reprioritizing a goal, project, team, repository or agent would cover, and for which of it someone else has to agree. Changes nothing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_covers` |
| Command line | `plumbline fleet covers` |
| API | `POST /api/v1/ORGANIZATION/fleet.covers` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | `initiative:ID`, `project:ID`, `team:ID`, `repo:ID` or `agent:ID`. |
| `kind` | pause\|stop\|priority | What you mean to do. It decides what you have to be allowed to. |

It answers:

| Field | Value | |
|---|---|---|
| `itself` | yes or no | It is an agent that you decide over: a pause keeps it from doing anything here at all. |
| `work` | list of {about, title, place, member, now, yours} | Everything it covers that you can see, what goes on now first. |
| `unseen` | number | How much more there is in places that you cannot see. |
| `asks` | list of text | Places that you can see and where someone else has to agree. |
| `asks_unseen` | number | How many more such places there are that you cannot see. |

```sh
plumbline fleet covers agent:$ROVER pause
plumbline fleet covers team:core pause
```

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

## Resume agent work

Ends a pause of the work of many agents. Only what that pause stopped goes on. What a budget or someone else stopped stays as it is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_resume` |
| Command line | `plumbline fleet resume` |
| API | `POST /api/v1/ORGANIZATION/fleet.resume` |

It takes:

| Field | Value | |
|---|---|---|
| `steering` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `steering` | {id, of, kind, priority, why, by, at, until, ended_at, ended_by, places, told, did, own, itself, place, origin} | With only the places that you can see. |
| `holds` | yes or no | It is a pause and holds now. |
| `unseen` | number | How many more places it covers that you cannot see. |
| `not_caught_up` | list of {ticket, member, place} | Agents that were told and have not said since where they stand. |
| `can_resume` | yes or no | You can end the pause. |
| `can_answer` | list of text | Places where you can agree to it, or not. |

```sh
plumbline fleet resume $REST
plumbline fleet resume $PAUSE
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

## Steer agent work

Pauses, stops or reprioritizes all agent work for a goal, project, team, repository or agent at once. It takes effect where you manage the place, for tasks you started, and for agents you answer for, and asks someone who manages the place for the rest. Work of people is left alone.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_steer` |
| Command line | `plumbline fleet steer` |
| API | `POST /api/v1/ORGANIZATION/fleet.steer` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | `initiative:ID`, `project:ID`, `team:ID`, `repo:ID` or `agent:ID`. |
| `kind` | pause\|stop\|priority |  |
| `why` | text | Agents and people who are affected see it. |
| `until` | number | Optional. For a pause: when it ends by itself, in milliseconds since 1970. |
| `priority` | number | Optional. The new priority. 0 is urgent, 4 is lowest. |

It answers:

| Field | Value | |
|---|---|---|
| `steering` | {id, of, kind, priority, why, by, at, until, ended_at, ended_by, places, told, did, own, itself, place, origin} | With only the places that you can see. |
| `holds` | yes or no | It is a pause and holds now. |
| `unseen` | number | How many more places it covers that you cannot see. |
| `not_caught_up` | list of {ticket, member, place} | Agents that were told and have not said since where they stand. |
| `can_resume` | yes or no | You can end the pause. |
| `can_answer` | list of text | Places where you can agree to it, or not. |

```sh
REST=$(plumbline fleet steer agent:$ROVER pause "It repeats itself" --only steering.id)
PAUSE=$(plumbline fleet steer team:core pause "The design changed" --only steering.id)
```

## Steering

One action that steered the work of many agents: what it was, why, where it takes effect, and which agents have not said since where they stand.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_steering` |
| Command line | `plumbline fleet steering` |
| API | `POST /api/v1/ORGANIZATION/fleet.steering` |

It takes:

| Field | Value | |
|---|---|---|
| `steering` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `steering` | {id, of, kind, priority, why, by, at, until, ended_at, ended_by, places, told, did, own, itself, place, origin} | With only the places that you can see. |
| `holds` | yes or no | It is a pause and holds now. |
| `unseen` | number | How many more places it covers that you cannot see. |
| `not_caught_up` | list of {ticket, member, place} | Agents that were told and have not said since where they stand. |
| `can_resume` | yes or no | You can end the pause. |
| `can_answer` | list of text | Places where you can agree to it, or not. |

```sh
plumbline fleet steering $PAUSE
```

## Steered work

Pauses of the work of many agents that hold now, what waits for someone to agree, and what was done lately.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `fleet_steerings` |
| Command line | `plumbline fleet steerings` |
| API | `POST /api/v1/ORGANIZATION/fleet.steerings` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | Optional. Only for this goal, project, team, repository or agent. |

It answers:

| Field | Value | |
|---|---|---|
| `open` | list of {steering, holds, unseen, not_caught_up, can_resume, can_answer} | Pauses that hold, and what waits for someone to agree. |
| `past` | list of {steering, holds, unseen, not_caught_up, can_resume, can_answer} | The latest that are over, newest first. |

```sh
plumbline fleet steerings
```
