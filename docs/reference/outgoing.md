<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: outgoing

Everything that can be done with outgoing. [The guide](../guide/outgoing.md) explains how it fits together.

## Outgoing address

One address that is told what happens, and the key that checks what it is sent.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `outgoing_address` |
| Command line | `plumbline outgoing address` |
| API | `POST /api/v1/ORGANIZATION/outgoing.address` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `url` | text |  |
| `place` | text |  |
| `kinds` | list of text | The kinds of event it is sent. Empty for all. |
| `active` | yes or no |  |
| `problem` | text | Optional. Why it is not active, if Plumbline stopped it. |
| `by` | text | Whoever set it up. It is sent only what they can see. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `created` | number | Milliseconds since 1970. |
| `public_key` | text | Checks the signature on what arrives. |

```sh
plumbline outgoing address $SITE
```

## New outgoing address

Sends what happens to a web address of yours, as signed web requests. It gets only what you can see yourself.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `outgoing_create` |
| Command line | `plumbline outgoing create` |
| API | `POST /api/v1/ORGANIZATION/outgoing.create` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `url` | text | Such as `https://example.com/plumbline`. |
| `kinds` | list of text | Optional. The kinds of event to send, such as `ticket.closed`, or `ticket.` for all about tickets. All kinds, if left out. |
| `place` | text | Optional. Only what happens here, such as `team:core`. The whole organization, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `url` | text |  |
| `place` | text |  |
| `kinds` | list of text | The kinds of event it is sent. Empty for all. |
| `active` | yes or no |  |
| `problem` | text | Optional. Why it is not active, if Plumbline stopped it. |
| `by` | text | Whoever set it up. It is sent only what they can see. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `created` | number | Milliseconds since 1970. |
| `public_key` | text | Checks the signature on what arrives. |

```sh
SITE=$(plumbline outgoing create "Our site" https://example.com/plumbline --kinds ticket.closed --kinds team. --only id)
SITE=$(plumbline outgoing create "Our site" https://example.com/plumbline --only id)
```

## Deliveries

What was sent to an address, newest first, with each attempt and what came of it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `outgoing_deliveries` |
| Command line | `plumbline outgoing deliveries` |
| API | `POST /api/v1/ORGANIZATION/outgoing.deliveries` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |
| `failed` | yes or no | Optional. Only those whose every attempt failed. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, address, kind, place, body, state, created, next, attempts, failures, turn} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline outgoing deliveries $SITE --failed
```

## Delivery

One web request: exactly what is sent, and each attempt.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `outgoing_delivery` |
| Command line | `plumbline outgoing delivery` |
| API | `POST /api/v1/ORGANIZATION/outgoing.delivery` |

It takes:

| Field | Value | |
|---|---|---|
| `delivery` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Sent as `webhook-id`, and the same each time this is sent. |
| `address` | text |  |
| `kind` | text | The kind of event, such as `ticket.closed`. |
| `place` | text |  |
| `body` | text | Exactly what is sent. |
| `state` | delivered\|waiting\|failed |  |
| `created` | number | Milliseconds since 1970. |
| `next` | number | Optional. When it is sent next, if it is. Milliseconds since 1970. |
| `attempts` | list of {at, status, problem, milliseconds} | The latest 20. |
| `failures` | number | How often it has failed since it was made or last repeated. |
| `turn` | number | Optional. How often it was put on its way, for the first time or again. |

```sh
plumbline outgoing delivery $TEST
```

## Edit outgoing address

Changes where events are sent, which ones, or whether they are sent at all. From then on it is sent what you can see.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `outgoing_edit` |
| Command line | `plumbline outgoing edit` |
| API | `POST /api/v1/ORGANIZATION/outgoing.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |
| `name` | text | Optional. |
| `url` | text | Optional. |
| `kinds` | list of text | Optional. |
| `active` | yes or no | Optional. Stops and starts it. What happens while it is stopped is not sent later. |
| `new_key` | yes or no | Optional. Make a new signing key. What is sent from then on is signed with it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `url` | text |  |
| `place` | text |  |
| `kinds` | list of text | The kinds of event it is sent. Empty for all. |
| `active` | yes or no |  |
| `problem` | text | Optional. Why it is not active, if Plumbline stopped it. |
| `by` | text | Whoever set it up. It is sent only what they can see. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `created` | number | Milliseconds since 1970. |
| `public_key` | text | Checks the signature on what arrives. |

