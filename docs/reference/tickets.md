<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: tickets

Everything that can be done with tickets. [The guide](../guide/tickets.md) explains how it fits together.

## What an agent can do

What an agent is said to be able to do, and the services that it can use. Tickets that need anything else do not go to it by themselves.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_abilities` |
| Command line | `plumbline tickets abilities` |
| API | `POST /api/v1/ORGANIZATION/tickets.abilities` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `said` | list of text | What someone said that it can do. |
| `uses` | list of text | Services that it can use, which count too. |
| `tried` | list of {member, ability, done, gave_up, in_a_row} | Optional. What came of the tickets that need these. After it gave up two in a row, no more go to it by themselves, until someone names it in `add` once more. |
| `can_change` | yes or no | You can change what is said. |

```sh
plumbline tickets abilities $IDLE
```

## Accept text

Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access.

| Through | Call |
|---|---|
| MCP | `tickets_accept` |
| Command line | `plumbline tickets accept` |
| API | `POST /api/v1/ORGANIZATION/tickets.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets accept $SECOND
```

## Say what it asks for is right

An agent or a program changed what a person had asked for in this ticket, and you say that it is right as it is now. To have something back instead, write it again with tickets.update. Only a person with write access does this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_agree` |
| Command line | `plumbline tickets agree` |
| API | `POST /api/v1/ORGANIZATION/tickets.agree` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `version` | number | What you read, from `reworded` of tickets.get. Refused if it was changed again since. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets agree $FIRST 1   # refused
```

## Change many tickets

Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name.

| Through | Call |
|---|---|
| MCP | `tickets_apply` |
| Command line | `plumbline tickets apply` |
| API | `POST /api/v1/ORGANIZATION/tickets.apply` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. Where new tickets go that do not say otherwise. |
| `changes` | list of {create}\|{update}\|{link}\|{unlink}\|{put_off}\|{set_status}\|{cancel}\|{reopen} | In order. A change can name tickets that those before it create. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Every ticket that was created or changed, as it is now, in the order of the changes. |
| `names` | JSON | The identifiers of the tickets that were given a name. |

```sh
plumbline tickets apply '[{"create": {"name": "form", "title": "Change the form"}}, {"create": {"title": "Announce it", "blocked_by": ["$form"]}}]' --team core
```

## Before you give it

What stands against giving a ticket to an agent now: that it is only a title, that someone already has one that asks for the same, that whoever had it may still be at it, that several agents left it one after the other and why, or that no agent can do it and why. And the agents of the team, with what each lacks for it and how many tickets each has already.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_before_giving` |
| Command line | `plumbline tickets before-giving` |
| API | `POST /api/v1/ORGANIZATION/tickets.before_giving` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `only_title` | yes or no | It has nothing but a title: no description, no criteria, no ticket above it and no answered question. An agent would have to guess what is meant. Comments do not count. |
| `same_as` | {ticket, title, with} | Optional. Another open ticket that someone has and that has nearly the same title. If this is given too, the same is done twice. Link the two if both are needed, or close one as a duplicate. |
| `same_unseen` | yes or no | Optional. There is such a ticket in a place that you cannot see. |
| `had` | {holder, heard, ended} | Optional. Someone had it until their hold ran out, less than two hours after they were last heard from. They may still be at it, and then the same is done twice. |
| `stopped` | {ticket, agent, could_not_begin, heard, why} | Optional. The agent that had it last stopped there, and nobody went on with it since. Say what is missing as `why` in `tickets.give` if you give it again. |
| `left_by` | list of text | Optional. Several agents took it one after the other in the last seven days and left it unfinished, the latest last, and no person has said anything on it or changed what it asks for since. What stopped them may stop the next one. |
| `left` | list of {agent, at, run, why} | Optional. The same agents in the same order, with what each said when it left. Read this before you say what is missing. |
| `nobody` | {needs, repositories, gave_up} | Optional. What keeps every agent of the team that is not paused from doing it, if none can. |
| `paused` | list of text | Optional. Agents of the team that could do it and are paused, if no other can. Let one go on instead of looking for another. |
| `agents` | list of {agent, needs, repositories, gave_up, has} | The agents that take tickets of the team: first those that lack nothing, and of those first whoever has the least to do. |

```sh
plumbline tickets before-giving $SIGN
```

## What a change brought

The tickets whose cause is this merged pull request, as someone said or because taking it back closes them. Also names the other changes that rest on the same guess.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_brought_by` |
| Command line | `plumbline tickets brought-by` |
| API | `POST /api/v1/ORGANIZATION/tickets.brought_by` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number | The number of a pull request. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of text | Such as `ticket:k3f9`, as far as you may see them. |
| `same_guess` | list of {pull, title, by, assumed, merged} | Optional. Once something speaks against it, because it brought one of these or is being taken back: the other changes whose author assumed the same. They may be wrong in the same way. |
| `same_guess_unseen` | yes or no | Optional. There are more of those that you cannot see. Nothing says so of what is in a private place. |

```sh
plumbline tickets brought-by $PULL
```

## Say what an agent can do

Adds to what an agent can do, or takes something away, in the words that tickets have in `needs`. Where Plumbline chooses which agent gets a ticket, only one that can do all that the ticket needs gets it. The agent itself, whoever answers for it, and whoever manages the organization can say so.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_can_do` |
| Command line | `plumbline tickets can-do` |
| API | `POST /api/v1/ORGANIZATION/tickets.can_do` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text | The agent. |
| `add` | list of text | Optional. What it can do, such as `rust` or `design`. |
| `remove` | list of text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `said` | list of text | What someone said that it can do. |
| `uses` | list of text | Services that it can use, which count too. |
| `tried` | list of {member, ability, done, gave_up, in_a_row} | Optional. What came of the tickets that need these. After it gave up two in a row, no more go to it by themselves, until someone names it in `add` once more. |
| `can_change` | yes or no | You can change what is said. |

