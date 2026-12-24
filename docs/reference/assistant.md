<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: assistant

Everything that can be done with assistant. [The guide](../guide/assistant.md) explains how it fits together.

## Let it pass on, or not

Lets your own agent send exactly this text to where it says, or not. From then on it can send words that you wrote yourself to that place without asking.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_answer` |
| Command line | `plumbline assistant answer` |
| API | `POST /api/v1/ORGANIZATION/assistant.answer` |

It takes:

| Field | Value | |
|---|---|---|
| `handed` | text |  |
| `text` | text | The text you were shown. It is refused if that is not what would be sent. |
| `agree` | yes or no | Whether it may go there. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose agent it was. |
| `agent` | text |  |
| `to` | text | Who it is for: `agent:ID` or `workflow:ID`. |
| `place` | text | The team or repository that it is work for, where others can read it. |
| `text` | text | Exactly what they were told, or would be. |
| `own_words` | yes or no | The person wrote these words themselves in the conversation. |
| `state` | done\|waits\|working\|failed\|declined |  |
| `note` | text | What went wrong, if something did. |
| `run` | text | Optional. The work itself. |
| `at` | number |  |
| `answered_at` | number | Optional. When the person agreed or declined, if they were asked. |
| `conversation` | text | The conversation it came from. |
| `to_name` | text | What whoever gets it is called. |
| `known_place` | yes or no | Something of yours went to this place before. |

```sh
plumbline assistant answer HANDED 'Please have the prices checked.' true   # refused, as only a person may
```

## Get an agent of your own

Makes an agent that works for you, and opens the direct conversation with it. It reads what the organization can read and changes nothing by itself. It hands work to other agents and workflows, and asks you before words go to a place for the first time.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_begin` |
| Command line | `plumbline assistant begin` |
| API | `POST /api/v1/ORGANIZATION/assistant.begin` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | What to call it. |
| `dollars_a_month` | number | Optional. The most it may spend in 30 days, in dollars. What the organization allows if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `agent` | text |  |
| `conversation` | text | The direct conversation, such as `channel:k3f9`. |
| `at` | number |  |

```sh
plumbline assistant begin Scout   # refused, as only a person may
```

## Let your own agent go

Ends the agent that works for you. What it has under way stops, what others do for it goes on, and the conversation stays for you to read. Nobody else can take it over.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_end` |
| Command line | `plumbline assistant end` |
| API | `POST /api/v1/ORGANIZATION/assistant.end` |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |

```sh
plumbline assistant end   # refused, as only a person may
```

## End a standing request

Has your own agent stop looking out for this.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_end_standing` |
| Command line | `plumbline assistant end-standing` |
| API | `POST /api/v1/ORGANIZATION/assistant.end_standing` |

It takes:

| Field | Value | |
|---|---|---|
| `standing` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text |  |
| `text` | text |  |
| `every` | hour\|day\|week | How often the agent looks. |
| `at` | number |  |
| `by` | {member, client, run} |  |
| `next` | number | When it looks next. |
| `looked` | number | Optional. When it last looked, and the run in which it did. |
| `run` | text | Optional. |
| `told` | number | Optional. When it last had something to say. |
| `conversation` | text |  |

```sh
plumbline assistant end-standing STANDING   # refused until you have one
```

## Hand on work

