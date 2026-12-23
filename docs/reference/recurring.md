<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: recurring

Everything that can be done with recurring. [The guide](../guide/recurring.md) explains how it fits together.

## Repeating ticket

One ticket that a team creates on a schedule: what it says, its days, the tickets it made, and why none came the last time if something has to be changed.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `recurring_get` |
| Command line | `plumbline recurring get` |
| API | `POST /api/v1/ORGANIZATION/recurring.get` |

It takes:

| Field | Value | |
|---|---|---|
| `schedule` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `set` | JSON |  |
| `rhythm` | {days}\|{weeks}\|{months} |  |
| `from` | text | The first day, from which the rhythm is counted. |
| `next` | text | The next day on which a ticket is created. Days begin at midnight UTC. |
| `wait` | yes or no | Skip a time while the ticket before is still open. |
| `paused` | yes or no |  |
| `owner` | text |  |
| `made` | list of text | The tickets it made, latest first, 20 at most. |
| `problem` | text | Optional. Why no ticket came the last time, if something has to be changed first. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline recurring get $BACKUP
```

## Repeating tickets

The tickets a team creates on a schedule, by when the next one comes.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `recurring_list` |
| Command line | `plumbline recurring list` |
| API | `POST /api/v1/ORGANIZATION/recurring.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

```sh
plumbline recurring list core
```

## Stop repeating

Removes a schedule. The tickets it created stay.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `recurring_remove` |
| Command line | `plumbline recurring remove` |
| API | `POST /api/v1/ORGANIZATION/recurring.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `schedule` | text |  |

```sh
plumbline recurring remove $BACKUP
```

## Repeat a ticket

Creates a ticket like this one again and again, on the days you say. Give the identifier of a schedule to change it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `recurring_save` |
| Command line | `plumbline recurring save` |
| API | `POST /api/v1/ORGANIZATION/recurring.save` |

It takes:

| Field | Value | |
|---|---|---|
| `schedule` | text | Optional. Changes this one. Leave it out for a new one. |
| `team` | text |  |
| `title` | text |  |
| `set` | {description, type, priority, assignee, labels, estimate, start, due, project, milestone, cycle, repositories, needs, fields, criteria, proof} | Optional. What else each ticket says. |
| `rhythm` | {days}\|{weeks}\|{months} |  |
| `from` | text | Optional. The first day, `YYYY-MM-DD`. Today, if left out. |
| `wait` | yes or no | Optional. Skip a time while the ticket before is still open. |
| `paused` | yes or no | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `set` | JSON |  |
| `rhythm` | {days}\|{weeks}\|{months} |  |
| `from` | text | The first day, from which the rhythm is counted. |
| `next` | text | The next day on which a ticket is created. Days begin at midnight UTC. |
| `wait` | yes or no | Skip a time while the ticket before is still open. |
| `paused` | yes or no |  |
| `owner` | text |  |
| `made` | list of text | The tickets it made, latest first, 20 at most. |
| `problem` | text | Optional. Why no ticket came the last time, if something has to be changed first. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline recurring save core "Try the backup" '{"months": {"every": 3, "day": 1}}' --schedule $BACKUP --paused
plumbline recurring save core "Try the backup" '{"months": {"every": 3, "day": 1}}' --schedule $BACKUP
plumbline recurring save core "Water the plants" '{"days": 3}' --set '{"labels": ["office"], "estimate": 1}'
```
