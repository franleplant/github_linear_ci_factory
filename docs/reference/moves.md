<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: moves

Everything that can be done with moves. [The guide](../guide/moves.md) explains how it fits together.

## Let work go on here

Has an agent here go on with work that your client sent, exactly as you read it. The hold on its ticket goes to that agent.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_accept` |
| Command line | `plumbline moves accept` |
| API | `POST /api/v1/ORGANIZATION/moves.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `move` | text |  |
| `digest` | text | The `digest` of what you read. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose work it is. Only they can accept it. |
| `by` | {member, client, run} | The client that sent it, which is all that vouches for what is in it. |
| `at` | number |  |
| `agent` | text | The agent that is to go on with it. |
| `place` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `state` | declined\|waits\|accepted |  |
| `answered_at` | number | Optional. |
| `run` | text | Optional. |
| `agent_name` | text |  |
| `digest` | text | Stands for exactly this content. Give it back when you accept. |

```sh
plumbline moves accept WORK DIGEST   # refused
```

## Do not let it go on here

Declines work that was sent here for you. Nothing begins, and the hold on its ticket stays where it is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_decline` |
| Command line | `plumbline moves decline` |
| API | `POST /api/v1/ORGANIZATION/moves.decline` |

It takes:

| Field | Value | |
|---|---|---|
| `move` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose work it is. Only they can accept it. |
| `by` | {member, client, run} | The client that sent it, which is all that vouches for what is in it. |
| `at` | number |  |
| `agent` | text | The agent that is to go on with it. |
| `place` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `state` | declined\|waits\|accepted |  |
| `answered_at` | number | Optional. |
| `run` | text | Optional. |
| `agent_name` | text |  |
| `digest` | text | Stands for exactly this content. Give it back when you accept. |

```sh
plumbline moves decline WORK   # refused
```

## Work that was sent

Exactly what a client of yours sent here: the conversation, the plan, the branch and the ticket.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_get` |
| Command line | `plumbline moves get` |
| API | `POST /api/v1/ORGANIZATION/moves.get` |

It takes:

| Field | Value | |
|---|---|---|
| `move` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose work it is. Only they can accept it. |
| `by` | {member, client, run} | The client that sent it, which is all that vouches for what is in it. |
| `at` | number |  |
| `agent` | text | The agent that is to go on with it. |
| `place` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `state` | declined\|waits\|accepted |  |
| `answered_at` | number | Optional. |
| `run` | text | Optional. |
| `agent_name` | text |  |
| `digest` | text | Stands for exactly this content. Give it back when you accept. |

```sh
plumbline moves get WORK   # refused
```

## Work sent here

Work with an agent that your own clients sent here, and what came of it. Nobody else sees this list.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_list` |
| Command line | `plumbline moves list` |
| API | `POST /api/v1/ORGANIZATION/moves.list` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, member, by, at, agent, place, work, left, state, answered_at, run, agent_name, digest} | Yours, the latest first. |

```sh
plumbline moves list
```

## What you would take

Shows exactly what you get if you take the work of an agent here to your own machine: the conversation, its plan, the branches it pushed and its ticket. Changes that it has not pushed stay behind.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_look` |
| Command line | `plumbline moves look` |
| API | `POST /api/v1/ORGANIZATION/moves.look` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `digest` | text | Stands for exactly this content. Give it back when you take the work. |

```sh
plumbline moves look RUN   # refused
```

## Send work here

Sends work with an agent from your own machine, so that an agent here goes on with it: the conversation, the plan, the branch you pushed and the ticket. Recognizable credentials are taken out. Nothing starts before the person whose work it is has read it here and accepted it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_send` |
| Command line | `plumbline moves send` |
| API | `POST /api/v1/ORGANIZATION/moves.send` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | The agent here that is to go on with it, by name or identifier. |
| `place` | text | The team or repository that it is work for, such as `team:core`. |
| `work` | {next, conversation, plan, changes, ticket} |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose work it is. Only they can accept it. |
| `by` | {member, client, run} | The client that sent it, which is all that vouches for what is in it. |
| `at` | number |  |
| `agent` | text | The agent that is to go on with it. |
| `place` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `state` | declined\|waits\|accepted |  |
| `answered_at` | number | Optional. |
| `run` | text | Optional. |
| `agent_name` | text |  |
| `digest` | text | Stands for exactly this content. Give it back when you accept. |

```sh
plumbline moves send Coder team:core '{"next": "Finish the tests"}'   # refused
```

## Take work with you

Ends the work of an agent here and gives it to you, to go on with on your own machine. You hold its ticket from then on. Refused if it went on since you looked, so pause it first if it is quick.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moves_take` |
| Command line | `plumbline moves take` |
| API | `POST /api/v1/ORGANIZATION/moves.take` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `digest` | text | The `digest` of what you looked at with `moves.look`. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `work` | {next, conversation, plan, changes, ticket} |  |
| `left` | {credentials, words} |  |
| `digest` | text | Stands for exactly this content. Give it back when you take the work. |

```sh
plumbline moves take RUN DIGEST   # refused
```
