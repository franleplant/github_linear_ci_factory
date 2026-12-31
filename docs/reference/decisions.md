<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: decisions

Everything that can be done with decisions. [The guide](../guide/decisions.md) explains how it fits together.

## Answer

Chooses an option of an open decision, or answers in your own words. Only the first answer counts. To decide differently later, use `decisions.change`.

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
| `own_words` | text | Optional. If none of the options fits: the answer in your own words, up to 200 characters. It becomes one more option, so `option` is then their number, such as 2 where there are two. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
FIRST=$(plumbline decisions answer $WHERE 2 --own-words "On both, if it stays under 200 euros" --only id)
plumbline decisions answer $ASKED 0 --comment "The shops cannot replace their signs this year"
```

## Answer together

Gives one answer to the same question from several. They have to ask the same, with the same options, in the same place, and about the same kind of thing. A question that approves something is always answered by itself.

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
| `own_words` | text | Optional. If none of the options fits: the answer in your own words. `option` is then the number of options. |

It answers:

| Field | Value | |
|---|---|---|
| `answered` | list of {id, question, options, recommended, looked_up, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, workflow, case, found, instead_of, asked_again, would, settled, taken, or_else, handed, state, chosen, closed_by, closed_at, comment, replaced_by, hears, heard_at} |  |
| `over` | list of {id, question, options, recommended, looked_up, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, workflow, case, found, instead_of, asked_again, would, settled, taken, or_else, handed, state, chosen, closed_by, closed_at, comment, replaced_by, hears, heard_at} | Those that were over already, so this answer does not count for them. |

```sh
plumbline decisions answer-together --option 0 --decisions $ONE --decisions $TWO
```

## Answers to you

How the questions ended that you asked, as far as you have not said that you read it. Over MCP they come by themselves with whatever you do next, once.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_answers` |
| Command line | `plumbline decisions answers` |
| API | `POST /api/v1/ORGANIZATION/decisions.answers` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {decision, question, answer, own_words, why, answered_by, instead_of, about} |  |

```sh
plumbline decisions answers
```

## Ask for a decision

Asks a question with options where people talk. Say what happens for each option, which you recommend, and what happens if nobody answers in time. Go on with what does not depend on it. An agent is told the answer with the next thing it does here over MCP, or finds it with `decisions.answers`.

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
| `options` | list of {label, consequence, approves, own_words, does} | 2 to 9 options. |
| `recommended` | number | Optional. The option you would take, counted from 0. |
| `looked_up` | list of text | Optional. Where you looked for the answer first, and what it said, one sentence each. An object such as `ticket:k3f9` becomes a link. An agent should always say this. |
| `ask` | list of text | Optional. Members who should answer. With nobody named, anyone with write access can. If an agent that works elsewhere names nobody, whoever wrote the ticket is asked first, and then whoever gave it out or answers for the agent. |
| `or_else` | list of text | Optional. Members who are asked too if none of those in `ask` answered or took it within four hours. |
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
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
OPEN=$(plumbline decisions ask ticket:$TICKET "Which hinge?" '[{"label": "Brass"}, {"label": "Steel"}]' --only id)
TWO=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
ONE=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
```

## Change the answer

Decides differently what was already answered. The first answer stays on record, and a new decision that replaces it has the new answer. Whoever asked is told. What they did meanwhile is not taken back. With `send_back`, agents do again what they finished with the earlier answer.

| Through | Call |
|---|---|
| MCP | `decisions_change` |
| Command line | `plumbline decisions change` |
| API | `POST /api/v1/ORGANIZATION/decisions.change` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `option` | number | Counted from 0. |
| `comment` | text | Optional. Why, for whoever reads it later. |
| `own_words` | text | Optional. If none of the options fits: the answer in your own words, up to 200 characters. It becomes one more option, so `option` is then their number, such as 2 where there are two. |
| `send_back` | yes or no | Optional. Also send back what agents handed in or finished with the earlier answer, listed in `built_on` of the decision. Each ticket goes to its agent again, which reads the new answer first. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
plumbline decisions change $FIRST 0 --comment "The bags cost too much"
```

