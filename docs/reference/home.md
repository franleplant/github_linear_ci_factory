<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: home

Everything that can be done with home. [The guide](../guide/home.md) explains how it fits together.

## Home

What needs you now: decisions, reviews, your tickets and changes, in the order of who or what is held up. Also what the agents you answer for are doing.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `home_show` |
| Command line | `plumbline home show` |
| API | `POST /api/v1/ORGANIZATION/home.show` |

It answers:

| Field | Value | |
|---|---|---|
| `needs` | list of {about, title, place, kind, what, holds_up, work, urgent, due, since} | What needs you, whoever is held up first. |
| `more` | number | How many more there are. |
| `agents` | list of {agent, work} | What your agents are doing, those that are stuck first. |

```sh
plumbline home show
```
