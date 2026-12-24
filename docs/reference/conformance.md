<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: conformance

Everything that can be done with conformance. [The guide](../guide/conformance.md) explains how it fits together.

## Check against the models

Says whether everything that happened to tickets and in merge queues here is allowed by the models that Plumbline was checked with, and lists what is not. For administrators.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `conformance_get` |
| Command line | `plumbline conformance get` |
| API | `POST /api/v1/ORGANIZATION/conformance.get` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. From an earlier answer, for the next page. |

It answers:

| Field | Value | |
|---|---|---|
| `models` | list of {model, version, reached, allowed, not_allowed, unknown, too_large, covers} |  |
| `length` | number | How long the log is. |
| `items` | list of {subject, step, seq, at, model, version} | Steps that are not allowed, the first ones first. |
| `next` | text | Optional. |

```sh
plumbline conformance get
```
