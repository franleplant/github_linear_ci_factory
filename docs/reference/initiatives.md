<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: initiatives

Everything that can be done with initiatives.

## New initiative

Creates a larger goal that several projects serve.

| Through | Call |
|---|---|
| MCP | `initiatives_create` |
| Command line | `plumbline initiatives create` |
| API | `POST /api/v1/ORGANIZATION/initiatives.create` |

It takes:

| Field | Value | |
|---|---|---|
| `goal` | text | Optional. |
| `name` | text |  |
| `target` | text | Optional. `YYYY-MM-DD`. |
| `teams` | list of text | Teams that can change it. The first one leads. |

It answers:

| Field | Value | |
|---|---|---|
| `created_at` | number |  |
| `goal` | text |  |
| `id` | text |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `over` | yes or no |  |
| `owner` | text |  |
| `target` | text | Optional. |


## Edit initiative

Changes what you give and leaves the rest.

| Through | Call |
|---|---|
| MCP | `initiatives_edit` |
| Command line | `plumbline initiatives edit` |
| API | `POST /api/v1/ORGANIZATION/initiatives.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `goal` | text | Optional. |
| `initiative` | text |  |
| `name` | text | Optional. |
| `over` | yes or no | Optional. It is reached or given up. |
| `target` | text | Optional. `YYYY-MM-DD`, or empty for none. |

It answers:

| Field | Value | |
|---|---|---|
| `created_at` | number |  |
| `goal` | text |  |
| `id` | text |  |
| `name` | text |  |
| `origin` | {hash, untrusted} |  |
| `over` | yes or no |  |
| `owner` | text |  |
| `target` | text | Optional. |


## Initiative

A larger goal, every project that serves it, and how far they have come.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `initiatives_get` |
| Command line | `plumbline initiatives get` |
| API | `POST /api/v1/ORGANIZATION/initiatives.get` |

It takes:

| Field | Value | |
|---|---|---|
| `initiative` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `initiative` | {created_at, goal, id, name, origin, over, owner, target} | Optional. Absent for projects that serve no larger goal. |
| `percent` | number | The average of its projects, by how many tickets they have. |
| `projects` | list of {forecast, likely_late, percent, project, tickets} |  |
| `version` | number |  |


## Roadmap

Every larger goal and its projects, with their dates, what each has to wait for, and when each is likely to be done.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `initiatives_roadmap` |
| Command line | `plumbline initiatives roadmap` |
| API | `POST /api/v1/ORGANIZATION/initiatives.roadmap` |

It takes:

| Field | Value | |
|---|---|---|
| `over` | yes or no | Optional. Also goals that were reached or given up, and projects that are over. |
