<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: secrets

Everything that can be done with secrets. [The guide](../guide/secrets.md) explains how it fits together.

## Secrets

The secrets of a place, with their limits and when each was last used. Never their values. Of every place you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `secrets_list` |
| Command line | `plumbline secrets list` |
| API | `POST /api/v1/ORGANIZATION/secrets.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, name, target, branches, only_for, set_by, set_at, used_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline secrets list --place team:core
```

## Remove secret

Removes a secret and its value. Steps that name it fail from then on.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `secrets_remove` |
| Command line | `plumbline secrets remove` |
| API | `POST /api/v1/ORGANIZATION/secrets.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `name` | text |  |
| `target` | text | Optional. |

```sh
plumbline secrets remove team:core SHOP_KEY
```

## Save secret

Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `secrets_set` |
| Command line | `plumbline secrets set` |
| API | `POST /api/v1/ORGANIZATION/secrets.set` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org`, or the team or repository whose workflows use it. |
| `name` | text | In capitals, such as `NPM_TOKEN`. A step reads it from the environment variable of this name. |
| `value` | text | Optional. At least 8 characters. Leave out to change only the limits. |
| `branches` | list of text | Optional. |
| `only_for` | list of text | Optional. |
| `target` | text | Optional. A target of this place, such as `production`, whose deployments alone are given it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `name` | text |  |
| `target` | text | Optional. The target it belongs to. Only deployments to it are given it, once its policy allows them. |
| `branches` | list of text | Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty. |
| `only_for` | list of text | For a secret of the organization: the only teams and repositories whose workflows are given it. All of them, if empty. |
| `set_by` | {member, client, run} |  |
| `set_at` | number |  |
| `used_at` | number | Optional. |

```sh
openssl rand -hex 32 | plumbline secrets set org DEPLOY_KEY --value - --only-for team:core --branches main
openssl rand -hex 32 | plumbline secrets set team:core SHOP_KEY --value -
openssl rand -hex 32 | plumbline secrets set repo:$REPO SHOP_KEY --value -
```
