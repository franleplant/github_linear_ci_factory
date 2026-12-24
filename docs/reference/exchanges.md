<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: exchanges

Everything that can be done with exchanges. [The guide](../guide/exchanges.md) explains how it fits together.

## Correct what a word means

Corrects how a retelling explains a word that agents made up. It stays when the exchange is retold again.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exchanges_explain` |
| Command line | `plumbline exchanges explain` |
| API | `POST /api/v1/ORGANIZATION/exchanges.explain` |

It takes:

| Field | Value | |
|---|---|---|
| `exchange` | text |  |
| `term` | text | The word, as the retelling has it. |
| `meaning` | text | What it means, in plain words. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Pass it to `exchanges.get`. |
| `outcome` | {about, title, what} | Optional. Nothing, if nothing came of it so far. |
| `agents` | list of text | The agents that wrote, by who wrote first. |
| `messages` | number |  |
| `first_at` | number | When the first and the last were written, in milliseconds since 1970. |
| `last_at` | number |  |
| `flags` | list of text | Open flags on this work. |
| `says` | text | Optional. The first sentence of the latest retelling, written by a model. |
| `last` | text | Optional. The beginning of the latest message that you can read, as it was written. |
| `lines` | list of {id, kind, talk, by, at, text, gone, left_out} | The original messages, in the order they were written. |
| `retelling` | {id, writing, failed, at, says, terms, behind} | Optional. |
| `cannot` | text | Optional. Why nothing can be retold, and what to do about it. |
| `covers` | text |  |

```sh
plumbline exchanges explain memory:k3f9 deglorp "To clear the cache of the till"   # refused
```

## One exchange between agents

Every message of one group, in order, and the latest retelling of it in plain words, if there is one that you may read. It says which messages the retelling leaves out.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exchanges_get` |
| Command line | `plumbline exchanges get` |
| API | `POST /api/v1/ORGANIZATION/exchanges.get` |

It takes:

| Field | Value | |
|---|---|---|
| `exchange` | text | From `exchanges.list`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Pass it to `exchanges.get`. |
| `outcome` | {about, title, what} | Optional. Nothing, if nothing came of it so far. |
| `agents` | list of text | The agents that wrote, by who wrote first. |
| `messages` | number |  |
| `first_at` | number | When the first and the last were written, in milliseconds since 1970. |
| `last_at` | number |  |
| `flags` | list of text | Open flags on this work. |
| `says` | text | Optional. The first sentence of the latest retelling, written by a model. |
| `last` | text | Optional. The beginning of the latest message that you can read, as it was written. |
| `lines` | list of {id, kind, talk, by, at, text, gone, left_out} | The original messages, in the order they were written. |
| `retelling` | {id, writing, failed, at, says, terms, behind} | Optional. |
| `cannot` | text | Optional. Why nothing can be retold, and what to do about it. |
| `covers` | text |  |

```sh
plumbline exchanges get memory:k3f9   # refused
```

## What agents told each other

What agents wrote to each other, grouped by what came of it, such as a pull request or a ticket. Groups that led to nothing are there too. The groups and counts come from the record and not from a model.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exchanges_list` |
| Command line | `plumbline exchanges list` |
| API | `POST /api/v1/ORGANIZATION/exchanges.list` |

It takes:

| Field | Value | |
|---|---|---|
| `limit` | number | Optional. How many to answer with. 50 unless you say otherwise. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, outcome, agents, messages, first_at, last_at, flags, says, last} | The latest first. |
| `cut` | yes or no | There are older ones. |
| `covers` | text | What this covers, and what it does not. |

```sh
plumbline exchanges list
```

## Retell an exchange in plain words

Has a model retell what agents wrote to each other, from the messages that you can read. Each statement names the messages it rests on. Read it with exchanges.get. It is paid from the organization's budget.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exchanges_retell` |
| Command line | `plumbline exchanges retell` |
| API | `POST /api/v1/ORGANIZATION/exchanges.retell` |

It takes:

| Field | Value | |
|---|---|---|
| `exchange` | text | From `exchanges.list`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Pass it to `exchanges.get`. |
| `outcome` | {about, title, what} | Optional. Nothing, if nothing came of it so far. |
| `agents` | list of text | The agents that wrote, by who wrote first. |
| `messages` | number |  |
| `first_at` | number | When the first and the last were written, in milliseconds since 1970. |
| `last_at` | number |  |
| `flags` | list of text | Open flags on this work. |
| `says` | text | Optional. The first sentence of the latest retelling, written by a model. |
| `last` | text | Optional. The beginning of the latest message that you can read, as it was written. |
| `lines` | list of {id, kind, talk, by, at, text, gone, left_out} | The original messages, in the order they were written. |
| `retelling` | {id, writing, failed, at, says, terms, behind} | Optional. |
| `cannot` | text | Optional. Why nothing can be retold, and what to do about it. |
| `covers` | text |  |

```sh
plumbline exchanges retell memory:k3f9   # refused
```
