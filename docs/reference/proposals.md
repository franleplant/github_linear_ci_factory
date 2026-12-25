<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: proposals

Everything that can be done with proposals. [The guide](../guide/proposals.md) explains how it fits together.

## Break down a goal

Asks for a goal to be broken into linked tickets. An agent proposes them, and nothing is created until someone accepts the proposal.

| Through | Call |
|---|---|
| MCP | `proposals_ask` |
| Command line | `plumbline proposals ask` |
| API | `POST /api/v1/ORGANIZATION/proposals.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. The team the tickets are for. Taken from `ticket` if left out. |
| `goal` | text | What should be true when all of it is done. |
| `ticket` | text | Optional. A ticket to break up. |
| `project` | text | Optional. A project that has this goal. What is created belongs to it. |
| `writer` | text | Optional. The agent or person who should write it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `goal` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `project` | text | Optional. The project it is for. What is created belongs to it. |
| `state` | created\|dropped\|asked\|written |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `run` | text | Optional. The run in which an agent writes it. |
| `not_started` | text | Optional. Why the agent that was asked could not start. |
| `written_by` | {member, client, run} | Optional. Who wrote or edited it last. |
| `written_at` | number | Optional. |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `tickets` | list of text | The tickets it became. |
| `origin` | {hash, untrusted} |  |

```sh
OTHER=$(plumbline proposals ask "Everything is faster" --team core --only id)
PLAN=$(plumbline proposals ask "Customers can pay in their own currency" --team core --only id)
```

## New tickets from proposal

Creates everything in a proposal in one step. If it was made for a ticket or a project, what is created becomes part of that. It can also give all of it to an agent, which starts on each ticket once nothing holds it up.

| Through | Call |
|---|---|
| MCP | `proposals_create` |
| Command line | `plumbline proposals create` |
| API | `POST /api/v1/ORGANIZATION/proposals.create` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `give_to` | text | Optional. The agent or person to whom every ticket is assigned that the proposal gives to nobody. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, wanted, created_at, updated_at, closed_at, fields} | Every ticket that was created or changed, as it is now, in the order of the changes. |
| `names` | JSON | The identifiers of the tickets that were given a name. |

```sh
plumbline proposals create $PLAN
```

## Drop proposal

Puts a proposal aside without creating anything. It can still be read.

| Through | Call |
|---|---|
| MCP | `proposals_drop` |
| Command line | `plumbline proposals drop` |
| API | `POST /api/v1/ORGANIZATION/proposals.drop` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |

```sh
plumbline proposals drop $OTHER
```

## Proposal

What was proposed for a goal, and what became of it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `proposals_get` |
| Command line | `plumbline proposals get` |
| API | `POST /api/v1/ORGANIZATION/proposals.get` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `goal` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `project` | text | Optional. The project it is for. What is created belongs to it. |
| `state` | created\|dropped\|asked\|written |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `run` | text | Optional. The run in which an agent writes it. |
| `not_started` | text | Optional. Why the agent that was asked could not start. |
| `written_by` | {member, client, run} | Optional. Who wrote or edited it last. |
| `written_at` | number | Optional. |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `tickets` | list of text | The tickets it became. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline proposals get $PLAN
```

## Proposals

Goals that were asked to be broken into tickets, latest first. Those still open, unless you ask for the others.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `proposals_list` |
| Command line | `plumbline proposals list` |
| API | `POST /api/v1/ORGANIZATION/proposals.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. The team that they are for. This or `project` is needed. |
| `project` | text | Optional. Only those for this project. |
| `over` | yes or no | Optional. Those that were created or dropped, instead. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, team, goal, ticket, project, state, asked_by, asked_at, writer, run, not_started, written_by, written_at, remarks, changes, tickets, origin} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline proposals list core
```

## Write proposal

Proposes the tickets and links for a goal, or replaces what was proposed. Nothing is created yet. Give each ticket a name to link others to it, as $name.

| Through | Call |
|---|---|
| MCP | `proposals_write` |
| Command line | `plumbline proposals write` |
| API | `POST /api/v1/ORGANIZATION/proposals.write` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `remarks` | text | Optional. What to know when judging it, such as what you left out and why. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `goal` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `project` | text | Optional. The project it is for. What is created belongs to it. |
| `state` | created\|dropped\|asked\|written |  |
| `asked_by` | {member, client, run} |  |
| `asked_at` | number |  |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `run` | text | Optional. The run in which an agent writes it. |
| `not_started` | text | Optional. Why the agent that was asked could not start. |
| `written_by` | {member, client, run} | Optional. Who wrote or edited it last. |
| `written_at` | number | Optional. |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `tickets` | list of text | The tickets it became. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline proposals write $PLAN '[{"create": {"name": "store", "title": "Store the currency"}}, {"create": {"title": "Show it", "blocked_by": ["$store"]}}]' --remarks "Refunds are left out. They need a decision first."
```
