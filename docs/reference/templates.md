<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: templates

Everything that can be done with templates. [The guide](../guide/templates.md) explains how it fits together.

## Template

A ticket template: what it asks for and what it creates.

Changes nothing.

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
| `about` | text |  |
| `changed_at` | number |  |
| `changed_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `id` | text |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `parameters` | list of {about, default, name} |  |
| `team` | text |  |
| `version` | number |  |

```sh
plumbline templates get $RELEASE
```

## Templates

The ticket templates of a team, by name.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `templates_list` |
| Command line | `plumbline templates list` |
| API | `POST /api/v1/ORGANIZATION/templates.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, changed_at, changed_by, changes, id, name, origin, parameters, team} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline templates list core
```

## Remove template

Removes a template. Tickets created from it stay.

Has consequences that are hard to undo. Preview it first.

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

| Through | Call |
|---|---|
| MCP | `templates_save` |
| Command line | `plumbline templates save` |
| API | `POST /api/v1/ORGANIZATION/templates.save` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Optional. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} | Only new tickets and links between them. |
| `name` | text |  |
| `parameters` | list of {about, default, name} | Optional. |
| `team` | text |  |
| `template` | text | Optional. Changes this one. Leave it out for a new template. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `changed_at` | number |  |
| `changed_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `id` | text |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `parameters` | list of {about, default, name} |  |
| `team` | text |  |

```sh
RELEASE=$(plumbline templates save core "Release" '[{"create": {"name": "prepare", "title": "Prepare {{version}}"}}, {"create": {"title": "Ship {{version}}", "blocked_by": ["$prepare"]}}]' --parameters '[{"name": "version"}]' --only id)
```

## Save as template

Saves a ticket, all its parts, and the links among them as a template. Edit it afterwards to say what differs each time.

| Through | Call |
|---|---|
| MCP | `templates_save_ticket` |
| Command line | `plumbline templates save-ticket` |
| API | `POST /api/v1/ORGANIZATION/templates.save_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Optional. |
| `name` | text |  |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |
| `changed_at` | number |  |
| `changed_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `id` | text |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `parameters` | list of {about, default, name} |  |
| `team` | text |  |

```sh
plumbline templates save-ticket $MOVE "Move"
```

## Create from template

Creates every ticket and link of a template in one step.

| Through | Call |
|---|---|
| MCP | `templates_use` |
| Command line | `plumbline templates use` |
| API | `POST /api/v1/ORGANIZATION/templates.use` |

It takes:

| Field | Value | |
|---|---|---|
| `parent` | text | Optional. Makes everything in it part of this ticket. |
| `template` | text |  |
| `values` | JSON | Optional. What to fill in, by the name of the parameter. |

It answers:

| Field | Value | |
|---|---|---|
| `names` | JSON | The identifiers of the tickets that were given a name. |
| `tickets` | list of {assignee, category, closed_at, created_at, criteria, cycle, due, estimate, fields, holder, id, labels, milestone, parent, priority, project, put_off, ready, rolled_over, start, status, supported, team, title, type, updated_at, waiting} | Every ticket that was created or changed, as it is now, in the order of the changes. |

```sh
plumbline templates use $RELEASE --values '{"version": "2.0"}'
```
