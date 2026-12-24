<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: teams

Everything that can be done with teams. [The guide](../guide/teams.md) explains how it fits together.

## Change team workflow

Replaces how a team works. Read it first, change what you want, and send all of it back.

| Through | Call |
|---|---|
| MCP | `teams_set_workflow` |
| Command line | `plumbline teams set-workflow` |
| API | `POST /api/v1/ORGANIZATION/teams.set_workflow` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. |
| `statuses` | list of {id, name, category} | Optional. In the order they are shown. Each category has at least one, and Plumbline uses the first. |
| `types` | list of {id, name, description, criteria, required} | Optional. |
| `fields` | list of {id, name, type, options} | Optional. |
| `agent_minutes` | number | Optional. How long an agent's hold lasts without a sign of life. |
| `person_minutes` | number | Optional. The same for people. Absent, as it is at first, if theirs do not run out. |
| `proof` | none\|supported\|accepted | Optional. What new tickets ask of their acceptance criteria. |
| `review_on_open` | yes or no | Optional. Opening a pull request that closes a ticket puts it in review. |
| `complete_on_merge` | yes or no | Optional. A ticket completes by itself once its pull requests merged and nothing is missing. |
| `reopen_on_revert` | yes or no | Optional. Reverting a change reopens the tickets it closed. |
| `review_hours` | number | Optional. Flag a ticket whose pull request waited on others for longer than this. |
| `compact_days` | number | Optional. Summarize tickets closed this many days ago. Absent to keep them as they are. |
| `targets` | list of {name, priority, kind, label, answer_hours, resolve_hours} | Optional. |
| `cycles` | {first_day, weeks, capacity} | Optional. |
| `intake` | {introduction, form, email} | Optional. |
| `version` | number | Optional. The version that you read. If someone changed how the team works since, nothing is replaced. |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. |
| `statuses` | list of {id, name, category} | Optional. In the order they are shown. Each category has at least one, and Plumbline uses the first. |
| `types` | list of {id, name, description, criteria, required} | Optional. |
| `fields` | list of {id, name, type, options} | Optional. |
| `agent_minutes` | number | Optional. How long an agent's hold lasts without a sign of life. |
| `person_minutes` | number | Optional. The same for people. Absent, as it is at first, if theirs do not run out. |
| `proof` | none\|supported\|accepted | Optional. What new tickets ask of their acceptance criteria. |
| `review_on_open` | yes or no | Optional. Opening a pull request that closes a ticket puts it in review. |
| `complete_on_merge` | yes or no | Optional. A ticket completes by itself once its pull requests merged and nothing is missing. |
| `reopen_on_revert` | yes or no | Optional. Reverting a change reopens the tickets it closed. |
| `review_hours` | number | Optional. Flag a ticket whose pull request waited on others for longer than this. |
| `compact_days` | number | Optional. Summarize tickets closed this many days ago. Absent to keep them as they are. |
| `targets` | list of {name, priority, kind, label, answer_hours, resolve_hours} | Optional. |
| `cycles` | {first_day, weeks, capacity} | Optional. |
| `intake` | {introduction, form, email} | Optional. |

```sh
plumbline teams set-workflow --team core --types '[{"id": "task", "name": "Task"}, {"id": "bug", "name": "Bug", "description": "What happens:", "required": ["description"]}]'
plumbline teams set-workflow --team core --agent-minutes 45 --proof supported
plumbline teams set-workflow --team core --cycles '{"first_day": "2026-01-05", "weeks": 2, "capacity": 20}'
```

## Team workflow

How a team works: its statuses, types and fields, how long holds last, and what happens by itself.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `teams_workflow` |
| Command line | `plumbline teams workflow` |
| API | `POST /api/v1/ORGANIZATION/teams.workflow` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. |
| `statuses` | list of {id, name, category} | Optional. In the order they are shown. Each category has at least one, and Plumbline uses the first. |
| `types` | list of {id, name, description, criteria, required} | Optional. |
| `fields` | list of {id, name, type, options} | Optional. |
| `agent_minutes` | number | Optional. How long an agent's hold lasts without a sign of life. |
| `person_minutes` | number | Optional. The same for people. Absent, as it is at first, if theirs do not run out. |
| `proof` | none\|supported\|accepted | Optional. What new tickets ask of their acceptance criteria. |
| `review_on_open` | yes or no | Optional. Opening a pull request that closes a ticket puts it in review. |
| `complete_on_merge` | yes or no | Optional. A ticket completes by itself once its pull requests merged and nothing is missing. |
| `reopen_on_revert` | yes or no | Optional. Reverting a change reopens the tickets it closed. |
| `review_hours` | number | Optional. Flag a ticket whose pull request waited on others for longer than this. |
| `compact_days` | number | Optional. Summarize tickets closed this many days ago. Absent to keep them as they are. |
| `targets` | list of {name, priority, kind, label, answer_hours, resolve_hours} | Optional. |
| `cycles` | {first_day, weeks, capacity} | Optional. |
| `intake` | {introduction, form, email} | Optional. |
| `version` | number |  |

```sh
plumbline teams workflow core
```