```sh
plumbline tickets can-do $IDLE --add design
```

## Cancel ticket

Closes a ticket without doing it. Whoever waits on it is told. An agent that works on it stops, and what it wrote down and pushed stays.

| Through | Call |
|---|---|
| MCP | `tickets_cancel` |
| Command line | `plumbline tickets cancel` |
| API | `POST /api/v1/ORGANIZATION/tickets.cancel` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `reason` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket. Needed when you hold it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets cancel $OTHER "The release was called off"
plumbline tickets cancel $ID "No longer wanted" --preview
plumbline tickets cancel $ID "No longer wanted" --expect ticket:$ID@$VERSION
```

## What may have brought it

For a bug, the versions that reached people shortly before it was reported, with their changes, or what merged in the two weeks before where nothing is deployed or released from here. Those that share words with the ticket come first, with the words. That is a guess: read the change before you take it back with `pulls.revert`.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_causes` |
| Command line | `plumbline tickets causes` |
| API | `POST /api/v1/ORGANIZATION/tickets.causes` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `reported_at` | number | When it was first reported, by the ticket or by a customer. What went out later is left out. |
| `cause` | {change, said_by, said_at} | Optional. |
| `went_out` | list of {repo, at, deployment, target, can_go_back, went_back, tag, release, changes} | The last versions that reached people before then, newest first. |
| `can_name` | yes or no | You may say what brought it. |

```sh
plumbline tickets causes $FAULT
```

## Take ticket

Takes a ticket that is ready and assigns it to you, so that nobody else works on it. Keep `hold.epoch` of the answer: writing a note, releasing and finishing ask for it.

| Through | Call |
|---|---|
| MCP | `tickets_claim` |
| Command line | `plumbline tickets claim` |
| API | `POST /api/v1/ORGANIZATION/tickets.claim` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `minutes` | number | Optional. How long to hold it without a sign of life. Left out, it is what the team set: at first 30 for agents, and no limit for people. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets claim $SWAP
plumbline tickets claim $OTHER
EPOCH=$(plumbline tickets claim $OTHER --minutes 60 --only hold.epoch)
```

## Take next ticket

Takes the first ready ticket of a team in one step. One that is assigned to you comes before the rest. An agent gets none with nearly the same title as one that someone has. No ticket in the answer means nothing is ready for you, and `because` says why.

| Through | Call |
|---|---|
| MCP | `tickets_claim_next` |
| Command line | `plumbline tickets claim-next` |
| API | `POST /api/v1/ORGANIZATION/tickets.claim_next` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Its handle, such as `core`. `access.teams` lists those you can see. |
| `repository` | text | Optional. Only work in this repository. |
| `labels` | list of text | Optional. All of these labels. |
| `abilities` | list of text | Optional. What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, what is on record about you counts (`tickets.can_do`), and if nothing is, no work is left out. |
| `minutes` | number | Optional. How long to hold it without a sign of life. |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | {id, team, title, description, type, category, status, priority, assignee, labels, estimate, start, due, project, milestone, cycle, rolled_over, repositories, needs, fields, criteria, proof, created_by, created_at, created_seq, created_nth, updated_at, closed_at, parent, duplicate_of, hold, had, claims, put_off, waiting, later, wanted, reopened, reason, reopened_why, completed_anyway, word, shaken, agreed, temporary_until, summary, origin, home, changed, hidden} | Optional. |
| `because` | text | Optional. Why this one came before others: it was assigned to you, or its goal was put first and you can see that goal. Without a ticket, why none of those that are ready is for you. |

```sh
plumbline tickets claim-next core
```

## It is done

Says that tickets an agent finished are done as they are, when only the agent says so, when it says that something is left, or when something that they were built on was opened again. Nobody is asked about them any more. Only a person can say so. If something has to be done after all, use tickets.reopen.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_confirm` |
| Command line | `plumbline tickets confirm` |
| API | `POST /api/v1/ORGANIZATION/tickets.confirm` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `more` | list of text | Optional. Others of which the same is true. Those that nobody has to confirm are left as they are. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of text | The tickets that were confirmed. |

```sh
plumbline tickets confirm $FIRST   # refused
```

## Conflicts

Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_conflicts` |
| Command line | `plumbline tickets conflicts` |
| API | `POST /api/v1/ORGANIZATION/tickets.conflicts` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. |
| `ticket` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, ticket, team, field, theirs, by, at, why, origin} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
CONFLICT=$(plumbline tickets conflicts --team core --only items.0.id)
```

## Starting context