For an agent that works for one person: gives a part of what they want to another agent or a workflow. Use the person's own words where you can. The first time something goes to a place, and whenever the words are not the person's, they are shown the exact text and have to agree. You are told how it went in the conversation, so do not wait for it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_hand` |
| Command line | `plumbline assistant hand` |
| API | `POST /api/v1/ORGANIZATION/assistant.hand` |

It takes:

| Field | Value | |
|---|---|---|
| `to` | text | The agent or workflow that should do it, by name or identifier. |
| `place` | text | The team or repository that it is work for, such as `team:core`. |
| `text` | text | Everything they need to know, exactly as they should read it. They see nothing else of the conversation. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text | Whose agent it was. |
| `agent` | text |  |
| `to` | text | Who it is for: `agent:ID` or `workflow:ID`. |
| `place` | text | The team or repository that it is work for, where others can read it. |
| `text` | text | Exactly what they were told, or would be. |
| `own_words` | yes or no | The person wrote these words themselves in the conversation. |
| `state` | done\|waits\|working\|failed\|declined |  |
| `note` | text | What went wrong, if something did. |
| `run` | text | Optional. The work itself. |
| `at` | number |  |
| `answered_at` | number | Optional. When the person agreed or declined, if they were asked. |
| `conversation` | text | The conversation it came from. |
| `to_name` | text | What whoever gets it is called. |
| `known_place` | yes or no | Something of yours went to this place before. |

```sh
plumbline assistant hand Checker team:core 'Please have the prices checked.'   # refused, as only that agent can
```

## Rule for agents of one's own

Whether people here may have an agent of their own, and the most a new one may spend.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_policy` |
| Command line | `plumbline assistant policy` |
| API | `POST /api/v1/ORGANIZATION/assistant.policy` |

It answers:

| Field | Value | |
|---|---|---|
| `allowed` | yes or no |  |
| `dollars_a_month` | number | The most that a new one may spend in 30 days, in dollars. |
| `version` | number |  |
| `set_by` | {member, client, run} | Optional. |
| `set_at` | number |  |

```sh
plumbline assistant policy
```

## Set the rule for agents of one's own

Lets people have an agent of their own, up to an amount a month, or not. Turned off, those there are wait until it is on again. Only a person can set it. Anyone else can propose it with `rules.propose`.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_set_policy` |
| Command line | `plumbline assistant set-policy` |
| API | `POST /api/v1/ORGANIZATION/assistant.set_policy` |

It takes:

| Field | Value | |
|---|---|---|
| `allowed` | yes or no |  |
| `dollars_a_month` | number | The most that a new one may spend in 30 days. Those there are keep their limit. |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `allowed` | yes or no |  |
| `dollars_a_month` | number | The most that a new one may spend in 30 days, in dollars. |
| `version` | number |  |
| `set_by` | {member, client, run} | Optional. |
| `set_at` | number |  |

```sh
plumbline assistant set-policy true 20 'We try it first.'   # refused, as only a person may
```

## Set a standing request

Has your own agent look out for something from now on, every hour, day or week, and write to you when there is something to say. Changes one if you name it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_set_standing` |
| Command line | `plumbline assistant set-standing` |
| API | `POST /api/v1/ORGANIZATION/assistant.set_standing` |

It takes:

| Field | Value | |
|---|---|---|
| `standing` | text | Optional. To change one there is. A new one if left out. |
| `text` | text | What to look out for, such as "tell me when a customer reports a payment problem". |
| `every` | hour\|day\|week | How often to look. Each time costs something. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `member` | text |  |
| `text` | text |  |
| `every` | hour\|day\|week | How often the agent looks. |
| `at` | number |  |
| `by` | {member, client, run} |  |
| `next` | number | When it looks next. |
| `looked` | number | Optional. When it last looked, and the run in which it did. |
| `run` | text | Optional. |
| `told` | number | Optional. When it last had something to say. |
| `conversation` | text |  |

```sh
plumbline assistant set-standing 'Tell me when a customer reports a payment problem.' day   # refused until you have one
```

## Your own agent

The agent that works for you across Plumbline: where you talk with it, whom it asked for what in which words, what waits for you to agree, and what you told it to look out for.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `assistant_show` |
| Command line | `plumbline assistant show` |
| API | `POST /api/v1/ORGANIZATION/assistant.show` |

It answers:

| Field | Value | |
|---|---|---|
| `yours` | {member, agent, conversation, at} | Optional. |
| `allowed` | yes or no | The organization lets people have one. |
| `dollars_a_month` | number | The most a new one may spend in 30 days, in dollars. |
| `handed` | list of {id, member, agent, to, place, text, own_words, state, note, run, at, answered_at, conversation, to_name, known_place} | Everything it asked of others, the latest first, with the exact text. |
| `standing` | list of {id, member, text, every, at, by, next, looked, run, told, conversation} |  |

```sh
plumbline assistant show
```