```sh
plumbline outgoing edit $SITE --active=false
plumbline outgoing edit $SITE --new-key
```

## Outgoing web requests

The addresses you manage that are told what happens in the organization.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `outgoing_list` |
| Command line | `plumbline outgoing list` |
| API | `POST /api/v1/ORGANIZATION/outgoing.list` |

It answers:

| Field | Value | |
|---|---|---|
| `addresses` | list of {id, name, url, place, kinds, active, problem, by, client, created, public_key} |  |

```sh
plumbline outgoing list
```

## Remove outgoing address

Stops sending to an address for good. What is still on its way is not sent.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `outgoing_remove` |
| Command line | `plumbline outgoing remove` |
| API | `POST /api/v1/ORGANIZATION/outgoing.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |

```sh
plumbline outgoing remove $SITE
```

## Send again

Sends a request again now, with the same id and content, whether or not it arrived before.

| Through | Call |
|---|---|
| MCP | `outgoing_repeat` |
| Command line | `plumbline outgoing repeat` |
| API | `POST /api/v1/ORGANIZATION/outgoing.repeat` |

It takes:

| Field | Value | |
|---|---|---|
| `delivery` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Sent as `webhook-id`, and the same each time this is sent. |
| `address` | text |  |
| `kind` | text | The kind of event, such as `ticket.closed`. |
| `place` | text |  |
| `body` | text | Exactly what is sent. |
| `state` | delivered\|waiting\|failed |  |
| `created` | number | Milliseconds since 1970. |
| `next` | number | Optional. When it is sent next, if it is. Milliseconds since 1970. |
| `attempts` | list of {at, status, problem, milliseconds} | The latest 20. |
| `failures` | number | How often it has failed since it was made or last repeated. |
| `turn` | number | Optional. How often it was put on its way, for the first time or again. |

```sh
plumbline outgoing repeat $TEST
```

## Send all that failed again

Sends every request to an address again whose attempts all failed, a few at a time. Answers at once with the work, to follow or cancel.

| Through | Call |
|---|---|
| MCP | `outgoing_repeat_failed` |
| Command line | `plumbline outgoing repeat-failed` |
| API | `POST /api/v1/ORGANIZATION/outgoing.repeat_failed` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `operation` | text | The operation that started it. |
| `subject` | text | What it works on, such as `outgoing_address:k3f9`. |
| `place` | text |  |
| `by` | text | Who started it. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `run` | text | Optional. The run it came from, if it came from one. |
| `state` | going\|finished\|cancelled\|failed |  |
| `done` | number | How many of `of` are done. |
| `of` | number | Optional. Absent while it is not known. |
| `problem` | text | Optional. Why it failed, and what to do. |
| `started` | number | Milliseconds since 1970. |
| `ended` | number | Optional. Milliseconds since 1970. Absent while it goes on. |

```sh
plumbline outgoing repeat-failed $SITE
WORK=$(plumbline outgoing repeat-failed $SITE --only id)
```

## Send a test

Sends a request of the kind outgoing.test to an address now, to see whether it arrives.

| Through | Call |
|---|---|
| MCP | `outgoing_try` |
| Command line | `plumbline outgoing try` |
| API | `POST /api/v1/ORGANIZATION/outgoing.try` |

It takes:

| Field | Value | |
|---|---|---|
| `address` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Sent as `webhook-id`, and the same each time this is sent. |
| `address` | text |  |
| `kind` | text | The kind of event, such as `ticket.closed`. |
| `place` | text |  |
| `body` | text | Exactly what is sent. |
| `state` | delivered\|waiting\|failed |  |
| `created` | number | Milliseconds since 1970. |
| `next` | number | Optional. When it is sent next, if it is. Milliseconds since 1970. |
| `attempts` | list of {at, status, problem, milliseconds} | The latest 20. |
| `failures` | number | How often it has failed since it was made or last repeated. |
| `turn` | number | Optional. How often it was put on its way, for the first time or again. |

```sh
TEST=$(plumbline outgoing try $SITE --only id)
plumbline outgoing try $SITE
```