## End a standing answer

Asks people again from now on, also in runs that it already let go on: what they have not done yet, they ask again. What was done stays.

| Through | Call |
|---|---|
| MCP | `decisions_end_standing` |
| Command line | `plumbline decisions end-standing` |
| API | `POST /api/v1/ORGANIZATION/decisions.end_standing` |

It takes:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `version` | number | Goes up by one with each change. |
| `operation` | text | The kind of action, such as `tickets.cancel`. |
| `places` | list of text | All that is touched has to be in one of these places. |
| `most` | number | The most things that one run may change or make under it, with its helpers and the runs it starts. |
| `until` | number | Milliseconds since 1970. |
| `set_by` | text | The person whose answer it is. It ends when they could no longer give it themselves. |
| `set_at` | number |  |
| `removed` | yes or no | Optional. |

```sh
plumbline decisions end-standing $STANDING "I want to look at these again"   # refused, until a person confirms it
```

## Decision

A decision, its options, the ticket and goal it is for, what waits for it, and how it ended.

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
| `decision` | {id, question, options, recommended, looked_up, ask, told, needs_person, deadline, on_silence, asked_by, asked_at, conversation, message, place, about, run, step, workflow, case, found, instead_of, asked_again, would, settled, taken, or_else, handed, state, chosen, closed_by, closed_at, comment, replaced_by, hears, heard_at} |  |
| `can_answer` | yes or no | Whether you can answer it now. |
| `can_change` | yes or no | Optional. Whether you can decide it differently, with `decisions.change`. |
| `built_on` | list of {ticket, agent, finished} | Optional. What agents handed in or finished with this answer, or with one that it replaced, as far as you may send it back. `decisions.change` does that with `send_back`. |
| `asked_by` | {id, name, kind} |  |
| `closed_by` | {id, name, kind} | Optional. |
| `for` | {ticket, within, goal, waits} | What it is for, and what waits for an answer. |
| `waits_for` | list of {id, name, kind} | Who has it now: whoever took it, or else those it was asked of, or who stands in for them. Empty if anyone who can write may answer, and once it is over. |
| `decided_before` | list of {about, question, option, comment, by, client, place, at} | Optional. What people decided earlier about nearly the same question, where both you and whoever asks can read it. Only for one question that is still open. |
| `settled_by` | {id, name, kind} | Optional. Whose standing answer settled it, if one did. |
| `offer` | {operation, places, place_names, most, until, times} | Optional. You have answered this kind of question the same way several times. This would settle it from now on. Set it with `decisions.set_standing`, with these limits or your own. |

```sh
plumbline decisions get $ASKED
```

## Give back

Gives back a decision that you took, so that it waits for everyone who was asked again.

| Through | Call |
|---|---|
| MCP | `decisions_give_back` |
| Command line | `plumbline decisions give-back` |
| API | `POST /api/v1/ORGANIZATION/decisions.give_back` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
plumbline decisions give-back $OPEN
```

## Hand over

Hands an open decision that waits for you to another person, who has to be able to write where it was asked. Whoever asked sees who has it now.

| Through | Call |
|---|---|
| MCP | `decisions_hand_over` |
| Command line | `plumbline decisions hand-over` |
| API | `POST /api/v1/ORGANIZATION/decisions.hand_over` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `to` | text | The person who should answer instead of you. |
| `why` | text | Optional. Why them, or what they should know. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
plumbline decisions hand-over $OPEN $ZOE --why "Zoe chose the last ones"
```

## Say which answers you read

Says that you read these answers of `decisions.answers`, so that whoever answered sees that you know. Over MCP this happens by itself.

| Through | Call |
|---|---|
| MCP | `decisions_heard` |
| Command line | `plumbline decisions heard` |
| API | `POST /api/v1/ORGANIZATION/decisions.heard` |

