<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: settings

Everything that can be done with settings. [The guide](../guide/settings.md) explains how it fits together.

## Settings

Every setting of the organization, a team, a repository or yourself: what holds now, where that comes from, and how to change it. Can be searched.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `settings_list` |
| Command line | `plumbline settings list` |
| API | `POST /api/v1/ORGANIZATION/settings.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:site` or `team:core`. The organization's and your own, if left out. |
| `words` | text | Optional. Only settings that have all these words in their name, description or value. Without a place it looks through those of teams and repositories too, and says what each is for. |

It answers:

| Field | Value | |
|---|---|---|
| `groups` | list of {of, place, settings} |  |

```sh
plumbline settings list --place team:core
plumbline settings list --words "public"
plumbline settings list
```