What you need to begin on a ticket: what it asks for, what people wrote on it lately, where the work stands, what it waits on and is part of, decisions, guidance of its repositories, and what is remembered about them. You set how long it may be, and are told what was left out and how to get it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_context` |
| Command line | `plumbline tickets context` |
| API | `POST /api/v1/ORGANIZATION/tickets.context` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `limit` | number | Optional. The most characters of text to return, from 1,000 to 400,000. 24,000 if left out. A model token is about four characters. |

It answers:

| Field | Value | |
|---|---|---|
| `sections` | list of {title, text, from} | The most important first. |
| `left_out` | list of {what, size, operation, input} |  |
| `size` | number | How many characters of text the sections have. |
| `limit` | number |  |

```sh
plumbline tickets context $SECOND --limit 8000
```

## New ticket

Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way.

| Through | Call |
|---|---|
| MCP | `tickets_create` |
| Command line | `plumbline tickets create` |
| API | `POST /api/v1/ORGANIZATION/tickets.create` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `title` | text |  |
| `description` | text | Optional. |
| `type` | text | Optional. `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `priority` | number | Optional. 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. A member's identifier. Someone who only assigns a ticket does not hold it. |
| `labels` | list of text | Optional. All of its labels. |
| `estimate` | number | Optional. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. Its identifier, as in `projects.list`. |
| `milestone` | text | Optional. Its identifier, as in `projects.get`. |
| `cycle` | text | Optional. Its identifier, as in `cycles.list`. |
| `repositories` | list of text | Optional. Repositories the work is in. |
| `needs` | list of text | Optional. What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | Optional. The team's own fields. `null` clears one. |
| `criteria` | list of text | Optional. All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. |
| `proof` | none\|supported\|accepted | Optional. What the ticket asks of its criteria before it is done. |
| `backlog` | yes or no | Optional. Accepted but not wanted yet, so not ready. |
| `blocked_by` | list of text | Optional. Tickets that have to finish before this one can start. |
| `parent` | text | Optional. The ticket this is a part of. |
| `found_while` | text | Optional. The ticket someone was working on when they found this. Worked out from what you hold if left out. |
| `unrelated` | yes or no | Optional. It has nothing to do with the ticket you hold. |
| `temporary_hours` | number | Optional. Yours alone for this many hours, then removed, leaving a line on the parent, which it needs. For an agent's own steps. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline --offline tickets create core "Explain the retry in the documentation" --blocked-by $FIRST
SWAP=$(plumbline tickets create core "Redraw the diagram" --only id)
SIGN=$(plumbline tickets create core "Draw the new sign" --needs design --only id)
```

## Finish

Marks a ticket you hold as done, or one that an agent says it is done with. Refused while something is missing, unless you manage the team and say why it is done anyway.

| Through | Call |
|---|---|
| MCP | `tickets_finish` |
| Command line | `plumbline tickets finish` |
| API | `POST /api/v1/ORGANIZATION/tickets.finish` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket, from when you took it. Not needed with `anyway`. |
| `anyway` | text | Optional. Why it is done although something is missing. Stays visible. Needs manage access. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets finish $FIRST --epoch $MINE
plumbline tickets finish $WISH --anyway "It works, and has no pull request"
```

## Needs someone now

Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_flagged` |
| Command line | `plumbline tickets flagged` |
| API | `POST /api/v1/ORGANIZATION/tickets.flagged` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

```sh
plumbline tickets flagged core
```

## Agents without work

Agents that have nothing left to do, or whose work only waits for someone to look at it, by team, and why: tickets are ready and nobody took them, the rest waits on something, nothing is planned, or nothing is left. It lists what they could start now, and what has to be done first. Give them tickets with `tickets.give_out`, after a look at those in `look_first`, or let them go on by themselves until a time with `tickets.keep_on`.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_free_agents` |
| Command line | `plumbline tickets free-agents` |
| API | `POST /api/v1/ORGANIZATION/tickets.free_agents` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. Only this agent. |
| `project` | text | Optional. Only for the tickets of this project. Then only teams are listed in which one of them is ready, and with them tickets that an agent was given and stopped at. Agents that could do none of them are left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | number | How many agents have nothing left to do that you can see. Paused ones are left out. |
| `teams` | list of {team, agents, why, ready, gives, stopped, look_first, suits_none, suits_none_count, ready_count, stopped_at, waiting, first, paused, put_off, until, not_planned, taken, can_give} | Teams where you can give out tickets come first, and among them those whose agents have something to do. |
| `ready_count` | number | Optional. Only with `project`: how many of its tickets are ready in all teams where you can give them out, also where no agent is free. |
| `not_begun` | list of {agent, ticket} | Agents that have a ticket already and did not begin. One ticket for each. |
| `no_team` | list of text | Agents that can change tickets in no team that you can see. |
| `at_work` | list of {team, agents, ready_count, can_give} | Optional. Agents at work whose team has more tickets that are ready, and that do not take the next one by themselves. |
| `keep_on` | list of {team, by, at, until, on, agents, can_stop} | Optional. Agents that take the next ticket by themselves until a time, or did until a day ago. |

```sh
plumbline tickets free-agents
```

## Ticket

