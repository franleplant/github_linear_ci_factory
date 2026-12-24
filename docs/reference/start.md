<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: start

Everything that can be done with start. [The guide](../guide/start.md) explains how it fits together.

## First steps

What a new organization has already, and its sample project, if there is one.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `start_get` |
| Command line | `plumbline start get` |
| API | `POST /api/v1/ORGANIZATION/start.get` |

It answers:

| Field | Value | |
|---|---|---|
| `has` | {team, repository, provider, agent, merged} |  |
| `sample` | {state, by, at, step, made, in_person} | Optional. |
| `yours` | yes or no | Whether you can make a sample project, and remove it. |

```sh
plumbline start get
```

## Make sample project

Makes a small project with real content in each area: a repository, tickets, a pull request by an agent with evidence, a channel, a decision and a document. It has a team of its own, and can be removed again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `start_make_sample` |
| Command line | `plumbline start make-sample` |
| API | `POST /api/v1/ORGANIZATION/start.make_sample` |

It answers:

| Field | Value | |
|---|---|---|
| `state` | making\|ready\|removing\|removed\|{failed} |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `step` | number | How many steps are done. |
| `made` | JSON | What was made, by what it is in the sample: `repo`, `pull`, `ticket`, `channel` and so on. |
| `in_person` | yes or no | Optional. Whoever asked for it did so signed in, and not through a program. Then the repository accepts what the sample's agent reports, which only a person can decide. |

```sh
plumbline start make-sample
```

## Remove sample project

Deletes the repository of the sample, cancels its tickets, and puts its channel and document away. Its team stays, empty.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `start_remove_sample` |
| Command line | `plumbline start remove-sample` |
| API | `POST /api/v1/ORGANIZATION/start.remove_sample` |

It answers:

| Field | Value | |
|---|---|---|
| `state` | making\|ready\|removing\|removed\|{failed} |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `step` | number | How many steps are done. |
| `made` | JSON | What was made, by what it is in the sample: `repo`, `pull`, `ticket`, `channel` and so on. |
| `in_person` | yes or no | Optional. Whoever asked for it did so signed in, and not through a program. Then the repository accepts what the sample's agent reports, which only a person can decide. |

```sh
plumbline start remove-sample   # refused, as there is none yet
```
