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
| `kinds` | list of text | Optional. Only these kinds, such as `ticket.claimed`. A kind that ends in a dot stands for all that start with it. |
| `limit` | number | Optional. 50 if left out, 200 at most. |
| `subject` | text | Optional. Only changes to this object, such as `ticket:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `changes` | list of {asked_by, at, by, data, kind, place, route, run, seq, subject, untrusted} |  |
| `more` | yes or no | There is more after `reached` already. |
| `reached` | number | Everything up to here was looked at. Pass it as `after` to go on from here, now or later. |

```sh
plumbline activity list --after $SEEN
SEEN=$(plumbline activity list --only reached)
plumbline activity list --subject ticket:$TICKET
```
