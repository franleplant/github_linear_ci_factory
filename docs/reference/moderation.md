<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: moderation

Everything that can be done with moderation. [The guide](../guide/moderation.md) explains how it fits together.

## Block

Lets someone only read at a place, or in the whole organization. They can no longer comment, open anything or push, and neither can their agents. For those who manage the place. Nobody can block someone who manages it too.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_block` |
| Command line | `plumbline moderation block` |
| API | `POST /api/v1/ORGANIZATION/moderation.block` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site`, `team:core` or `channel:k3f9`. The whole organization, if left out. |
| `whom` | text | A member's identifier, or `email:` and an address that wrote to a team's form. |
| `days` | number | Optional. For how many days. Until someone lifts it, if left out. |
| `reason` | text | For others who manage the place. Whoever is blocked does not see it. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `whom` | text | A member's identifier, or `email:` and an address that wrote to a form. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `until` | number | Optional. When it ends by itself. Not before someone lifts it, if absent. |
| `reason` | text |  |

```sh
plumbline moderation block $EVE --place repo:$SITE --days 7 --reason "Keeps posting advertisements"
```

## Let everyone take part again

Ends a limit on who can take part before its time.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_end_limit` |
| Command line | `plumbline moderation end-limit` |
| API | `POST /api/v1/ORGANIZATION/moderation.end_limit` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |

```sh
plumbline moderation end-limit --place repo:$SITE
```

## Who may take part

Whether a place is limited or a conversation in it is locked, and, for those who manage it, who is blocked.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_get` |
| Command line | `plumbline moderation get` |
| API | `POST /api/v1/ORGANIZATION/moderation.get` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site`, `team:core` or `channel:k3f9`. The whole organization, if left out. |
| `on` | text | Optional. One thing there, such as `pull:12`, to learn whether its conversation is locked. |

It answers:

| Field | Value | |
|---|---|---|
| `limited` | {place, by, at, until, only_members, reason} | Optional. For now not everyone may take part here. |
| `locked` | {on, place, by, at, reason} | Optional. |
| `blocked` | list of {place, whom, by, at, until, reason} | Who may only read here. Only for those who manage the place. |
| `reports` | number | How many reports nobody has looked at yet. Only for those who manage the place. |
| `yours` | yes or no | Whether you can change these things. |

```sh
plumbline moderation get --on ticket:$TICKET
```

## Hide

Takes what a message, ticket or pull request says out of sight for everyone but whoever wrote it and those who manage the place. It can be shown again. To remove a message for good, use chat.delete.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_hide` |
| Command line | `plumbline moderation hide` |
| API | `POST /api/v1/ORGANIZATION/moderation.hide` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | A message, comment, ticket or pull request, such as `message:k3f9`. |
| `why` | spam\|abuse\|off_topic\|outdated\|other\|private |  |

```sh
plumbline moderation hide ticket:$TICKET spam
plumbline moderation hide topic:$QUESTION off_topic
```

## Limit who can take part

For some hours, lets only those who are invited to a place take part, or only members. Everyone else can still read. For those who manage it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_limit` |
| Command line | `plumbline moderation limit` |
| API | `POST /api/v1/ORGANIZATION/moderation.limit` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site` or `channel:k3f9`. The whole organization, if left out. |
| `hours` | number | For how many hours, up to 720. |
| `only_members` | yes or no | Optional. Guests cannot take part either, and with them those from another organization who share a channel. If not, it only holds those who see the place because it is public. |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `until` | number |  |
| `only_members` | yes or no | Optional. Guests are held back too, and with them everyone from another organization who shares a channel. If not, only those who see the place because it is public. |
| `reason` | text |  |

```sh
plumbline moderation limit 24 --place repo:$SITE --reason "Too many comments at once"
```

## Lock conversation

Lets only those who can write at the place go on with a conversation. Everyone else can still read it. For those who manage the place.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_lock` |
| Command line | `plumbline moderation lock` |
| API | `POST /api/v1/ORGANIZATION/moderation.lock` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | What the conversation is about, such as `pull:12`, `ticket:k3f9`, or `thread:` and the identifier of the message it began with. |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `on` | text | What it is about, such as `pull:12` or `ticket:k3f9`. |
| `place` | text |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `reason` | text |  |

```sh
plumbline moderation lock ticket:$TICKET --reason "Everything was said."
plumbline moderation lock topic:$QUESTION "Settled in the guide"
```

## Report

Tells those who manage a place that something there should not be. Anyone who can see it can report it, without signing in too. Whoever wrote it is not told.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_report` |
| Command line | `plumbline moderation report` |
| API | `POST /api/v1/ORGANIZATION/moderation.report` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Such as `message:k3f9`, `ticket:k3f9` or `pull:12`. |
| `why` | spam\|abuse\|off_topic\|outdated\|other\|private |  |
| `text` | text | Optional. What is wrong with it, in your own words. |

It answers:

| Field | Value | |
|---|---|---|
| `reports` | number | How many reports about this nobody has looked at yet, with yours. |

```sh
plumbline moderation report ticket:$TICKET spam --text "Nobody here sells watches."
```

## Reports

What people reported at the places you manage, the latest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_reports` |
| Command line | `plumbline moderation reports` |
| API | `POST /api/v1/ORGANIZATION/moderation.reports` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Only about this place. Everything you manage, if left out. |
| `settled` | yes or no | Optional. Those that someone already looked at. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, on, place, why, text, origin, by, at, settled} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
REPORT=$(plumbline moderation reports --only items.0.id)
```

## Close report

Says that a report was looked at, and whether something was done. All open reports about the same thing are closed together.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_settle` |
| Command line | `plumbline moderation settle` |
| API | `POST /api/v1/ORGANIZATION/moderation.settle` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `acted` | yes or no | Something was done about it. If not, it was found to be fine. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `on` | text | What it is about, such as `message:k3f9`. |
| `place` | text |  |
| `why` | spam\|abuse\|off_topic\|outdated\|other\|private |  |
| `text` | text | In their own words. |
| `origin` | {hash, untrusted} |  |
| `by` | {member, client, run} | Empty if they were not signed in. |
| `at` | number |  |
| `settled` | {by, at, acted} | Optional. |

```sh
plumbline moderation settle $REPORT --acted
```

## Show again

Shows content again that was hidden.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_show` |
| Command line | `plumbline moderation show` |
| API | `POST /api/v1/ORGANIZATION/moderation.show` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Such as `pull:12` or `message:k3f9`. |

```sh
plumbline moderation show ticket:$TICKET
plumbline moderation show topic:$QUESTION
```

## Unblock

Lets someone take part again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_unblock` |
| Command line | `plumbline moderation unblock` |
| API | `POST /api/v1/ORGANIZATION/moderation.unblock` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `whom` | text |  |

```sh
plumbline moderation unblock $EVE --place repo:$SITE
```

## Unlock conversation

Lets everyone who can see a conversation go on with it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `moderation_unlock` |
| Command line | `plumbline moderation unlock` |
| API | `POST /api/v1/ORGANIZATION/moderation.unlock` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Such as `pull:12` or `message:k3f9`. |

```sh
plumbline moderation unlock ticket:$TICKET
plumbline moderation unlock topic:$QUESTION
```
