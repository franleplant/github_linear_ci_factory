<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: trace

Everything that can be done with trace. [The guide](../guide/trace.md) explains how it fits together.

## Trace

How one thing came to be and what came of it: who asked, the tickets, the runs, the pull requests, the evidence, the merge, and where it was released and deployed.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `trace_show` |
| Command line | `plumbline trace show` |
| API | `POST /api/v1/ORGANIZATION/trace.show` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | Any object, such as `ticket:k3f9`, `pull:12` or `run:9x2c`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {stage, about, title, what, state, by, at} | In the order in which work goes: request, ticket, runs, pull request, evidence, merge, release, deployment. The oldest of each comes first. |
| `cut` | yes or no | There is more than fits. What is nearest to where you look is here. |

```sh
plumbline trace show ticket:$LAMP
```
