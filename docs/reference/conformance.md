<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: conformance

Everything that can be done with conformance. [The guide](../guide/conformance.md) explains how it fits together.

## Check against the models

Says whether everything that happened to tickets, in merge queues and in runs of workflows here is allowed by the models that Plumbline was checked with, and lists what is not. For administrators.

Changes nothing.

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
| `model` | text | Its name, and which text of it is in use. |
| `version` | text |  |
| `reached` | number | Up to which position the log was read. |
| `allowed` | number | How many steps the model allows, and how many it does not. |
| `not_allowed` | number |  |
| `unknown` | number | Steps that could not be judged, because an older release did not write down enough. |
| `too_large` | number | Steps that could not be judged, because too much hangs together. |
| `covers` | text |  |
| `models` | list of {model, version, reached, allowed, not_allowed, unknown, too_large, covers} | Every model, that of tickets included. |
| `length` | number | How long the log is. |
| `items` | list of {subject, step, seq, at, model, version} | Steps that are not allowed, the first ones first. |
| `next` | text | Optional. |

```sh
plumbline conformance get
```
