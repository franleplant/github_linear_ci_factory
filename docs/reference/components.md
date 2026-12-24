<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: components

Everything that can be done with components. [The guide](../guide/components.md) explains how it fits together.

## Component

One component: how to use it, what it asks for and gives back, its text, and which workflows use it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `components_get` |
| Command line | `plumbline components get` |
| API | `POST /api/v1/ORGANIZATION/components.get` |

It takes:

| Field | Value | |
|---|---|---|
| `component` | text |  |
| `version` | number | Optional. The newest if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `component` | {id, name, about, built_in, version, place, as_step} |  |
| `help` | text |  |
| `inputs` | list of {name, about, kind, options, default} |  |
| `outputs` | list of text | The names of what a workflow that runs it gets back. |
| `needs` | {read, write, manage, reach, when_untrusted, secrets, prove, directly, deploy} | What a workflow that uses it as a step has to allow itself. |
| `example` | text | A step that uses it, to put in a workflow. |
| `start` | text | A whole workflow with that step, to begin with. |
| `text` | text |  |
| `newest` | number |  |
| `used_by` | list of {workflow, name, versions} | The workflows that you can see and that use it, in any version. |

```sh
plumbline components get $GREET --only example
plumbline components get $GREET
plumbline components get open-ticket
```

## Components

Steps and workflows that you can use in yours: those that are built in, and those that your organization shares.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `components_list` |
| Command line | `plumbline components list` |
| API | `POST /api/v1/ORGANIZATION/components.list` |

It takes:

| Field | Value | |
|---|---|---|
| `search` | text | Optional. Only those with this in their name or description. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, about, built_in, version, place, as_step} | Your organization's first. |

```sh
plumbline components list --search release
plumbline components list
```
