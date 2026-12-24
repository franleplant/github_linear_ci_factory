<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: decisions

Everything that can be done with decisions. [The guide](../guide/decisions.md) explains how it fits together.

## Answer

Chooses an option of an open decision. Only the first answer counts, and it cannot be changed.

| Through | Call |
|---|---|
| MCP | `decisions_answer` |
| Command line | `plumbline decisions answer` |
| API | `POST /api/v1/ORGANIZATION/decisions.answer` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `option` | number | Counted from 0. |
| `comment` | text | Optional. Why, for whoever reads it later. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `ask` | list of text | Who should answer. With nobody named, anyone with write access. |
| `told` | list of text | Optional. Whom it waits on although anyone who can write may answer. |
| `needs_person` | yes or no | Only a person can answer it, with their own sign-in. |
| `deadline` | number | Optional. |
| `on_silence` | stop\|wait\|{take} |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `conversation` | text |  |
| `message` | text |  |
| `place` | text |  |
| `about` | list of text | What the answer affects: a ticket, a pull request, a run. |
| `run` | text | Optional. The run and step that wait for it. |
| `step` | text | Optional. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |

```sh
plumbline decisions answer $ASKED 0 --comment "The shops cannot replace their signs this year"
```

## Answer together

Gives one answer to the same question from several. They have to ask the same, with the same options, in the same place, and about the same kind of thing. A question that approves something is always answered by itself.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `decisions_answer_together` |
| Command line | `plumbline decisions answer-together` |
| API | `POST /api/v1/ORGANIZATION/decisions.answer_together` |

It takes:

| Field | Value | |
|---|---|---|
| `decisions` | list of text | 1 to 100 open decisions. Leave out any that should have another answer. |
| `option` | number | Counted from 0. |
| `comment` | text | Optional. Why, for whoever reads it later. |

It answers:

| Field | Value | |
|---|---|---|
| `answered` | list of {id, question, options, recommended, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, instead_of, state, chosen, closed_by, closed_at, comment} |  |
| `over` | list of {id, question, options, recommended, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, instead_of, state, chosen, closed_by, closed_at, comment} | Those that were over already, so this answer does not count for them. |

```sh
plumbline decisions answer-together --option 0 --decisions $ONE --decisions $TWO
```

## Ask for a decision

Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time.

| Through | Call |
|---|---|
| MCP | `decisions_ask` |
| Command line | `plumbline decisions ask` |
| API | `POST /api/v1/ORGANIZATION/decisions.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text | Where to ask: `channel:…`, `thread:…`, or the object it is about, such as `ticket:k3f9`. |
| `question` | text |  |
| `options` | list of {label, consequence, approves} | 2 to 9 options. |
| `recommended` | number | Optional. The option you would take, counted from 0. |
| `ask` | list of text | Optional. Members who should answer. With nobody named, anyone with write access can. |
| `needs_person` | yes or no | Optional. Only a person can answer, with their own sign-in. |
| `deadline` | number | Optional. Milliseconds since 1970. |
| `on_silence` | stop\|wait\|{take} | Optional. What happens when nobody answers in time. |
| `about` | list of text | Optional. What the answer affects, such as `ticket:k3f9`. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `from_message` | text | Optional. Ask in reply to this message, which then links to the decision. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `ask` | list of text | Who should answer. With nobody named, anyone with write access. |
| `told` | list of text | Optional. Whom it waits on although anyone who can write may answer. |
| `needs_person` | yes or no | Only a person can answer it, with their own sign-in. |
| `deadline` | number | Optional. |
| `on_silence` | stop\|wait\|{take} |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `conversation` | text |  |
| `message` | text |  |
| `place` | text |  |
| `about` | list of text | What the answer affects: a ticket, a pull request, a run. |
| `run` | text | Optional. The run and step that wait for it. |
| `step` | text | Optional. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |

```sh
TWO=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
ONE=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
AGAIN=$(plumbline decisions ask ticket:$TICKET "Which color, now that the signs are paid for?" '[{"label": "Blue"}, {"label": "Green"}]' --instead-of $ASKED --only id)
```

## Decision

A decision, its options, and how it ended.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_get` |
| Command line | `plumbline decisions get` |
| API | `POST /api/v1/ORGANIZATION/decisions.get` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `decision` | {id, question, options, recommended, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, instead_of, state, chosen, closed_by, closed_at, comment} |  |
| `can_answer` | yes or no | Whether you can answer it now. |
| `asked_by` | {id, name, kind} |  |
| `closed_by` | {id, name, kind} | Optional. |

```sh
plumbline decisions get $ASKED
```

## Decisions

Decisions you can see, newest first: those still open, those waiting on you, or those about an object.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_list` |
| Command line | `plumbline decisions list` |
| API | `POST /api/v1/ORGANIZATION/decisions.list` |

It takes:

| Field | Value | |
|---|---|---|
| `mine` | yes or no | Optional. Only those that name you. |
| `about` | text | Optional. Only those that affect this object, such as `ticket:k3f9`, open or not. |
| `closed` | yes or no | Optional. Those that are over, instead of those still open. |
| `text` | text | Optional. Only those with all of these words in the question, an option or the comment. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {decision, can_answer, asked_by, closed_by} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline decisions list --about ticket:$TICKET
plumbline decisions list --mine
plumbline decisions list
```

## Withdraw

Closes a decision you asked for that is no longer needed.

| Through | Call |
|---|---|
| MCP | `decisions_withdraw` |
| Command line | `plumbline decisions withdraw` |
| API | `POST /api/v1/ORGANIZATION/decisions.withdraw` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `ask` | list of text | Who should answer. With nobody named, anyone with write access. |
| `told` | list of text | Optional. Whom it waits on although anyone who can write may answer. |
| `needs_person` | yes or no | Only a person can answer it, with their own sign-in. |
| `deadline` | number | Optional. |
| `on_silence` | stop\|wait\|{take} |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `conversation` | text |  |
| `message` | text |  |
| `place` | text |  |
| `about` | list of text | What the answer affects: a ticket, a pull request, a run. |
| `run` | text | Optional. The run and step that wait for it. |
| `step` | text | Optional. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |

```sh
plumbline decisions withdraw $AGAIN
```
