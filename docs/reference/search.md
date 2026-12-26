<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: search

Everything that can be done with search. [The guide](../guide/search.md) explains how it fits together.

## Answer

The answer to a question you asked, as far as it is known, with the sources of everything it says.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_answer` |
| Command line | `plumbline search answer` |
| API | `POST /api/v1/ORGANIZATION/search.answer` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text | The identifier that asking gave. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `about` | text | Optional. The object you were looking at when you asked. |
| `at` | number | Milliseconds since 1970. |
| `state` | answered\|looking\|not_in_sources\|{failed} |  |
| `searches` | list of text | What was searched for. |
| `answer` | list of {text, sources} |  |
| `sources` | list of {about, title} |  |
| `withheld` | yes or no | Parts are left out, because you cannot read what they rest on any more. |

```sh
plumbline search answer k3f9a2 # refused, because nobody asked this
```

## Ask a question

Asks a question in plain language about anything you can read, such as why something was changed. A model answers from what it finds, with its sources, or says that they do not answer it. Read the answer with search.answer.

| Through | Call |
|---|---|
| MCP | `search_ask` |
| Command line | `plumbline search ask` |
| API | `POST /api/v1/ORGANIZATION/search.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text | The question, as you would ask a colleague. |
| `about` | text | Optional. The object you are looking at, such as `ticket:k3f9`. It is the first source, so you can ask about "this". |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `question` | text |  |
| `about` | text | Optional. The object you were looking at when you asked. |
| `at` | number | Milliseconds since 1970. |
| `state` | answered\|looking\|not_in_sources\|{failed} |  |
| `searches` | list of text | What was searched for. |
| `answer` | list of {text, sources} |  |
| `sources` | list of {about, title} |  |
| `withheld` | yes or no | Parts are left out, because you cannot read what they rest on any more. |

```sh
plumbline search ask "Why does the harbour crane stick?" # refused until someone connects a model
```

## Search everything

Finds tickets, pull requests, documents, runs, people and everything else that you can read, by their words. What is written now is found within a minute.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_find` |
| Command line | `plumbline search find` |
| API | `POST /api/v1/ORGANIZATION/search.find` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. Words to look for. Each has to be there, or be the beginning of a word there. Words in quotes have to be there exactly so. Can be empty, to see the latest that the filters let by. |
| `kinds` | list of text | Optional. Only these kinds, such as `ticket` or `pull`. All kinds if left out. |
| `place` | text | Optional. Only in this place, such as `team:core` or `repo:k3f9`. |
| `who` | text | Optional. Only what this member made or works on. |
| `open` | yes or no | Optional. Only what is still open, or only what is closed. |
| `since` | number | Optional. Only what changed since this time, in milliseconds since 1970. |
| `about` | text | Optional. The object you are looking at, such as `ticket:k3f9`. Up to 5 things that are directly connected to it come first, if they fit. Everything else that fits is still found. |
| `after` | text | Optional. From the previous page. Everything else has to be the same as it was there. |
| `limit` | number | Optional. How many at most, up to 50. 20 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {subject, title, extract, place, open, stands, at, near} | Best first: those with every word in the title, then the latest. Before them comes what is connected to `about`. |
| `next` | text | Optional. Pass as `after` to go on. Absent when nothing else fits. |

```sh
plumbline search find --text "crane" --kinds decision --open
plumbline search find --text crane --about ticket:$CRANE
plumbline search find --place team:core --who $ME
```

## Already written about it

Passages in documents, tickets, messages and goals that have most of the telling words of an open question, where both you and whoever asked can read them. The answer may be there already. They are found by their words, so read them before you rely on them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_known` |
| Command line | `plumbline search known` |
| API | `POST /api/v1/ORGANIZATION/search.known` |

It takes:

| Field | Value | |
|---|---|---|
| `question` | text | A question that is still open, such as `decision:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `passages` | list of {about, title, text, stands, at} | Those that share the most words with the question first. |

```sh
plumbline search known decision:$Q
```

## Where words come from

Who wrote a word or a name first, where and when, and whether any person ever wrote it or only agents did. Use it when you meet a word or a rule that you do not know. It goes by what is written in tickets, notes, messages, pull requests, documents and saved facts that you can read, and not by code. What was written less than a minute ago may be missing.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_origin` |
| Command line | `plumbline search origin` |
| API | `POST /api/v1/ORGANIZATION/search.origin` |

It takes:

| Field | Value | |
|---|---|---|
| `words` | text | A word or a short name, exactly as it is used, such as `cold lane`. One or many of it is the same. |

It answers:

| Field | Value | |
|---|---|---|
| `words` | text | The words as they were looked for: without marks around them, and for one if they were for many. Explain them with `memory.save` under this word. |
| `first` | {about, title, by, at, text, changed} | Optional. The earliest that you can read. Absent if nothing that you can read has the words. |
| `first_person` | {about, title, by, at, text, changed} | Optional. The earliest by a person. Absent if only agents wrote it, as far as you can read. |
| `places` | number | How many tickets, messages and other things have the words, and how many members wrote them. |
| `people` | number |  |
| `agents` | number |  |
| `more` | yes or no | So many have the words that not all were looked at, so there may be an earlier one. |

```sh
plumbline search origin "amber halo"
```

## Your questions

What you asked in the last 90 days. Nobody else sees it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_questions` |
| Command line | `plumbline search questions` |
| API | `POST /api/v1/ORGANIZATION/search.questions` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, question, at} | The latest first, at most 20. |
| `ready` | yes or no | Someone connected a model, so questions can be answered. |

```sh
plumbline search questions
```

## Suggest an action

Works out from your own words which one action you mean. A model picks it and Plumbline checks that you could do it. Nothing is carried out until you agree. Read what came of it with search.suggestion.

| Through | Call |
|---|---|
| MCP | `search_suggest` |
| Command line | `plumbline search suggest` |
| API | `POST /api/v1/ORGANIZATION/search.suggest` |

It takes:

| Field | Value | |
|---|---|---|
| `words` | text | What you want done, as you would tell a colleague. |
| `about` | text | Optional. The object you are looking at, such as `ticket:k3f9`, so that you can say "this". |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `words` | text |  |
| `about` | text | Optional. The object you were looking at. |
| `at` | number | Milliseconds since 1970. |
| `state` | looking\|ready\|done\|{cannot} |  |
| `action` | {op, input, title, says, happens, touches, names, destructive, needs_person, expect} | Optional. |

```sh
plumbline search suggest "Close the ticket about the crane" --about ticket:$CRANE # refused until someone connects a model
```

## Suggested action

The action that was worked out from your words: the operation, its exact input, what would happen and what it touches, or why there is none. Nothing has changed until you carry it out.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `search_suggestion` |
| Command line | `plumbline search suggestion` |
| API | `POST /api/v1/ORGANIZATION/search.suggestion` |

It takes:

| Field | Value | |
|---|---|---|
| `suggestion` | text | The identifier that you were given for your words. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `words` | text |  |
| `about` | text | Optional. The object you were looking at. |
| `at` | number | Milliseconds since 1970. |
| `state` | looking\|ready\|done\|{cannot} |  |
| `action` | {op, input, title, says, happens, touches, names, destructive, needs_person, expect} | Optional. |

```sh
plumbline search suggestion k3f9a2 # refused, because nobody asked for this
```
