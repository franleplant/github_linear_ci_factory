<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: activity

Everything that can be done with activity. [The guide](../guide/activity.md) explains how it fits together.

## Activity

What happened in the organization, with who did it and through which route. Ask again with the position it reached to catch up without missing anything.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `activity_list` |
| Command line | `plumbline activity list` |
| API | `POST /api/v1/ORGANIZATION/activity.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | number | Optional. Changes after this position, oldest first. Left out, it answers the most recent ones, newest first. |
| `before` | number | Optional. Changes before this position, newest first. Pass `earlier` of the page before. |
| `subject` | text | Optional. Only changes to this object, such as `ticket:k3f9`. |
| `kinds` | list of text | Optional. Only these kinds, such as `ticket.claimed`. A kind that ends in a dot stands for all that start with it. |
| `by` | text | Optional. Only what this member did. |
| `whose` | people\|agents\|plumbline | Optional. Only what people did, or agents, or Plumbline by itself. |
| `limit` | number | Optional. 50 if left out, 200 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `changes` | list of {seq, at, kind, subject, place, by, asked_by, suggested, client, route, run, untrusted, data} |  |
| `reached` | number | Everything up to here was looked at. Pass it as `after` to go on from here, now or later. |
| `more` | yes or no | There is more after `reached` already. |
| `earlier` | number | Optional. Pass it as `before` to look further back. Absent at the beginning, and when reading forwards. |
| `parts` | list of {part, of} | Optional. What is part of a larger piece of work here: a pull request of the one ticket that it closes, and a question of the ticket or pull request that it is about. Read together they say what became of that work. |

```sh
plumbline activity list --after $SEEN
SEEN=$(plumbline activity list --only reached)
plumbline activity list --subject ticket:$TICKET
```
