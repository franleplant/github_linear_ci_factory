<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: intake

Everything that can be done with intake. [The guide](../guide/intake.md) explains how it fits together.

## Add to message

Adds something to what you sent through a public form. Needs only the code from when you sent it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_add` |
| Command line | `plumbline intake add` |
| API | `POST /api/v1/ORGANIZATION/intake.add` |

It takes:

| Field | Value | |
|---|---|---|
| `code` | text |  |
| `text` | text |  |

```sh
plumbline intake add $CODE "It works in another browser."
```

## Public form

What a team's public form says. Anyone can read it, without signing in.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_form` |
| Command line | `plumbline intake form` |
| API | `POST /api/v1/ORGANIZATION/intake.form` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `name` | text |  |
| `introduction` | text |  |

```sh
plumbline intake form core
```

## Receive email

Takes in one email for a team, for whoever runs the mail server. A new one becomes a ticket in triage. An answer to an update is added to its ticket.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_receive_mail` |
| Command line | `plumbline intake receive-mail` |
| API | `POST /api/v1/ORGANIZATION/intake.receive_mail` |

It takes:

| Field | Value | |
|---|---|---|
| `to` | text | The address it was sent to, which is the one in the team's settings. |
| `from` | text | Whom it is from, as checked by the mail server. |
| `subject` | text |  |
| `text` | text |  |
| `team` | text |  |

```sh
plumbline intake receive-mail help@shop.example.com ben@example.com "The invoice is wrong" "The sum has one zero too many." core
```

## How it stands

How something you sent through a public form stands, and what the team said about it. Needs only the code from when you sent it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_status` |
| Command line | `plumbline intake status` |
| API | `POST /api/v1/ORGANIZATION/intake.status` |

It takes:

| Field | Value | |
|---|---|---|
| `code` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `title` | text |  |
| `sent_at` | number |  |
| `progress` | started\|done\|received\|planned\|closed |  |
| `said` | list of {at, from_team, text} |  |

```sh
plumbline intake status $CODE
```

## Send to team

Sends something to a team through its public form, without signing in. It lands in triage. Keep the code to see later how it stands.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_submit` |
| Command line | `plumbline intake submit` |
| API | `POST /api/v1/ORGANIZATION/intake.submit` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `title` | text |  |
| `text` | text | Optional. |
| `email` | text | Optional. Where to send updates, if you want them by email. Only the team sees it. |
| `code_hash` | text | SHA-256, in hexadecimal, of a random code that you keep. |

```sh
plumbline intake submit core "The page stays empty" $HASH --text "When I open the cart, I see nothing." --email ana@example.com
```

## Tell submitter

Writes to whoever sent a ticket from outside. They see it with their link, and get it by email if they left an address.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `intake_tell` |
| Command line | `plumbline intake tell` |
| API | `POST /api/v1/ORGANIZATION/intake.tell` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `text` | text |  |

```sh
plumbline intake tell $TICKET "Thank you. We found the cause, and it will work again tomorrow."
```
