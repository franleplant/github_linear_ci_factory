<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: home

Everything that can be done with home. [The guide](../guide/home.md) explains how it fits together.

## How much needs you

How many things need you now. Quicker than reading them all.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_count` |
| Command line | `plumbline home count` |
| API | `POST /api/v1/ORGANIZATION/home.count` |

It answers:

| Field | Value | |
|---|---|---|
| `needs` | number | How many things need you. |

```sh
plumbline home count
```

## Look at what needs you

Says that you are looking at what needs you. After half an hour without this, the next look begins a new visit, and what landed since the last one is shown.

| Through | Call |
|---|---|
| MCP | `home_look` |
| Command line | `plumbline home look` |
| API | `POST /api/v1/ORGANIZATION/home.look` |

It answers:

| Field | Value | |
|---|---|---|
| `last_visit` | number | When your last visit was, in milliseconds since 1970. |

```sh
plumbline home look
```

## Now

What needs you now: decisions, reviews, your tickets and changes, and what was said to you, each with what settles it. Open flags and failures in production come first, then what people wait for, then what agents wait for, each by how long. Also what the agents you answer for are doing, and what landed since your last visit.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_show` |
| Command line | `plumbline home show` |
| API | `POST /api/v1/ORGANIZATION/home.show` |

It answers:

| Field | Value | |
|---|---|---|
| `needs` | list of {about, title, place, kind, what, said, holds_up, work, urgent, due, since, actions, same} | What needs you: open flags and failures in production, then what people wait for, then what agents wait for, then the rest, each by how long. |
| `more` | number | How many more there are. |
| `agents` | list of {agent, work} | What your agents are doing, those that are stuck first. |
| `more_agents` | number | How many more agents you answer for. Those shown are the ones that do something, as far as there are any. |
| `landed` | list of {about, title, by, why, at} | What landed since your last visit and concerns you, the latest first: your work, your agents' work, and what you follow. |
| `more_landed` | yes or no | There may be more than is shown. |
| `last_visit` | number | When your last visit was, in milliseconds since 1970. `home.look` begins a new one. |

```sh
plumbline home show
```
