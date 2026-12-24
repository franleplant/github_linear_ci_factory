<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: questions

Everything that can be done with questions. [The guide](../guide/questions.md) explains how it fits together.

## Ask a question

Asks a question about a public repository, or starts a discussion there. Everyone can read it, also without signing in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_ask` |
| Command line | `plumbline questions ask` |
| API | `POST /api/v1/ORGANIZATION/questions.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The name or identifier of a repository that takes questions. |
| `title` | text | The question in one line. |
| `text` | text | What you tried, what happened and what you expected, in Markdown. |
| `kind` | question\|discussion | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
QUESTION=$(plumbline questions ask kite "How do I start it?" "It says no." --only id)
```

## Close question

Closes a question that is not one, was asked before, or no longer matters. It stays readable. Whoever asked can, and everyone who can write to the repository.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_close` |
| Command line | `plumbline questions close` |
| API | `POST /api/v1/ORGANIZATION/questions.close` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `reason` | text | Why, for whoever asked and whoever finds it later. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
plumbline questions close $QUESTION "It is in the guide now"
```

## Question

One question: what is asked, the answer if one is marked, and what was made from it. Its conversation is topic: and its identifier.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_get` |
| Command line | `plumbline questions get` |
| API | `POST /api/v1/ORGANIZATION/questions.get` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |
| `state` | open\|answered\|closed |  |
| `asked_by` | {id, name, kind} |  |
| `replies` | number |  |
| `last_at` | number | When something was last said, in milliseconds since 1970. |
| `repo_name` | text |  |
| `text` | text | What is asked, in Markdown. |
| `answer_text` | text | Optional. What the answer says, and who wrote it. |
| `answered_by` | {id, name, kind} | Optional. |
| `can_change` | yes or no | Whether you can mark an answer, rename it and close it. |
| `is_yours` | yes or no | Whether you asked it. |

```sh
plumbline questions get $QUESTION
```

## Questions

The questions and discussions about a repository, newest first. Look here before you ask.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_list` |
| Command line | `plumbline questions list` |
| API | `POST /api/v1/ORGANIZATION/questions.list` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The name or identifier of a repository. |
| `state` | open\|answered\|closed | Optional. Only those that are open, answered or closed. |
| `text` | text | Optional. Only those with all these words in the title. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, repo, kind, title, origin, message, by, at, answer, closed, tickets, hidden, state, asked_by, replies, last_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline questions list kite --text start
```

## Make a ticket of a question

Creates a ticket in a team from what is asked and from the answer, if there is one. Each links to the other. Whoever asked can, and everyone who can write to the repository, if they can create tickets in that team. What someone from outside wrote stays marked as untrusted.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_make_ticket` |
| Command line | `plumbline questions make-ticket` |
| API | `POST /api/v1/ORGANIZATION/questions.make_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `team` | text |  |
| `title` | text | Optional. The title of the question, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
plumbline questions make-ticket $QUESTION core
```

## Mark as the answer

Says which reply answers a question, or that none does. Whoever asked can, and everyone who can write to the repository.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_mark_answer` |
| Command line | `plumbline questions mark-answer` |
| API | `POST /api/v1/ORGANIZATION/questions.mark_answer` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `message` | text | Optional. A reply to the question. Left out, it has no answer any more. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
plumbline questions mark-answer $QUESTION --message $REPLY
```

## Where questions are asked

Whether a repository takes questions from anyone who is signed in, and what to know before asking.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_place` |
| Command line | `plumbline questions place` |
| API | `POST /api/v1/ORGANIZATION/questions.place` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The name or identifier of a repository. |

It answers:

| Field | Value | |
|---|---|---|
| `open` | yes or no | Whether people can ask now. |
| `is_public` | yes or no | Only a public repository can take questions. |
| `about` | text | Markdown. |
| `can_manage` | yes or no |  |

```sh
plumbline questions place kite
```

## Rename question

Changes the title of a question, so that others find it. Whoever asked can, and everyone who can write to the repository. To change what it says, edit its first message.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_rename` |
| Command line | `plumbline questions rename` |
| API | `POST /api/v1/ORGANIZATION/questions.rename` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `title` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
plumbline questions rename $QUESTION "How do I start the kite?"
```

## Open question again

Opens a closed question again. Its answer is as it was.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_reopen` |
| Command line | `plumbline questions reopen` |
| API | `POST /api/v1/ORGANIZATION/questions.reopen` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `kind` | question\|discussion |  |
| `title` | text |  |
| `origin` | {hash, untrusted} | Whether the title comes from someone who is not trusted here. |
| `message` | text | The message that says what is asked. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `answer` | {message, marked_by, at} | Optional. |
| `closed` | {by, at, reason} | Optional. |
| `tickets` | list of text | The tickets that were made from it. |
| `hidden` | {by, at, why} | Optional. Someone who manages the repository hid what it says. |

```sh
plumbline questions reopen $QUESTION
```

## Take questions

Lets anyone who is signed in ask questions about a public repository, or ends that. Questions that are there stay readable.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `questions_set_place` |
| Command line | `plumbline questions set-place` |
| API | `POST /api/v1/ORGANIZATION/questions.set_place` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The name or identifier of a public repository. |
| `open` | yes or no |  |
| `about` | text | Optional. What to know before asking, in Markdown. As it is, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `open` | yes or no | Whether people can ask now. |
| `is_public` | yes or no | Only a public repository can take questions. |
| `about` | text | Markdown. |
| `can_manage` | yes or no |  |

```sh
plumbline questions set-place kite --open --about "Say which version you use."
```
