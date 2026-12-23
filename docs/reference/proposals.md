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
| `goal` | text | What should be true when all of it is done. |
| `team` | text | Optional. The team the tickets are for. Taken from `ticket` if left out. |
| `ticket` | text | Optional. A ticket to break up. |
| `writer` | text | Optional. The agent or person who should write it. |

It answers:

| Field | Value | |
|---|---|---|
| `asked_at` | number |  |
| `asked_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `goal` | text |  |
| `id` | text |  |
| `origin` | {hash, untrusted} |  |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `state` | created\|dropped\|asked\|written |  |
| `team` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `tickets` | list of text | The tickets it became. |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `written_at` | number | Optional. |
| `written_by` | text | Optional. Who wrote or edited it last. |

```sh
OTHER=$(plumbline proposals ask "Everything is faster" --team core --only id)
PLAN=$(plumbline proposals ask "Customers can pay in their own currency" --team core --only id)
```

## New tickets from proposal

Creates everything in a proposal in one step. If it was made for a ticket, what is created becomes part of that ticket.

| Through | Call |
|---|---|
| MCP | `proposals_create` |
| Command line | `plumbline proposals create` |
| API | `POST /api/v1/ORGANIZATION/proposals.create` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `names` | JSON | The identifiers of the tickets that were given a name. |
| `tickets` | list of {assignee, category, closed_at, created_at, criteria, cycle, due, estimate, fields, holder, id, labels, milestone, parent, priority, project, put_off, ready, rolled_over, start, status, supported, team, title, type, updated_at, waiting} | Every ticket that was created or changed, as it is now, in the order of the changes. |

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
| `asked_at` | number |  |
| `asked_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `goal` | text |  |
| `id` | text |  |
| `origin` | {hash, untrusted} |  |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `state` | created\|dropped\|asked\|written |  |
| `team` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `tickets` | list of text | The tickets it became. |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `written_at` | number | Optional. |
| `written_by` | text | Optional. Who wrote or edited it last. |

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
| `after` | text | Optional. |
| `over` | yes or no | Optional. Those that were created or dropped, instead. |
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {asked_at, asked_by, changes, goal, id, origin, remarks, state, team, ticket, tickets, writer, written_at, written_by} |  |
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
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `proposal` | text |  |
| `remarks` | text | Optional. What to know when judging it, such as what you left out and why. |

It answers:

| Field | Value | |
|---|---|---|
| `asked_at` | number |  |
| `asked_by` | text |  |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} |  |
| `goal` | text |  |
| `id` | text |  |
| `origin` | {hash, untrusted} |  |
| `remarks` | text | What to know when judging it, such as what was left out and why. |
| `state` | created\|dropped\|asked\|written |  |
| `team` | text |  |
| `ticket` | text | Optional. The ticket to break up. What is created becomes part of it. |
| `tickets` | list of text | The tickets it became. |
| `writer` | text | Optional. Who should write it. Anyone can, if left out. |
| `written_at` | number | Optional. |
| `written_by` | text | Optional. Who wrote or edited it last. |

```sh
plumbline proposals write $PLAN '[{"create": {"name": "store", "title": "Store the currency"}}, {"create": {"title": "Show it", "blocked_by": ["$store"]}}]' --remarks "Refunds are left out. They need a decision first."
```
