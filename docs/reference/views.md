<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: views

Everything that can be done with views. [The guide](../guide/views.md) explains how it fits together.

## View

A saved view: what it shows and how.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_get` |
| Command line | `plumbline views get` |
| API | `POST /api/v1/ORGANIZATION/views.get` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `place` | text | The team it is shared with, or the member it belongs to alone. |
| `owner` | text |  |
| `look` | {teams, filter, closed_days, layout, group, sort, reverse, fields} |  |
| `changed_at` | number |  |

```sh
plumbline views get $VIEW
```

## Graph of tickets

What waits on what among the open tickets that fit, the longest chain of work that is left, and what finishing each ticket makes ready.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_graph` |
| Command line | `plumbline views graph` |
| API | `POST /api/v1/ORGANIZATION/views.graph` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text | Optional. A saved view. What `look` says is then not used. |
| `look` | {teams, filter, closed_days, layout, group, sort, reverse, fields} | Optional. |
| `limit` | number | Optional. At most this many tickets in each group. 100 if left out, 500 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `nodes` | list of {ticket, waits_on, elsewhere, unblocks} |  |
| `chain` | list of text | The longest chain of work that is left, the one to start with first. Estimates count, and a ticket without one counts as 1. |
| `length` | number | How much work the chain is. |
| `cut` | yes or no |  |

```sh
plumbline views graph --look '{"teams": ["core"]}'
```

## Views

The saved views you can use: your own and those shared with your teams. Pinned ones come first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_list` |
| Command line | `plumbline views list` |
| API | `POST /api/v1/ORGANIZATION/views.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. Only those shared with this team, and your own. |

```sh
plumbline views list
```

## Pin view

Keeps a view within reach for you, or stops doing so.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_pin` |
| Command line | `plumbline views pin` |
| API | `POST /api/v1/ORGANIZATION/views.pin` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text |  |
| `pinned` | yes or no |  |

```sh
plumbline views pin $VIEW --pinned
```

## Remove view

Removes a saved view for everyone who uses it. The tickets stay as they are.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_remove` |
| Command line | `plumbline views remove` |
| API | `POST /api/v1/ORGANIZATION/views.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text |  |

```sh
plumbline views remove $VIEW
```

## Save view

Keeps a way of looking at tickets, for yourself or for a team.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_save` |
| Command line | `plumbline views save` |
| API | `POST /api/v1/ORGANIZATION/views.save` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text | Optional. Changes this one. Leave it out for a new view. |
| `name` | text |  |
| `share_with` | text | Optional. Share it with this team. Otherwise only you see it. |
| `look` | {teams, filter, closed_days, layout, group, sort, reverse, fields} |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `place` | text | The team it is shared with, or the member it belongs to alone. |
| `owner` | text |  |
| `look` | {teams, filter, closed_days, layout, group, sort, reverse, fields} |  |
| `changed_at` | number |  |

```sh
plumbline views save "Core, most urgent first" '{"teams": ["core"], "layout": "board", "group": "priority"}' --share-with core --view $VIEW
VIEW=$(plumbline views save "Core by status" '{"teams": ["core"], "layout": "board", "group": "status"}' --share-with core --only id)
```

## Look at tickets

Tickets of one or more teams, filtered, grouped and sorted as you say. Give the identifier of a saved view, or say what you want to see.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `views_show` |
| Command line | `plumbline views show` |
| API | `POST /api/v1/ORGANIZATION/views.show` |

It takes:

| Field | Value | |
|---|---|---|
| `view` | text | Optional. A saved view. What `look` says is then not used. |
| `look` | {teams, filter, closed_days, layout, group, sort, reverse, fields} | Optional. |
| `limit` | number | Optional. At most this many tickets in each group. 100 if left out, 500 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `groups` | list of {key, count, estimate, tickets} | In the order to show them. One group without a key if nothing was asked to group by. |
| `cut` | yes or no | There was too much to look at everything. Narrow it down. |

```sh
plumbline views show --view $VIEW
plumbline views show --look '{"filter": {"assignee": "me", "ready": true}}'
plumbline views show --look '{"teams": ["core"], "group": "status", "sort": "due"}'
```
