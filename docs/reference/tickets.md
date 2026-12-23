<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: tickets

Everything that can be done with tickets. [The guide](../guide/tickets.md) explains how it fits together.

## Cancel ticket

Closes a ticket without doing it.

| Through | Call |
|---|---|
| MCP | `tickets_cancel` |
| Command line | `plumbline tickets cancel` |
| API | `POST /api/v1/ORGANIZATION/tickets.cancel` |

It takes:

| Field | Value | |
|---|---|---|
| `epoch` | number | Optional. Needed when you hold it. |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
plumbline tickets cancel $OTHER
plumbline tickets cancel $ID --preview
plumbline tickets cancel $ID --expect ticket:$ID@$VERSION
```

## Claim

Takes a ticket that is ready, so that nobody else works on it. The answer has the epoch to quote when changing it.

| Through | Call |
|---|---|
| MCP | `tickets_claim` |
| Command line | `plumbline tickets claim` |
| API | `POST /api/v1/ORGANIZATION/tickets.claim` |

It takes:

| Field | Value | |
|---|---|---|
| `minutes` | number | Optional. How long to hold it without renewing. For agents, 30 if left out. For people, no limit. |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
EPOCH=$(plumbline tickets claim $OTHER --minutes 60 --only hold.epoch)
plumbline tickets claim $TICKET
```

## Claim next

Claims the first ready ticket of a team in one step. No ticket in the answer means nothing is ready.

| Through | Call |
|---|---|
| MCP | `tickets_claim_next` |
| Command line | `plumbline tickets claim-next` |
| API | `POST /api/v1/ORGANIZATION/tickets.claim_next` |

It takes:

| Field | Value | |
|---|---|---|
| `minutes` | number | Optional. |
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} | Optional. |

```sh
plumbline tickets claim-next core
```

## New ticket

Creates a ticket in a team, ready to start unless you put it in the backlog.

| Through | Call |
|---|---|
| MCP | `tickets_create` |
| Command line | `plumbline tickets create` |
| API | `POST /api/v1/ORGANIZATION/tickets.create` |

It takes:

| Field | Value | |
|---|---|---|
| `backlog` | yes or no | Optional. |
| `description` | text | Optional. |
| `priority` | number | Optional. 0 is urgent, 4 is lowest. 2 if left out. |
| `team` | text |  |
| `title` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
OTHER=$(plumbline tickets create core "Write the release note" --only id)
LATER=$(plumbline tickets create core "Retry refunds too" --backlog --only id)
SECOND=$(plumbline tickets create core "Show the retry on the receipt" --priority 1 --only id)
```

## Finish

Marks a ticket you hold as done.

| Through | Call |
|---|---|
| MCP | `tickets_finish` |
| Command line | `plumbline tickets finish` |
| API | `POST /api/v1/ORGANIZATION/tickets.finish` |

It takes:

| Field | Value | |
|---|---|---|
| `epoch` | number | From when you claimed it. |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
plumbline tickets finish $FIRST $EPOCH
```

## Ticket

One ticket, what it waits on, and what waits on it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_get` |
| Command line | `plumbline tickets get` |
| API | `POST /api/v1/ORGANIZATION/tickets.get` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `blocked_by` | list of {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |
| `blocks` | list of {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |
| `children` | list of {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |
| `ticket` | {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |
| `version` | number | Pass as `expect` when changing the ticket, to be refused if it changed in between. |

```sh
EPOCH=$(plumbline tickets get $FIRST --only ticket.hold.epoch)
VERSION=$(plumbline tickets get $ID --only version)
```

## Link tickets

Makes a ticket wait on another, or gives it a parent. Refused if work could then never be started.

| Through | Call |
|---|---|
| MCP | `tickets_link` |
| Command line | `plumbline tickets link` |
| API | `POST /api/v1/ORGANIZATION/tickets.link` |

It takes:

| Field | Value | |
|---|---|---|
| `kind` | blocked_by\|child_of |  |
| `other` | text |  |
| `ticket` | text |  |

```sh
plumbline tickets link $FIRST blocked_by $SECOND   # refused
plumbline tickets link $LATER child_of $FIRST
plumbline tickets link $SECOND blocked_by $FIRST
```

## Tickets

A team's tickets, most urgent first and then oldest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_list` |
| Command line | `plumbline tickets list` |
| API | `POST /api/v1/ORGANIZATION/tickets.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `finished` | yes or no | Optional. Finished and cancelled tickets instead of open ones. |
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline tickets list core --finished
```

## Ready work

Tickets that can be started now: not started, not held, and waiting on nothing. Most urgent first, then oldest.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_ready` |
| Command line | `plumbline tickets ready` |
| API | `POST /api/v1/ORGANIZATION/tickets.ready` |

It takes:

| Field | Value | |
|---|---|---|
| `limit` | number | Optional. 20 if left out, 100 at most. |
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {claims, created_at, created_by, created_seq, description, hold, id, parent, priority, status, team, title} |  |

```sh
plumbline tickets ready core
plumbline --json tickets ready core
```

## Release

Gives a ticket you hold back, so that someone else can take it.

| Through | Call |
|---|---|
| MCP | `tickets_release` |
| Command line | `plumbline tickets release` |
| API | `POST /api/v1/ORGANIZATION/tickets.release` |

It takes:

| Field | Value | |
|---|---|---|
| `epoch` | number | From when you claimed it. |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
plumbline tickets release $OTHER $EPOCH
```

## Renew hold

Keeps your hold on a ticket for longer.

| Through | Call |
|---|---|
| MCP | `tickets_renew` |
| Command line | `plumbline tickets renew` |
| API | `POST /api/v1/ORGANIZATION/tickets.renew` |

It takes:

| Field | Value | |
|---|---|---|
| `epoch` | number |  |
| `minutes` | number | Optional. |
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
plumbline tickets renew $OTHER $EPOCH --minutes 60
```

## Reopen

Opens a finished or cancelled ticket again.

| Through | Call |
|---|---|
| MCP | `tickets_reopen` |
| Command line | `plumbline tickets reopen` |
| API | `POST /api/v1/ORGANIZATION/tickets.reopen` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `claims` | number | How many times it has been claimed. |
| `created_at` | number |  |
| `created_by` | text |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `description` | text |  |
| `hold` | {epoch, holder, until} | Optional. |
| `id` | text |  |
| `parent` | text | Optional. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `status` | backlog\|not_started\|in_progress\|done\|cancelled |  |
| `team` | text |  |
| `title` | text |  |

```sh
plumbline tickets reopen $OTHER
plumbline tickets reopen $ID --expect ticket:$ID@$VERSION   # refused
```

## Remove link

Removes a link between two tickets.

| Through | Call |
|---|---|
| MCP | `tickets_unlink` |
| Command line | `plumbline tickets unlink` |
| API | `POST /api/v1/ORGANIZATION/tickets.unlink` |

It takes:

| Field | Value | |
|---|---|---|
| `kind` | blocked_by\|child_of |  |
| `other` | text |  |
| `ticket` | text |  |

```sh
plumbline tickets unlink $LATER child_of $FIRST
```