It takes:

| Field | Value | |
|---|---|---|
| `decisions` | list of text | Those of `decisions.answers` that you read. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {decision, question, answer, own_words, why, answered_by, instead_of, about} |  |

```sh
plumbline decisions heard --decisions $FIRST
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
| `standing` | text | Optional. Only those that this standing answer settled. |
| `by` | text | Optional. Only those that this agent, person or workflow asked, such as `member:k3f9` or `workflow:k3f9`, open or not. |
| `closed` | yes or no | Optional. Those that are over, instead of those still open. |
| `text` | text | Optional. Only those with all of these words in the question, an option or the comment. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {decision, can_answer, can_change, built_on, asked_by, closed_by, for, waits_for, decided_before, settled_by, offer} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline decisions list --by member:$BOT
plumbline decisions list --standing $STANDING
plumbline decisions list --about ticket:$TICKET
```

## How much it asks

How many questions an agent or a workflow asked in the last 12 weeks, how long they waited, and how often the answer was the one it had recommended. Only questions that you can read are counted. To see them, use decisions.list.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_questions` |
| Command line | `plumbline decisions questions` |
| API | `POST /api/v1/ORGANIZATION/decisions.questions` |

It takes:

| Field | Value | |
|---|---|---|
| `by` | text | Who asked, such as `member:k3f9` or `workflow:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `asked` | number |  |
| `answered` | number | A person or an agent chose an option. |
| `settled` | number | Settled by a standing answer, so nobody was asked. |
| `expired` | number | Nobody answered in time. |
| `withdrawn` | number | Taken back, or whoever asked had ended. |
| `open` | number |  |
| `waited` | number | Optional. How long half of the answered ones waited at most, in milliseconds. |
| `longest` | number | Optional. How long the longest of the answered ones waited, in milliseconds. |
| `recommended` | number | Answered ones that recommended an option. |
| `followed` | number | Those of them where that option was chosen. |
| `more` | yes or no | There were more, and only the newest are counted. |

```sh
plumbline decisions questions member:$BOT
```

## Set a standing answer

Says yes in advance to a kind of question, within limits: which action, where, how much, and until when. Questions that would do exactly that are then settled without asking anyone, each one is recorded, and the run that asked is held to the limits. Changing one ends what it let runs do so far. An agent that works from outside has no run to hold, so its questions go to a person.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `decisions_set_standing` |
| Command line | `plumbline decisions set-standing` |
| API | `POST /api/v1/ORGANIZATION/decisions.set_standing` |

It takes:

| Field | Value | |
|---|---|---|
| `id` | text | Optional. The one to change. A new one, if left out. |
| `operation` | text | The kind of action that is agreed to, such as `tickets.cancel`. |
| `places` | list of text | Where: the organization, teams or repositories, such as `team:core`. You have to manage them. |
| `most` | number | The most things that one run may change or make under it, with its helpers and the runs it starts. |
| `until` | number | Until when, in milliseconds since 1970. At most a year from now. |
| `reason` | text | Why, for whoever wonders later that nobody was asked. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `version` | number | Goes up by one with each change. |
| `operation` | text | The kind of action, such as `tickets.cancel`. |
| `places` | list of text | All that is touched has to be in one of these places. |
| `most` | number | The most things that one run may change or make under it, with its helpers and the runs it starts. |
| `until` | number | Milliseconds since 1970. |
| `set_by` | text | The person whose answer it is. It ends when they could no longer give it themselves. |
| `set_at` | number |  |
| `removed` | yes or no | Optional. |

```sh
plumbline decisions set-standing tickets.cancel '["team:core"]' 5 $UNTIL "Duplicates can always be reopened"   # refused, so do it on its page
```

## Let someone answer for you

Hands all questions that wait for you, and what your agents ask for, to another person until a time you choose, such as while you are on leave. They can give your agents access that they could give themselves, let them spend more on a task, tell them what to do and end tasks. What is about a place where they cannot write still waits for you, and you can always answer yourself.

