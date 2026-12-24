<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: dashboards

Everything that can be done with dashboards. [The guide](../guide/dashboards.md) explains how it fits together.

## Dashboard

A page of numbers and lists, worked out for you from what you may read. Each says whether it may leave something out.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `dashboards_get` |
| Command line | `plumbline dashboards get` |
| API | `POST /api/v1/ORGANIZATION/dashboards.get` |

It takes:

| Field | Value | |
|---|---|---|
| `dashboard` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `place` | text |  |
| `by` | {member, client, run} |  |
| `changed_at` | number |  |
| `tiles` | list of {id, title, wide, show, about, numbers} |  |
| `can_change` | yes or no |  |
| `version` | number | To be sent with a change, so that nothing newer is overwritten. |

```sh
plumbline dashboards get $BOARD
```

## Dashboards

Pages of numbers and lists: your own, and those shared with a place that you can see.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `dashboards_list` |
| Command line | `plumbline dashboards list` |
| API | `POST /api/v1/ORGANIZATION/dashboards.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, place, by, tiles} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline dashboards list
```

## Remove dashboard

Removes a page of numbers for everyone who sees it. What it shows stays as it is.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `dashboards_remove` |
| Command line | `plumbline dashboards remove` |
| API | `POST /api/v1/ORGANIZATION/dashboards.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `dashboard` | text |  |

```sh
plumbline dashboards remove $BOARD
```

## Save dashboard

Puts chosen numbers and lists on one page, for yourself or for everyone who can see a place. Each reader sees only what they may read. Only whoever made it, or someone who manages the place, can change it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `dashboards_save` |
| Command line | `plumbline dashboards save` |
| API | `POST /api/v1/ORGANIZATION/dashboards.save` |

It takes:

| Field | Value | |
|---|---|---|
| `dashboard` | text | Optional. Changes this one. Leave it out for a new one. |
| `name` | text |  |
| `share_with` | text | Optional. A place to share it with, such as `team:payments` or `org`. Only you see it otherwise. |
| `tiles` | list of {id, title, wide, show} | All of its tiles, in order. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `place` | text |  |
| `by` | {member, client, run} |  |
| `changed_at` | number |  |
| `tiles` | list of {id, title, wide, show, about, numbers} |  |
| `can_change` | yes or no |  |
| `version` | number | To be sent with a change, so that nothing newer is overwritten. |

```sh
BOARD=$(plumbline dashboards save "This week" --share-with team:core --tiles '[{"show": {"of": "tickets", "look": {"teams": ["core"], "filter": {"ready": true}}}, "title": "Ready to start"}, {"show": {"of": "runs", "place": "team:core", "days": 7}}]' --only id)
```
