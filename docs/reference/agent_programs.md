<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: agent_programs

Everything that can be done with agent_programs. [The guide](../guide/agent_programs.md) explains how it fits together.

## Agent programs

The programs that agents here can work with in place of the built-in one, each with its exact version.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agent_programs_list` |
| Command line | `plumbline agent-programs list` |
| API | `POST /api/v1/ORGANIZATION/agent_programs.list` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, version, image, command, speaks, set_by, set_at, removed} |  |


## Remove an agent program

Agents cannot begin work with it any more. What is under way goes on.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agent_programs_remove` |
| Command line | `plumbline agent-programs remove` |
| API | `POST /api/v1/ORGANIZATION/agent_programs.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text | What an agent's `program` says. |
| `version` | number | Goes up by one with each change. |
| `image` | text | The container image it is in, by its exact contents: `NAME@sha256:...`. |
| `command` | text | The shell command that has it do a task. See the guide for what it finds. |
| `speaks` | anthropic\|compatible | How it talks with its model. |
| `set_by` | {member, client, run} |  |
| `set_at` | number |  |
| `removed` | yes or no | Optional. |


## Choose an agent program

Lets agents work with a program of your own, such as a command line coding agent, in place of the built-in one. You choose its exact version, and it stays at that until a person chooses another. Only a person who manages the organization can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agent_programs_set` |
| Command line | `plumbline agent-programs set` |
| API | `POST /api/v1/ORGANIZATION/agent_programs.set` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | Lower case letters, digits and dashes. |
| `image` | text | By its exact contents: `NAME@sha256:...`. A name or tag alone can change what it stands for. |
| `command` | text | The shell command that has it do a task. It finds the task in the file `$TASK_FILE`. |
| `speaks` | anthropic\|compatible |  |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text | What an agent's `program` says. |
| `version` | number | Goes up by one with each change. |
| `image` | text | The container image it is in, by its exact contents: `NAME@sha256:...`. |
| `command` | text | The shell command that has it do a task. See the guide for what it finds. |
| `speaks` | anthropic\|compatible | How it talks with its model. |
| `set_by` | {member, client, run} |  |
| `set_at` | number |  |
| `removed` | yes or no | Optional. |