One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands.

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
| `full` | yes or no | Optional. The original text of a ticket that was summarized, which is left out otherwise. |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | {id, team, title, description, type, category, status, priority, assignee, labels, estimate, start, due, project, milestone, cycle, rolled_over, repositories, needs, fields, criteria, proof, created_by, created_at, created_seq, created_nth, updated_at, closed_at, parent, duplicate_of, hold, had, claims, put_off, waiting, later, wanted, reopened, reason, reopened_why, completed_anyway, word, shaken, agreed, temporary_until, summary, origin, home, changed, hidden} |  |
| `ready` | yes or no | It can be started now. |
| `parent` | {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Optional. |
| `blocked_by` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `blocks` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `children` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `relations` | list of {kind, outgoing, ticket} | Links that carry information and hold nothing up, from this ticket and to it. |
| `waits_on` | list of {kind, id, title, through} | Pull requests, runs, and decisions it was told to wait on. |
| `pulls` | list of {id, scope, title, branch, state, needs_work, counts, closes, after, waiting_since, given_back_at, merged} | Pull requests that close it. |
| `branches` | list of {repo, branch, by, at} | Optional. Branches named after it that were pushed, and that nobody has opened a pull request for. |
| `steps` | list of {parent, team, ticket, title, category, outcome, removed_at} | What is left of temporary tickets that were removed. |
| `note` | {ticket, team, seq, at, author, progress, findings, next, assumed, wrong, origin} | Optional. The latest note for whoever works on it next. |
| `compact` | yes or no | It was closed long ago, and only its summary is here. Ask with `full` for the original. |
| `done_without_support` | yes or no | Done, although not all of its criteria are supported by evidence. |
| `word` | {by, left, shown, on_word, last} | Optional. An agent finished it. What it said at the end, and what there is of its work. |
| `built_on` | {tickets, hidden} | Optional. What it was built on and was opened again, after this was finished. |
| `had_finished` | {member, client, run} | Optional. The agent that had finished it, if someone opened it again since and said why. |
| `untrusted` | yes or no | Its text is from outside the team, or from a run that read such text, and nobody here has accepted it. |
| `reworded` | {by, at, version, whose, title, title_now, description, criteria, less} | Optional. An agent or a program changed what a person had asked for here, and no person said that this is right. |
| `promises` | list of {ticket, team, promise, target, since, due, flagged, missed, kept} | What it was promised by the team's targets, and whether that was kept. |
| `from_outside` | {at, email, said} | Optional. It was sent through the public form or by email, and this was said since. |
| `given` | {ticket, team, agent, by, at, run, not_started, ended, tells, elsewhere, silent, done} | Optional. The agent it was given to, and the run that began because of it. |
| `version` | number | Pass as `expect` when changing the ticket, to be refused if it changed in between. |

```sh
plumbline tickets get $OTHER --only ticket.reopened_why
MINE=$(plumbline tickets get $FIRST --only ticket.hold.epoch)
VERSION=$(plumbline tickets get $ID --only version)
```

## Give to an agent

Assigns a ticket to an agent, which starts on it by itself: at once, or as soon as nothing holds the ticket up. An agent that runs elsewhere is told that it has the ticket. Give it again to have the agent start once more, and say in `why` what was missing. If you gave it out, or manage the team, you can also give it to another agent than the one that holds it: that one stops, and what it wrote down and pushed stays.

| Through | Call |
|---|---|
| MCP | `tickets_give` |
| Command line | `plumbline tickets give` |
| API | `POST /api/v1/ORGANIZATION/tickets.give` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `agent` | text | The agent that should do it. |
| `more` | list of text | Optional. Other tickets to give to it along with this one. Those that someone holds by now, or that are closed, are left as they are. |
| `why` | text | Optional. What is wrong or missing, if it comes back. Whoever goes on with it reads this first. At most 2000 characters. Only for work that an agent said is done or stopped, or to take the ticket from whoever holds it: then it says why, and is needed. |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | {id, team, title, description, type, category, status, priority, assignee, labels, estimate, start, due, project, milestone, cycle, rolled_over, repositories, needs, fields, criteria, proof, created_by, created_at, created_seq, created_nth, updated_at, closed_at, parent, duplicate_of, hold, had, claims, put_off, waiting, later, wanted, reopened, reason, reopened_why, completed_anyway, word, shaken, agreed, temporary_until, summary, origin, home, changed, hidden} |  |
| `ready` | yes or no | It can be started now. |
| `parent` | {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} | Optional. |
| `blocked_by` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `blocks` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `children` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `relations` | list of {kind, outgoing, ticket} | Links that carry information and hold nothing up, from this ticket and to it. |
| `waits_on` | list of {kind, id, title, through} | Pull requests, runs, and decisions it was told to wait on. |
| `pulls` | list of {id, scope, title, branch, state, needs_work, counts, closes, after, waiting_since, given_back_at, merged} | Pull requests that close it. |
| `branches` | list of {repo, branch, by, at} | Optional. Branches named after it that were pushed, and that nobody has opened a pull request for. |
| `steps` | list of {parent, team, ticket, title, category, outcome, removed_at} | What is left of temporary tickets that were removed. |
| `note` | {ticket, team, seq, at, author, progress, findings, next, assumed, wrong, origin} | Optional. The latest note for whoever works on it next. |
| `compact` | yes or no | It was closed long ago, and only its summary is here. Ask with `full` for the original. |
| `done_without_support` | yes or no | Done, although not all of its criteria are supported by evidence. |
| `word` | {by, left, shown, on_word, last} | Optional. An agent finished it. What it said at the end, and what there is of its work. |
| `built_on` | {tickets, hidden} | Optional. What it was built on and was opened again, after this was finished. |
| `had_finished` | {member, client, run} | Optional. The agent that had finished it, if someone opened it again since and said why. |
| `untrusted` | yes or no | Its text is from outside the team, or from a run that read such text, and nobody here has accepted it. |
| `reworded` | {by, at, version, whose, title, title_now, description, criteria, less} | Optional. An agent or a program changed what a person had asked for here, and no person said that this is right. |
| `promises` | list of {ticket, team, promise, target, since, due, flagged, missed, kept} | What it was promised by the team's targets, and whether that was kept. |
| `from_outside` | {at, email, said} | Optional. It was sent through the public form or by email, and this was said since. |
| `given` | {ticket, team, agent, by, at, run, not_started, ended, tells, elsewhere, silent, done} | Optional. The agent it was given to, and the run that began because of it. |
| `version` | number | Pass as `expect` when changing the ticket, to be refused if it changed in between. |

```sh
plumbline tickets give $SWAP $IDLE --why "It knows the diagrams"
plumbline tickets give $SWAP $IDLE   # refused
plumbline tickets give $GIVEN $HELPER
```

## Give out tickets

Assigns several tickets to agents in one step, each to the one you name, which starts on it by itself. An agent that runs elsewhere is told that it has the ticket. What someone else took meanwhile is left as it is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_give_out` |
| Command line | `plumbline tickets give-out` |
| API | `POST /api/v1/ORGANIZATION/tickets.give_out` |

It takes:

| Field | Value | |
|---|---|---|
| `to` | list of {ticket, agent} | Each ticket with the agent that should do it. `tickets.free_agents` lists tickets that are ready and agents without work. At most 100. |
| `different_now` | list of {tickets, what} | Optional. What you put right, or what they have to know, for those of them at which agents stopped. Agents that stopped for different reasons need different answers. |

It answers:

| Field | Value | |
|---|---|---|
| `given` | list of {ticket, agent} |  |
| `left` | list of text | Tickets that someone took, that were closed, or that were assigned to someone else before this. What was given to an agent that stopped at it goes to the new one. |

```sh
plumbline tickets give-out "[{\"ticket\":\"$MORE\",\"agent\":\"$IDLE\"}]"
```

## Repository guidance

What a repository tells whoever works in it, in full.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_guidance` |
| Command line | `plumbline tickets guidance` |
| API | `POST /api/v1/ORGANIZATION/tickets.guidance` |

It takes:

| Field | Value | |
|---|---|---|
| `repository` | text |  |
| `path` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text | The repository. |
| `path` | text |  |
| `text` | text |  |
| `origin` | {hash, untrusted} |  |

```sh
plumbline tickets guidance web AGENTS.md   # refused, there is no such file yet
```

## Hand back for review

Says that the open pull request for a ticket you hold is ready to be looked at again.

| Through | Call |
|---|---|
| MCP | `tickets_hand_back` |
| Command line | `plumbline tickets hand-back` |
| API | `POST /api/v1/ORGANIZATION/tickets.hand_back` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `epoch` | number | `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets hand-back $OTHER 1   # refused
```

## Ticket history

Everything that happened to a ticket, latest first, with who did it, for whom, and through which route.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_history` |
| Command line | `plumbline tickets history` |
| API | `POST /api/v1/ORGANIZATION/tickets.history` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `before` | number | Optional. Continue after this log position, from the last one you saw. |

```sh
plumbline tickets history $FIRST
```

## Let agents go on until a time

Lets agents take the next ready ticket of a team by themselves whenever they have nothing left to do, until the time you set. Work that waits for a look or for an answer does not hold them up. Each ticket is given in your name, so you hear what comes of it. An agent gets only what it can do (`tickets.can_do`). They leave out tickets that an agent stopped at and those whose text came from outside, and tickets with nearly the same title as one that someone has already. An agent that leaves two in a row takes no more. Only a person can do it.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_keep_on` |
| Command line | `plumbline tickets keep-on` |
| API | `POST /api/v1/ORGANIZATION/tickets.keep_on` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `agents` | list of text | The agents that go on, at most 100. Those that are at work now take the next one once they are free. |
| `until` | number | When it ends, in milliseconds since 1970, at most 7 days from now. What they are at then they still finish. |
| `replace` | yes or no | Optional. Also take over agents that go on for someone else, or in another team. An agent goes on for one person in one team at a time. Whoever let it go on is told. |
| `first` | list of {ticket, agent} | Optional. Tickets to begin with, each with one of these agents, as in `tickets.give_out`. The most urgent ones, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of text |  |
| `until` | number |  |

```sh
plumbline tickets keep-on core "[\"$IDLE\"]" $UNTIL   # refused
```

## Take no more tickets

Ends that agents take the next ticket of a team by themselves. They still finish what they are at.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_keep_on_no_more` |
| Command line | `plumbline tickets keep-on-no-more` |
| API | `POST /api/v1/ORGANIZATION/tickets.keep_on_no_more` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `agents` | list of text | Optional. Only these agents. All that go on in the team, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of text | The agents that take no more tickets by themselves. |

```sh
plumbline tickets keep-on-no-more core
```

## Labels

The labels that repositories offer for tickets, with what each is for. Tickets can have others as well.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_labels` |
| Command line | `plumbline tickets labels` |
| API | `POST /api/v1/ORGANIZATION/tickets.labels` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Optional. The identifier of a repository. All that you can read, if left out. |

```sh
plumbline tickets labels --repo $WEB
```

## Tickets like this

Tickets of any team that you can see and whose title says nearly the same, also those that are done or were decided against. Ask before you create a ticket.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_like` |
| Command line | `plumbline tickets like` |
| API | `POST /api/v1/ORGANIZATION/tickets.like` |

It takes:

| Field | Value | |
|---|---|---|
| `title` | text | What the ticket would be called. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {ticket, percent, shared} | Most alike first, at most 3. |

```sh
plumbline tickets like "Show a retry on the receipt"
```

## Link tickets

Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle.

| Through | Call |
|---|---|
| MCP | `tickets_link` |
| Command line | `plumbline tickets link` |
| API | `POST /api/v1/ORGANIZATION/tickets.link` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `kind` | blocked_by\|child_of\|duplicate_of\|found_while\|related_to\|replaces\|pull_request\|run\|decision |  |
| `other` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket. Needed to close one you hold as a duplicate. |

```sh
plumbline tickets link $FIRST blocked_by $SECOND   # refused
plumbline tickets link $LATER child_of $FIRST
plumbline tickets link $SECOND blocked_by $FIRST
```

## Tickets

Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_list` |
| Command line | `plumbline tickets list` |
| API | `POST /api/v1/ORGANIZATION/tickets.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. Look in this team. It can be left out if `filter` names a project, cycle, parent, or assignee. |
| `closed` | yes or no | Optional. Closed tickets instead of open ones. |
| `filter` | {categories, statuses, types, labels, assignee, unassigned, repository, project, cycle, parent, priority, text, ready, waiting} | Optional. |
| `temporary` | yes or no | Optional. Temporary tickets, which agents make for their own steps, instead of the others. |
| `limit` | number | Optional. About how many to return. 100 if left out, 500 at most. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline tickets list --team core --closed
plumbline tickets list --team core --filter '{"cycle": "core-1"}'
plumbline --offline tickets list --team core
```

## Move to another team

Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped.

| Through | Call |
|---|---|
| MCP | `tickets_move` |
| Command line | `plumbline tickets move` |
| API | `POST /api/v1/ORGANIZATION/tickets.move` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `team` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket. Needed when you hold it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets move $LATER refunds
```

## Say what brought it

Says which merged pull request brought what a ticket is about. Both pages show it, and whoever made the change hears of it. It changes no code: use `pulls.revert` for that.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_name_cause` |
| Command line | `plumbline tickets name-cause` |
| API | `POST /api/v1/ORGANIZATION/tickets.name_cause` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `pull` | number | The number of the merged pull request. |
| `not` | yes or no | Optional. It was not that one after all. Takes back what was said. |

It answers:

| Field | Value | |
|---|---|---|
| `cause` | {ticket, team, pull, by, at} | Optional. |

```sh
plumbline tickets name-cause $FAULT $PULL
plumbline tickets name-cause $FAULT $PULL --not
```

## Write note

Records where the work on a ticket stands, for whoever continues it: progress, findings, and what to do next. Only the holder can, and it keeps the hold.

| Through | Call |
|---|---|
| MCP | `tickets_note` |
| Command line | `plumbline tickets note` |
| API | `POST /api/v1/ORGANIZATION/tickets.note` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `epoch` | number | `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended. |
| `progress` | text | Optional. What has been done. |
| `findings` | text | Optional. What was learned, including what did not work. |
| `next` | text | Optional. What to do next. |
| `assumed` | list of text | Optional. What you took for granted because nobody had said, one sentence each, such as which of two meanings you chose. People see it next to the result. Up to 20. |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `team` | text |  |
| `seq` | number |  |
| `at` | number |  |
| `author` | {member, client, run} |  |
| `progress` | text | What has been done. |
| `findings` | text | What was learned, including what did not work. |
| `next` | text | What to do next. |
| `assumed` | list of text | Optional. What was taken for granted because nobody had said. |
| `wrong` | list of text | Optional. What of that a person said is wrong since. What holds instead stands among the acceptance criteria, or with why the ticket was opened again. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline tickets note $OTHER $EPOCH --progress "The list of changes is done." --next "Write the introduction." --assumed '["Only changes that customers see are meant."]'
```

## Notes

The notes on a ticket, latest first. The first says where the work stands now.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_notes` |
| Command line | `plumbline tickets notes` |
| API | `POST /api/v1/ORGANIZATION/tickets.notes` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {ticket, team, seq, at, author, progress, findings, next, assumed, wrong, origin} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline tickets notes $OTHER
```

## Get tickets for offline use

Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_pull` |
| Command line | `plumbline tickets pull` |
| API | `POST /api/v1/ORGANIZATION/tickets.pull` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `repository` | text | Optional. Only tickets for this repository. |
| `since` | number | Optional. From the last answer. Leave it out to get everything. |
| `after` | text | Optional. From the last answer, if it said that there is more. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {ticket, blocked_by, relations} |  |
| `gone` | list of text | Tickets to forget: removed, moved to another team, or no longer yours to see. |
| `position` | number | Send this as `since` next time. When fetching in pages, keep the one from the first page. |
| `next` | text | Optional. There is more. Ask again with this as `after`, or if it is `now`, with `position` as `since`. |

```sh
POSITION=$(plumbline tickets pull core --only position)
```

## Put off

Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it.

| Through | Call |
|---|---|
| MCP | `tickets_put_off` |
| Command line | `plumbline tickets put-off` |
| API | `POST /api/v1/ORGANIZATION/tickets.put_off` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `until` | number | Optional. Milliseconds since 1970. Leave it out to take the date away. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets put-off $LATER
plumbline tickets put-off $LATER --until 1900000000000
```

## Ready work

Tickets that you can start now: not started, not held, not put off, and waiting on nothing. Most urgent first, then oldest. A goal that someone put first goes before what is not urgent.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_ready` |
| Command line | `plumbline tickets ready` |
| API | `POST /api/v1/ORGANIZATION/tickets.ready` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Its handle, such as `core`. `access.teams` lists those you can see. |
| `repository` | text | Optional. Only work in this repository. |
| `labels` | list of text | Optional. All of these labels. |
| `abilities` | list of text | Optional. What you can do, such as `rust`. Work that needs anything else is left out. If this is left out, what is on record about you counts (`tickets.can_do`), and if nothing is, no work is left out. |
| `member` | text | Optional. Show what is ready for this member. You, if left out. |
| `limit` | number | Optional. 20 if left out, 100 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `tickets` | list of {id, team, title, type, category, status, priority, assignee, holder, labels, estimate, start, due, project, milestone, cycle, rolled_over, parent, ready, waiting, put_off, criteria, supported, word, stopped, wanted, created_at, updated_at, closed_at, fields} |  |
| `order` | text | How they are ordered, and what is left out. |

```sh
plumbline --offline tickets ready
plumbline tickets ready core
plumbline --json tickets ready core
```

## Release

Gives a ticket you hold back, so that someone else can take it. Leave a note first about where it stands.

| Through | Call |
|---|---|
| MCP | `tickets_release` |
| Command line | `plumbline tickets release` |
| API | `POST /api/v1/ORGANIZATION/tickets.release` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `epoch` | number | `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets release $OTHER $EPOCH
```

## Renew hold

Keeps your hold on a ticket for longer. Editing the ticket and writing notes do so too.

| Through | Call |
|---|---|
| MCP | `tickets_renew` |
| Command line | `plumbline tickets renew` |
| API | `POST /api/v1/ORGANIZATION/tickets.renew` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `epoch` | number | `hold.epoch` of the ticket, from when you took it. With it, nothing is done once your hold has ended. |
| `minutes` | number | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets renew $OTHER $EPOCH --minutes 60
```

## Reopen

Opens a closed ticket again. What waited on it waits again, agents at work on that are told, and what was finished after it and built on it is marked, for a person to look at. Say why.

| Through | Call |
|---|---|
| MCP | `tickets_reopen` |
| Command line | `plumbline tickets reopen` |
| API | `POST /api/v1/ORGANIZATION/tickets.reopen` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `why` | text | Optional. What is wrong or missing. Whoever goes on with it reads this first, and so do those who wait on it. |
| `same_agent` | yes or no | Optional. Give it back to the agent that had it, which begins once more as soon as nothing holds the ticket up. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets reopen $OTHER --why "The date in it is wrong"
plumbline tickets reopen $ID --expect ticket:$ID@$VERSION   # refused
```

## Set labels of a repository

Says which labels a repository offers for tickets about it, and what each is for. A new repository created from this one gets the same.

| Through | Call |
|---|---|
| MCP | `tickets_set_labels` |
| Command line | `plumbline tickets set-labels` |
| API | `POST /api/v1/ORGANIZATION/tickets.set_labels` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The identifier of the repository. |
| `labels` | list of {name, about} | All of its labels. |

```sh
plumbline tickets set-labels $WEB '[{"name": "slow", "about": "Takes more than a second."}]'
```

## Change status

Moves a ticket to one of the team's statuses. With write access you can plan it, put it in the backlog, or move it within its category. Any other move needs manage access, and stands until the next event.

| Through | Call |
|---|---|
| MCP | `tickets_set_status` |
| Command line | `plumbline tickets set-status` |
| API | `POST /api/v1/ORGANIZATION/tickets.set_status` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `status` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket. Needed when you hold it. |
| `reason` | text | Optional. Needed to set it to done while something is missing. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets set-status $LATER not_started
```

## Settle conflict

Decides an edit made offline: take it, or keep what the ticket says now.

| Through | Call |
|---|---|
| MCP | `tickets_settle_conflict` |
| Command line | `plumbline tickets settle-conflict` |
| API | `POST /api/v1/ORGANIZATION/tickets.settle_conflict` |

It takes:

| Field | Value | |
|---|---|---|
| `conflict` | text |  |
| `take` | yes or no | Take the edit. Otherwise the ticket stays as it is. |

```sh
plumbline tickets settle-conflict $CONFLICT --take
```

## These tickets

Tickets by their identifiers, in the order given. Those you cannot see are left out.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_some` |
| Command line | `plumbline tickets some` |
| API | `POST /api/v1/ORGANIZATION/tickets.some` |

It takes:

| Field | Value | |
|---|---|---|
| `tickets` | list of text | 500 at most. |

```sh
plumbline tickets some $FIRST $SECOND
```

## Suggestions

What to do with a ticket, taken from similar ones in the team: whether it is probably a duplicate, who could take it, its labels and its priority. Each comes with the tickets it rests on.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_suggest` |
| Command line | `plumbline tickets suggest` |
| API | `POST /api/v1/ORGANIZATION/tickets.suggest` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `duplicates` | list of {ticket, percent, shared} | Probably the same thing, most alike first. |
| `owner` | {value, speaks, of, because} | Optional. Who finished most of the similar tickets and is still here. |
| `labels` | list of {value, speaks, of, because} | Labels that at least half of the similar tickets have. |
| `priority` | {value, speaks, of, because} | Optional. The priority that most similar tickets have, 0 to 4. |
| `similar` | list of {ticket, percent, shared} | The tickets that owner, labels and priority were taken from. |

```sh
plumbline tickets suggest $FIRST
```

## Summarize ticket

Writes a better summary of a closed ticket than the one made by itself. Readers get it instead of the full text, which stays available.

| Through | Call |
|---|---|
| MCP | `tickets_summarize` |
| Command line | `plumbline tickets summarize` |
| API | `POST /api/v1/ORGANIZATION/tickets.summarize` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `summary` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets summarize $FIRST "Failed payments are tried once more with the same key."
```

## Send offline edits

Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle.

| Through | Call |
|---|---|
| MCP | `tickets_sync` |
| Command line | `plumbline tickets sync` |
| API | `POST /api/v1/ORGANIZATION/tickets.sync` |

It takes:

| Field | Value | |
|---|---|---|
| `position` | number | The log position the copy was up to when the edits were made. |
| `own` | list of number | Optional. Log positions of your own earlier syncs since then, so that they do not count as changes by someone else. |
| `edits` | list of {create}\|{update}\|{link}\|{unlink} | In the order they were made. 500 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `taken` | number | How many edits were taken in full. |
| `conflicts` | list of {id, ticket, team, field, theirs, by, at, why, origin} |  |
| `refused` | list of list | Edits that were refused for another reason, such as a ticket that is gone. The number of the edit, from 1, and why. |

```sh
plumbline tickets sync $POSITION "[{\"update\": {\"change\": {\"ticket\": \"$SECOND\", \"title\": \"Show retries on receipts\"}}}]"
```

## Take over

Ends someone's hold on a ticket and gives it to you or to someone you name. Needs manage access and a reason.

| Through | Call |
|---|---|
| MCP | `tickets_take_over` |
| Command line | `plumbline tickets take-over` |
| API | `POST /api/v1/ORGANIZATION/tickets.take_over` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `reason` | text |  |
| `to` | text | Optional. Who gets it. You, if left out. |
| `minutes` | number | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
EPOCH=$(plumbline tickets take-over $OTHER "It is needed today" --only hold.epoch)
```

## Remove link

Removes a link of a ticket. A ticket closed as a duplicate is reopened instead.

| Through | Call |
|---|---|
| MCP | `tickets_unlink` |
| Command line | `plumbline tickets unlink` |
| API | `POST /api/v1/ORGANIZATION/tickets.unlink` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `kind` | blocked_by\|child_of\|duplicate_of\|found_while\|related_to\|replaces\|pull_request\|run\|decision |  |
| `other` | text |  |
| `epoch` | number | Optional. `hold.epoch` of the ticket. Needed to close one you hold as a duplicate. |

```sh
plumbline tickets unlink $LATER child_of $FIRST
```

## Edit ticket

Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket.

| Through | Call |
|---|---|
| MCP | `tickets_update` |
| Command line | `plumbline tickets update` |
| API | `POST /api/v1/ORGANIZATION/tickets.update` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `title` | text | Optional. |
| `description` | text | Optional. |
| `type` | text | Optional. `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `priority` | number | Optional. 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. A member's identifier. Someone who only assigns a ticket does not hold it. |
| `labels` | list of text | Optional. All of its labels. |
| `estimate` | number | Optional. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. Its identifier, as in `projects.list`. |
| `milestone` | text | Optional. Its identifier, as in `projects.get`. |
| `cycle` | text | Optional. Its identifier, as in `cycles.list`. |
| `repositories` | list of text | Optional. Repositories the work is in. |
| `needs` | list of text | Optional. What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | Optional. The team's own fields. `null` clears one. |
| `criteria` | list of text | Optional. All of its acceptance criteria, one sentence each. Those whose words do not change keep their evidence. |
| `proof` | none\|supported\|accepted | Optional. What the ticket asks of its criteria before it is done. |
| `clear` | list of text | Optional. Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline tickets update $SECOND --title "Say on the receipt that it was retried"
plumbline tickets update $FIRST --labels payments --estimate 2
plumbline tickets update $LATER --cycle core-2
```

## Who can do it

The agents that take tickets of this team, those that can do this one first, and what the others lack for it: something that it needs, or a repository that they cannot change.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_who_can` |
| Command line | `plumbline tickets who-can` |
| API | `POST /api/v1/ORGANIZATION/tickets.who_can` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

```sh
plumbline tickets who-can $SIGN
```

## Why not ready

What keeps a ticket from being started: what it waits on directly, and what is at the bottom of that.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tickets_why` |
| Command line | `plumbline tickets why` |
| API | `POST /api/v1/ORGANIZATION/tickets.why` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `ready` | yes or no | It can be started now. |
| `reasons` | list of text | Each reason, in words. |
| `waits_on` | list of {kind, id, title, through} | What it waits on directly. |
| `roots` | list of {kind, id, title, through} | The work at the bottom of it all, which waits on nothing itself. Start here. |
| `hidden` | number | How many of either are in places you cannot see. |

```sh
plumbline tickets why $SECOND
```

## What ticket asked for before

Each time someone changed the title, description or acceptance criteria of a ticket, latest first: who, when, and what was different.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tickets_wordings` |
| Command line | `plumbline tickets wordings` |
| API | `POST /api/v1/ORGANIZATION/tickets.wordings` |

It takes:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `at` | number | Optional. Only what was changed at this time, such as the time of a line of tickets.history. |
| `before` | number | Optional. Go on from here, with `next` of the answer before. |

It answers:

| Field | Value | |
|---|---|---|
| `changes` | list of {n, by, at, title, title_now, description, criteria, less} |  |
| `next` | number | Optional. There is more before this one. |

```sh
plumbline tickets wordings $FIRST
```
