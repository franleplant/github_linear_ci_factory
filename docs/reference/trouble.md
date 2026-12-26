<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: trouble

Everything that can be done with trouble. [The guide](../guide/trouble.md) explains how it fits together.

## Agents in each other's way, one case

What shows it, in order, with where to read each part, and what the agents spent since it began.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `trouble_get` |
| Command line | `plumbline trouble get` |
| API | `POST /api/v1/ORGANIZATION/trouble.get` |

It takes:

| Field | Value | |
|---|---|---|
| `trouble` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | undone\|fruitless\|circle\|nothing\|twice\|spending\|invented |  |
| `about` | text | What it is about: a conversation, a ticket, or a branch as `REPOSITORY/BRANCH`. |
| `place` | text |  |
| `at` | number |  |
| `last` | number |  |
| `agents` | list of text |  |
| `signs` | list of {at, agent, run, on, what, says} | In order, as far as you can read them. |
| `hidden` | yes or no | Some of it is in places that you cannot read. |
| `cost` | number | Optional. What the agents spent since it began, in millionths of a dollar. None if that is not known. |
| `open` | yes or no | It still goes on. |
| `settled` | {by, at} | Optional. |
| `can_pause` | list of text | The agents in it that you can pause, one of which is often enough to end it. |
| `kept` | list of {fact, place, text, by, at, can_retire} | Optional. Of a rule that nobody set: where agents saved it as a lasting fact, which every agent that starts there gets. Only when you read one case. |

```sh
plumbline trouble get TROUBLE   # refused, as there is none yet
```

## Agents in each other's way

Where agents that you answer for waste effort: they undo each other, do the same work twice, wait for each other or for nothing, or follow a rule that nobody set. It implies no fault, holds nothing up, and goes away by itself when it ends.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `trouble_list` |
| Command line | `plumbline trouble list` |
| API | `POST /api/v1/ORGANIZATION/trouble.list` |

It takes:

| Field | Value | |
|---|---|---|
| `ended` | yes or no | Optional. Those that ended, instead of those that go on. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, kind, about, place, at, last, agents, signs, hidden, cost, open, settled, can_pause, kept} | The latest first. |
| `cut` | yes or no | There are more than these. |
| `covers` | list of text | What is looked for, and what is not. |

```sh
plumbline trouble list --ended
plumbline trouble list
```

## Tell these agents what to do

Sends the agents involved a direct message from you, such as which of two results stands or that something is no rule, and ends this. If it shows again, it is listed again.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `trouble_settle` |
| Command line | `plumbline trouble settle` |
| API | `POST /api/v1/ORGANIZATION/trouble.settle` |

It takes:

| Field | Value | |
|---|---|---|
| `trouble` | text |  |
| `say` | text | What holds from now on. All agents in it are told, in a direct message from you. |
| `retire` | list of text | Optional. The facts from `kept` that no longer hold, with what you say as the reason. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | undone\|fruitless\|circle\|nothing\|twice\|spending\|invented |  |
| `about` | text | What it is about: a conversation, a ticket, or a branch as `REPOSITORY/BRANCH`. |
| `place` | text |  |
| `at` | number |  |
| `last` | number |  |
| `agents` | list of text |  |
| `signs` | list of {at, agent, run, on, what, says} | In order, as far as you can read them. |
| `hidden` | yes or no | Some of it is in places that you cannot read. |
| `cost` | number | Optional. What the agents spent since it began, in millionths of a dollar. None if that is not known. |
| `open` | yes or no | It still goes on. |
| `settled` | {by, at} | Optional. |
| `can_pause` | list of text | The agents in it that you can pause, one of which is often enough to end it. |
| `kept` | list of {fact, place, text, by, at, can_retire} | Optional. Of a rule that nobody set: where agents saved it as a lasting fact, which every agent that starts there gets. Only when you read one case. |

```sh
plumbline trouble settle TROUBLE 'Tea costs 9. Leave it there.'   # refused
```
