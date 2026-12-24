<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: conformance

Everything that can be done with conformance. [The guide](../guide/conformance.md) explains how it fits together.

## Check against the models

Says whether everything that happened to tickets here is allowed by the model that Plumbline was checked with, and lists what is not. For administrators.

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
| `model` | text | The model's name, and which text of it is in use. |
| `version` | text |  |
| `reached` | number | Up to which position the log was read, and how long it is. |
| `length` | number |  |
| `allowed` | number | How many steps the model allows, and how many it does not. |
| `not_allowed` | number |  |
| `unknown` | number | Steps that could not be judged, because an older release did not write down enough. |
| `too_large` | number | Steps that could not be judged, because too many tickets hang together. |
| `items` | list of {subject, step, seq, at, model, version} | Those that are not allowed, the first ones first. |
| `next` | text | Optional. |
| `covers` | text |  |

```sh
plumbline conformance get
```
