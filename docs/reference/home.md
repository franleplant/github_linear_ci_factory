<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: home

Everything that can be done with home. [The guide](../guide/home.md) explains how it fits together.

## Who works on what

What every agent is doing now, and what it waits for: its tickets, its pull requests, the questions it asked, and the runs it works in. Also of agents that Plumbline does not run itself.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_agents` |
| Command line | `plumbline home agents` |
| API | `POST /api/v1/ORGANIZATION/home.agents` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. Only this one. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of {agent, work} | Those that do something, those that are stuck first. |
| `others` | number | How many other agents there are. Nothing that you can see says what they do. |

```sh
plumbline home agents
```

## Since you were away

What happened in what you follow or answer for, on one screen: what waits for you now, what was decided without you, how goals moved, what merged or was deployed with no person involved, flags, and what was spent. All of it is from the record, and each part says how much it leaves out.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_away` |
| Command line | `plumbline home away` |
| API | `POST /api/v1/ORGANIZATION/home.away` |

It takes:

| Field | Value | |
|---|---|---|
| `since` | number | Optional. Milliseconds since 1970. If left out, when you were last here before you were away for long, or before this visit. |
| `whole` | waits\|decided\|alone\|flags | Optional. Show up to 200 lines of this part, and not only its first few. |

It answers:

| Field | Value | |
|---|---|---|
| `since` | number |  |
| `waits` | {lines, more, at_least, wrong, ordinary} | What waits for you now, whenever it began. |
| `decided` | {lines, more, at_least, wrong, ordinary} | What was decided without you, and by whom or by which default. |
| `goals` | list of {about, title, done, added, open, stuck, left, finished} | The goals you lead or follow that moved or are stuck: first those that are stuck, then those that moved most. |
| `more_goals` | number |  |
| `done` | number | How many tickets of all these goals were finished, also of those left out. |
| `stuck` | number | How many of all these goals are stuck, also of those left out. |
| `alone` | {lines, more, at_least, wrong, ordinary} | What merged or was deployed with no person involved. First what turned out badly, then what nobody asked for, what claims nothing, what changes a lot, and what was taken back since. Last what has nothing about it that stands out. |
| `flags` | {lines, more, at_least, wrong, ordinary} | Flags on work of agents that you may see, those still open first. |
| `spent` | {cost, runs, since} | What the runs that you can see took. |

```sh
plumbline home away
```

## Say that you caught up

Says that you read what happened while you were away, so that `home.show` does not point to it any more. Until your next visit, `home.away` still begins where it did.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `home_caught_up` |
| Command line | `plumbline home caught-up` |
| API | `POST /api/v1/ORGANIZATION/home.caught_up` |

It answers:

| Field | Value | |
|---|---|---|
| `last_visit` | number | When your last visit was, in milliseconds since 1970. |

```sh
plumbline home caught-up
```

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

Says that you are looking at what needs you. After half an hour without this, the next look begins a new visit, and what merged since the last one is shown.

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

What needs you now: decisions, reviews, your tickets and changes, and what was said to you, each with what settles it. Open flags and failures in production come first, then what people wait for, then what agents wait for, each by how long. Also what the agents you answer for are doing, and what merged since your last visit.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_show` |
| Command line | `plumbline home show` |
| API | `POST /api/v1/ORGANIZATION/home.show` |

It answers:

| Field | Value | |
|---|---|---|
| `needs` | list of {about, title, place, kind, what, part_of, said, said_by, holds_up, work, for, urgent, due, since, actions, own_words, same, others, alike, handed_in} | What needs you: open flags and failures in production, then what people wait for, then what agents wait for, then the rest, each by how long. At most 50, of which those with the same `alike.key` count once. Of each such key there are at most 50 too. |
| `more` | number | How many more there are. |
| `agents` | list of {agent, work} | What your agents are doing, those that are stuck first. |
| `more_agents` | number | How many more agents you answer for. Those shown are the ones that do something, as far as there are any. |
| `landed` | list of {about, title, by, why, at} | What merged since your last visit and concerns you, the latest first: your work, your agents' work, and what you follow. |
| `more_landed` | yes or no | There may be more than is shown. |
| `last_visit` | number | When your last visit was, in milliseconds since 1970. `home.look` begins a new one. |
| `first_visit` | yes or no | You have never been here before this visit. Then `last_visit` is a day before it. |
| `away_since` | number | Optional. You were away for more than eight hours since then, in milliseconds since 1970, and have not said with `home.caught_up` that you read what happened. `home.away` tells it. |
| `teams` | list of text | The handles of the teams you are in, by name. |

```sh
plumbline home show
```