| Through | Call |
|---|---|
| MCP | `decisions_stand_in` |
| Command line | `plumbline decisions stand-in` |
| API | `POST /api/v1/ORGANIZATION/decisions.stand_in` |

It takes:

| Field | Value | |
|---|---|---|
| `to` | text | Optional. The person who answers for you. Left out, you answer yourself again. |
| `until` | number | Optional. Until when, in milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `yours` | {member, to, until, agents} | Optional. Who answers for you. |
| `others` | list of {member, to, until, agents} | For whom you answer. |

```sh
plumbline decisions stand-in
plumbline decisions stand-in --to $ZOE --until $UNTIL
```

## Who answers for whom

Who answers your questions for a while, and for whom you do.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_stand_ins` |
| Command line | `plumbline decisions stand-ins` |
| API | `POST /api/v1/ORGANIZATION/decisions.stand_ins` |

It answers:

| Field | Value | |
|---|---|---|
| `yours` | {member, to, until, agents} | Optional. Who answers for you. |
| `others` | list of {member, to, until, agents} | For whom you answer. |

```sh
plumbline decisions stand-ins
```

## Standing answers

The questions that people have settled in advance, where you can see them: which action, where, how much, until when, whose answer it is and how often it was used. To see the questions that one settled, use decisions.list.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `decisions_standing` |
| Command line | `plumbline decisions standing` |
| API | `POST /api/v1/ORGANIZATION/decisions.standing` |

```sh
plumbline decisions standing
STANDING=$(plumbline decisions standing --only 0.id)
```

## Take

Says that you will answer an open decision, so that the others who were asked need not. They see that you have it, and it waits only for you.

| Through | Call |
|---|---|
| MCP | `decisions_take` |
| Command line | `plumbline decisions take` |
| API | `POST /api/v1/ORGANIZATION/decisions.take` |

It takes:

| Field | Value | |
|---|---|---|
| `decision` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
plumbline decisions take $OPEN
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
| `options` | list of {label, consequence, approves, own_words, does} |  |
| `recommended` | number | Optional. The option that whoever asks would take, counted from 0. |
| `looked_up` | list of text | Optional. What whoever asks looked at first, in their words. |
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
| `workflow` | text | Optional. The workflow of the run that asked. |
| `case` | text | Optional. What that run is about, such as `ticket:k3f9`. Questions about different things are answered one by one. |
| `found` | list of {step, by, text} | Optional. What the steps before it found out, to be read before answering. |
| `instead_of` | text | Optional. An earlier decision that this one replaces. |
| `asked_again` | yes or no | Optional. A person asked again what was settled before, so only a person settles it now. |
| `would` | list of {option, operation, touches, accepts} | Optional. What the options would do, for those that say so. |
| `settled` | {answer, version, set_by} | Optional. It was settled by a standing answer, and nobody was asked. |
| `taken` | text | Optional. Who said that they will answer it. The others are not reminded of it any more. |
| `or_else` | list of text | Optional. Who is asked too if none of those named answered or took it in time. Empty once they were. |
| `handed` | list of {from, to, why, gone, at} | Optional. How it came to whoever has it now, if not by being asked. Oldest first. |
| `state` | open\|answered\|withdrawn\|expired |  |
| `chosen` | number | Optional. The option that was chosen, or taken when nobody answered. |
| `closed_by` | {member, client, run} | Optional. |
| `closed_at` | number | Optional. |
| `comment` | text | Optional. |
| `replaced_by` | text | Optional. The decision that replaces this one, because someone asked again or changed the answer. |
| `hears` | text | Optional. The member who waits to be told how it ended: an agent that works elsewhere, or whoever asked first if this changes an answer. |
| `heard_at` | number | Optional. When they were told, in milliseconds since 1970. |

```sh
plumbline decisions withdraw $AGAIN
```
