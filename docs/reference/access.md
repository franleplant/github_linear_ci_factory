<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: access

Everything that can be done with access. [The guide](../guide/access.md) explains how it fits together.

## Add member

Adds a person, or an agent with a sponsor, to the organization.

| Through | Call |
|---|---|
| MCP | `access_add_member` |
| Command line | `plumbline access add-member` |
| API | `POST /api/v1/ORGANIZATION/access.add_member` |

It takes:

| Field | Value | |
|---|---|---|
| `kind` | person\|agent |  |
| `name` | text |  |
| `role` | owner\|admin\|member\|guest\|outsider | Optional. `member` if left out. Only an owner can appoint owners and administrators. |
| `sponsor` | text | Optional. The person accountable for an agent. You, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `active` | yes or no |  |
| `id` | text |  |
| `kind` | person\|agent |  |
| `name` | text |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | text | Optional. The person accountable for an agent. An agent without one can do nothing (ACC-5). |

```sh
ADA=$(plumbline access add-member "Ada" agent --only id)
plumbline access add-member "Grace" person
```

## Create access token

Creates a token for signing in from a program, limited to what you choose.

| Through | Call |
|---|---|
| MCP | `access_add_token` |
| Command line | `plumbline access add-token` |
| API | `POST /api/v1/ORGANIZATION/access.add_token` |

It takes:

| Field | Value | |
|---|---|---|
| `caps` | {elsewhere, places} | Optional. |
| `expires` | number | Optional. Milliseconds since 1970. |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes the token keeps the secret; Plumbline never sees it. |
| `member` | text | Optional. The member it signs in as: you, or an agent you sponsor. You, if left out. |
| `name` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `caps` | list of {elsewhere, places} | Its own limits, and those of the token it was made with, so a limited token cannot make a stronger one. |
| `expires` | number | Optional. Milliseconds since 1970. |
| `hash` | text |  |
| `member` | text |  |
| `name` | text |  |

```sh
plumbline access add-token "Old laptop" $MY_HASH
plumbline access add-token "Ada's laptop" $HASH --member $ADA
```

## Create team

Creates a team, with you managing it.

| Through | Call |
|---|---|
| MCP | `access_create_team` |
| Command line | `plumbline access create-team` |
| API | `POST /api/v1/ORGANIZATION/access.create_team` |

It takes:

| Field | Value | |
|---|---|---|
| `handle` | text | Short lower-case name used in addresses, such as `core`. Cannot be changed. |
| `name` | text |  |
| `visibility` | public\|organization\|private\|sealed | Optional. Who can read it without being invited. `organization` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `scope` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |

```sh
plumbline access create-team "Payments" payments --visibility private
```

## Give access

Sets what a member or team can do in a team, repository or channel.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_give` |
| Command line | `plumbline access give` |
| API | `POST /api/v1/ORGANIZATION/access.give` |

It takes:

| Field | Value | |
|---|---|---|
| `level` | none\|read\|write\|manage | `none` takes access away. |
| `place` | text |  |
| `to` | {member}\|{team} |  |

It answers:

| Field | Value | |
|---|---|---|
| `level` | none\|read\|write\|manage |  |
| `scope` | text |  |
| `subject` | {member}\|{team} |  |

```sh
plumbline access give team:payments "{\"member\": \"$ADA\"}" write
plumbline access give team:payments "{\"member\": \"$ADA\"}" write --preview
```

## Who am I

The member you are signed in as.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_me` |
| Command line | `plumbline access me` |
| API | `POST /api/v1/ORGANIZATION/access.me` |

It answers:

| Field | Value | |
|---|---|---|
| `active` | yes or no |  |
| `id` | text |  |
| `kind` | person\|agent |  |
| `name` | text |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | text | Optional. The person accountable for an agent. An agent without one can do nothing (ACC-5). |

```sh
PLUMBLINE_TOKEN=$MINE plumbline access me   # refused
plumbline access me
```

## Members

Everyone in the organization, people and agents.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_members` |
| Command line | `plumbline access members` |
| API | `POST /api/v1/ORGANIZATION/access.members` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {active, id, kind, name, role, sponsor} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access members
```

## Revoke access token

Stops an access token from working, at once.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_revoke_token` |
| Command line | `plumbline access revoke-token` |
| API | `POST /api/v1/ORGANIZATION/access.revoke_token` |

It takes:

| Field | Value | |
|---|---|---|
| `hash` | text |  |

```sh
plumbline access revoke-token $MY_HASH
```

## Teams

The teams you can see.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_teams` |
| Command line | `plumbline access teams` |
| API | `POST /api/v1/ORGANIZATION/access.teams` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, scope, visibility} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access teams
```
