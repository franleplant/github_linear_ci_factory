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
| `kind` | undone\|fruitless\|circle\|nothing\|twice\|spending\|invented\|passed_on |  |
| `about` | text | What it is about: a conversation, a ticket, or a branch as `REPOSITORY/BRANCH`. |
| `place` | text |  |
| `at` | number |  |
| `last` | number |  |
| `agents` | list of text |  |
| `signs` | list of {at, agent, run, on, what, says} | In order, as far as you can read them. |
| `hidden` | yes or no | Some of it is in places that you cannot read. |
| `cost` | number | Optional. What the agents spent since it began, in millionths of a dollar. None if that is not known. |
| `open` | yes or no | It still goes on. |
| `settled` | {by, at, say, stands, heard} | Optional. |
| `can_pause` | list of text | The agents in it that you can pause, one of which is often enough to end it. |
| `kept` | list of {fact, place, text, by, at, can_retire} | Optional. Of a rule that nobody set: where agents saved it as a lasting fact, which every agent that starts there gets. Only when you read one case. |
| `before` | {trouble, settled} | Optional. A person settled the same before, and it goes on. |
| `again` | text | Optional. The case in which it went on after this one was settled. |

```sh
plumbline trouble get TROUBLE   # refused, as there is none yet
```

## Say what you read of it

Says that you read what a person settled, from `trouble.mine`, so that people see whom it reached. Answers with what is left. With MCP this happens by itself.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `trouble_heard` |
| Command line | `plumbline trouble heard` |
| API | `POST /api/v1/ORGANIZATION/trouble.heard` |

It takes:

| Field | Value | |
|---|---|---|
| `troubles` | list of text | Those of `trouble.mine` that you read. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {trouble, about, say, stands, at} |  |

```sh
plumbline trouble heard TROUBLE
```

## Agents in each other's way

Where agents that you answer for waste effort: they undo each other, do the same work twice, take the same ticket and leave it one after the other, wait for each other or for nothing, or follow a rule that nobody set. It implies no fault, holds nothing up, and goes away by itself when it ends.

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
| `items` | list of {id, kind, about, place, at, last, agents, signs, hidden, cost, open, settled, can_pause, kept, before, again} | The latest first. |
| `cut` | yes or no | There are more than these. |
| `covers` | list of text | What is looked for, and what is not. |

```sh
plumbline trouble list --ended
plumbline trouble list
```

## What a person settled for you

What a person said within a week to settle something that you and other agents were in, and that you have not said you read. Empty for people. With MCP it comes with the next answer by itself.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `trouble_mine` |
| Command line | `plumbline trouble mine` |
| API | `POST /api/v1/ORGANIZATION/trouble.mine` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {trouble, about, say, stands, at} |  |

```sh
plumbline trouble mine
```

## Tell these agents what to do

Tells the agents involved, such as which of two results stands or that something is no rule, and ends this. Each gets it with the next thing it does here, and as a direct message from you. If it shows again, it is listed again.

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
| `stands` | text | Optional. Which one stands: the `on` of one of its `signs`, such as `pull:12`. Whoever changes that again is pointed out at once, and doing what you said is not. |
| `close_others` | yes or no | Optional. If they do the same work twice: also closes the pull requests other than the one that stands. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | undone\|fruitless\|circle\|nothing\|twice\|spending\|invented\|passed_on |  |
| `about` | text | What it is about: a conversation, a ticket, or a branch as `REPOSITORY/BRANCH`. |
| `place` | text |  |
| `at` | number |  |
| `last` | number |  |
| `agents` | list of text |  |
| `signs` | list of {at, agent, run, on, what, says} | In order, as far as you can read them. |
| `hidden` | yes or no | Some of it is in places that you cannot read. |
| `cost` | number | Optional. What the agents spent since it began, in millionths of a dollar. None if that is not known. |
| `open` | yes or no | It still goes on. |
| `settled` | {by, at, say, stands, heard} | Optional. |
| `can_pause` | list of text | The agents in it that you can pause, one of which is often enough to end it. |
| `kept` | list of {fact, place, text, by, at, can_retire} | Optional. Of a rule that nobody set: where agents saved it as a lasting fact, which every agent that starts there gets. Only when you read one case. |
| `before` | {trouble, settled} | Optional. A person settled the same before, and it goes on. |
| `again` | text | Optional. The case in which it went on after this one was settled. |

```sh
plumbline trouble settle TROUBLE 'Tea costs 9. Leave it there.'   # refused
```
