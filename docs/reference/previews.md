<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: previews

Everything that can be done with previews. [The guide](../guide/previews.md) explains how it fits together.

## Close preview

Ends a preview, terminal or workbench now, and gives its machine back. What was not pushed from a workbench is kept.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `previews_close` |
| Command line | `plumbline previews close` |
| API | `POST /api/v1/ORGANIZATION/previews.close` |

It takes:

| Field | Value | |
|---|---|---|
| `preview` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
plumbline previews close $TERMINAL
plumbline previews close $PREVIEW
plumbline previews close $WORKBENCH
```

## Enter preview

Lets you into an open preview or terminal, and records that you were there. Its page does this for you.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `previews_enter` |
| Command line | `plumbline previews enter` |
| API | `POST /api/v1/ORGANIZATION/previews.enter` |

It takes:

| Field | Value | |
|---|---|---|
| `preview` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
plumbline previews enter $PREVIEW
```

## Preview

One preview or terminal: whether it is open, what it was made from, and until when it lasts.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `previews_get` |
| Command line | `plumbline previews get` |
| API | `POST /api/v1/ORGANIZATION/previews.get` |

It takes:

| Field | Value | |
|---|---|---|
| `preview` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
plumbline previews get $PREVIEW
plumbline previews get $WORKBENCH
```

## Previews

Running copies of changes that people can try, and terminals in the environment of a step. The newest first. Of every place you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `previews_list` |
| Command line | `plumbline previews list` |
| API | `POST /api/v1/ORGANIZATION/previews.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `about` | text | Optional. Only those made for this, such as `pull:k3f9`. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, kind, state, name, note, from, at, item, step, workflow, version, about, branch, contents, run, port, opened_by, created_at, created_seq, started_seq, opened_at, minutes, until, closed_at, command_first, each, taken_from, attempt, workbench} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
PREVIEW=$(plumbline previews list --place team:core --only items.0.id)
plumbline previews list --place team:core
```

## Start preview again

Starts a closed preview again, from the same version of the code.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `previews_start_again` |
| Command line | `plumbline previews start-again` |
| API | `POST /api/v1/ORGANIZATION/previews.start_again` |

It takes:

| Field | Value | |
|---|---|---|
| `preview` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
plumbline previews start-again $PREVIEW
```
