<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: templates

Everything that can be done with templates. [The guide](../guide/templates.md) explains how it fits together.

## Template

A ticket template: what it asks for and what it creates.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_get` |
| Command line | `plumbline templates get` |
| API | `POST /api/v1/ORGANIZATION/templates.get` |

It takes:

| Field | Value | |
|---|---|---|
| `template` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `name` | text |  |
| `about` | text |  |
| `parameters` | list of {name, about, default} |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `origin` | {hash, untrusted} |  |
| `version` | number |  |

```sh
plumbline templates get $RELEASE
```

## Templates

The ticket templates of a team, by name.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_list` |
| Command line | `plumbline templates list` |
| API | `POST /api/v1/ORGANIZATION/templates.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, team, name, about, parameters, changes, changed_by, changed_at, origin} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline templates list core
```

## Remove template

Removes a template. Tickets created from it stay.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_remove` |
| Command line | `plumbline templates remove` |
| API | `POST /api/v1/ORGANIZATION/templates.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `template` | text |  |

```sh
plumbline templates remove $RELEASE
```

## Save template

Saves a group of linked tickets to create again later. Write {{name}} in a text for what differs each time, and list it as a parameter.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_save` |
| Command line | `plumbline templates save` |
| API | `POST /api/v1/ORGANIZATION/templates.save` |

It takes:

| Field | Value | |
|---|---|---|
| `template` | text | Optional. Changes this one. Leave it out for a new template. |
| `team` | text |  |
| `name` | text |  |
| `about` | text | Optional. |
| `parameters` | list of {name, about, default} | Optional. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} | Only new tickets and links between them. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `name` | text |  |
| `about` | text |  |
| `parameters` | list of {name, about, default} |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
RELEASE=$(plumbline templates save core "Release" '[{"create": {"name": "prepare", "title": "Prepare {{version}}"}}, {"create": {"title": "Ship {{version}}", "blocked_by": ["$prepare"]}}]' --parameters '[{"name": "version"}]' --only id)
```

## Save as template

Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_save_ticket` |
| Command line | `plumbline templates save-ticket` |
| API | `POST /api/v1/ORGANIZATION/templates.save_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `name` | text |  |
| `about` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `name` | text |  |
| `about` | text |  |
| `parameters` | list of {name, about, default} |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
plumbline templates save-ticket $MOVE "Move"
```

## Create from template

Creates every ticket and link of a template in one step.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `templates_use` |
| Command line | `plumbline templates use` |
| API | `POST /api/v1/ORGANIZATION/templates.use` |

It takes:

| Field | Value | |
|---|---|---|
| `template` | text |  |
| `values` | JSON | Optional. What to fill in, by the name of the parameter. |
| `parent` | text | Optional. Makes everything in it part of this ticket. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, created_at, updated_at, closed_at, fields} | Every ticket that was created or changed, as it is now, in the order of the changes. |
| `names` | JSON | The identifiers of the tickets that were given a name. |

```sh
plumbline templates use $RELEASE --values '{"version": "2.0"}'
```
