<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: targets

Everything that can be done with targets. [The guide](../guide/targets.md) explains how it fits together.

## Targets

Where a place deploys to: what is live on each, what is on its way, and what waits. Of every place you can see, if you name none.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `targets_list` |
| Command line | `plumbline targets list` |
| API | `POST /api/v1/ORGANIZATION/targets.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `targets` | list of {target, live, busy, waiting} |  |

```sh
plumbline targets list --place team:core
```

## Remove target

Removes a target with its secrets. What runs there goes on, and its history is kept.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `targets_remove` |
| Command line | `plumbline targets remove` |
| API | `POST /api/v1/ORGANIZATION/targets.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `name` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Optional. No other target ever has it, also not one of the same name later. Empty for one from before there were ids, until something needs it. |
| `place` | text |  |
| `name` | text |  |
| `url` | text | Optional. Where it can be seen. |
| `policy` | {branches, approvals, approvers, own, keep_older, production} |  |
| `live` | text | Optional. The deployment that is running there. |
| `busy` | text | Optional. The one that has the target to itself now. |
| `note` | text | Optional. In words, if what runs there is not certain. |

```sh
plumbline targets remove team:core staging
```

## Save target

Adds somewhere to deploy to, such as production, or changes who approves deployments to it and which branches they can come from.

| Through | Call |
|---|---|
| MCP | `targets_set` |
| Command line | `plumbline targets set` |
| API | `POST /api/v1/ORGANIZATION/targets.set` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org`, or the team or repository whose workflows deploy to it. |
| `name` | text | In small letters, such as `production`. |
| `url` | text | Optional. |
| `policy` | {branches, approvals, approvers, own, keep_older, production} | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Optional. No other target ever has it, also not one of the same name later. Empty for one from before there were ids, until something needs it. |
| `place` | text |  |
| `name` | text |  |
| `url` | text | Optional. Where it can be seen. |
| `policy` | {branches, approvals, approvers, own, keep_older, production} |  |
| `live` | text | Optional. The deployment that is running there. |
| `busy` | text | Optional. The one that has the target to itself now. |
| `note` | text | Optional. In words, if what runs there is not certain. |

```sh
plumbline targets set team:core staging --url https://staging.example.com
plumbline targets set team:core production
plumbline targets set team:core shop --policy '{"production": true}'
```
