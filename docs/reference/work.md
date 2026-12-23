<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: work

Everything that can be done with work. [The guide](../guide/work.md) explains how it fits together.

## Cancel lengthy work

Stops something that takes a while. What it has done already stays done.

| Through | Call |
|---|---|
| MCP | `work_cancel` |
| Command line | `plumbline work cancel` |
| API | `POST /api/v1/ORGANIZATION/work.cancel` |

It takes:

| Field | Value | |
|---|---|---|
| `work` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `operation` | text | The operation that started it. |
| `subject` | text | What it works on, such as `outgoing_address:k3f9`. |
| `place` | text |  |
| `by` | text | Who started it. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `run` | text | Optional. The run it came from, if it came from one. |
| `state` | going\|finished\|cancelled\|failed |  |
| `done` | number | How many of `of` are done. |
| `of` | number | Optional. Absent while it is not known. |
| `problem` | text | Optional. Why it failed, and what to do. |
| `started` | number | Milliseconds since 1970. |
| `ended` | number | Optional. Milliseconds since 1970. Absent while it goes on. |

```sh
plumbline work cancel $WORK
```

## Lengthy work

How far something is that takes a while: what is done, whether it goes on, and why it stopped if it failed.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `work_get` |
| Command line | `plumbline work get` |
| API | `POST /api/v1/ORGANIZATION/work.get` |

It takes:

| Field | Value | |
|---|---|---|
| `work` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `operation` | text | The operation that started it. |
| `subject` | text | What it works on, such as `outgoing_address:k3f9`. |
| `place` | text |  |
| `by` | text | Who started it. |
| `client` | text | Optional. The program that did it for them, if one did. |
| `run` | text | Optional. The run it came from, if it came from one. |
| `state` | going\|finished\|cancelled\|failed |  |
| `done` | number | How many of `of` are done. |
| `of` | number | Optional. Absent while it is not known. |
| `problem` | text | Optional. Why it failed, and what to do. |
| `started` | number | Milliseconds since 1970. |
| `ended` | number | Optional. Milliseconds since 1970. Absent while it goes on. |

```sh
plumbline work get $WORK
```

## All lengthy work

What takes a while and was started in places you can see. What still goes on comes first, then the newest.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `work_list` |
| Command line | `plumbline work list` |
| API | `POST /api/v1/ORGANIZATION/work.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, operation, subject, place, by, client, run, state, done, of, problem, started, ended} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline work list
```
