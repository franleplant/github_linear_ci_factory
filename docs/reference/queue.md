<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: queue

Everything that can be done with queue. [The guide](../guide/queue.md) explains how it fits together.

## Add to merge queue

Puts a pull request in line to merge, once nothing else is missing. It is tested exactly as it will land, together with everything ahead of it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_add` |
| Command line | `plumbline queue add` |
| API | `POST /api/v1/ORGANIZATION/queue.add` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. Refused if there are newer ones. |
| `stack` | yes or no | Optional. Also queue the pull requests that this one builds on. All of them land in one move, or none. |
| `bypass` | text | Optional. Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. It is tested all the same. |

It answers:

| Field | Value | |
|---|---|---|
| `entry` | {id, repo, branch, pulls, state, by, automatic, bypass, priority, urgent, overtaken, delays, tests, at, ended, history, removal, commit} |  |
| `pulls` | list of {id, title, author, head} |  |
| `place` | number | Optional. Its place in line, from 1. Absent once it is out. |
| `why` | text | Why it is where it is. |
| `expected` | number | Optional. When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. |
| `tests` | list of {test, verdict, checks, runs} | Every test it was in, oldest first, and those that looked for the cause of its failure. |
| `failed_before` | number | How many times it had to leave before because a check failed or took too long, with the same contents of its own. |
| `limit` | number | Optional. After how many times it is refused until its contents change. |
| `too_often` | text | Optional. Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. |
| `lost` | list of text | Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. |

```sh
ENTRY=$(plumbline queue add $PULL $HEAD --only entry.id)
```

## Allow one more try

Lets a pull request into the merge queue once more although it failed too often with the same contents, for example because the machines that run checks had failed. If that try fails too, it is refused again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_allow_try` |
| Command line | `plumbline queue allow-try` |
| API | `POST /api/v1/ORGANIZATION/queue.allow_try` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `reason` | text | Kept on record. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The commit it can be queued at. |

```sh
plumbline queue allow-try $PULL "The machine had no space left"   # refused, as it never failed
```

## Queue entry

One entry of a merge queue: where it stands and why, every test it was in, and everything that happened to it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_entry` |
| Command line | `plumbline queue entry` |
| API | `POST /api/v1/ORGANIZATION/queue.entry` |

It takes:

| Field | Value | |
|---|---|---|
| `entry` | text | Optional. The entry, by identifier. |
| `pull` | number | Optional. Or the latest entry of this pull request. |

It answers:

| Field | Value | |
|---|---|---|
| `entry` | {id, repo, branch, pulls, state, by, automatic, bypass, priority, urgent, overtaken, delays, tests, at, ended, history, removal, commit} |  |
| `pulls` | list of {id, title, author, head} |  |
| `place` | number | Optional. Its place in line, from 1. Absent once it is out. |
| `why` | text | Why it is where it is. |
| `expected` | number | Optional. When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. |
| `tests` | list of {test, verdict, checks, runs} | Every test it was in, oldest first, and those that looked for the cause of its failure. |
| `failed_before` | number | How many times it had to leave before because a check failed or took too long, with the same contents of its own. |
| `limit` | number | Optional. After how many times it is refused until its contents change. |
| `too_often` | text | Optional. Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. |
| `lost` | list of text | Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. |

```sh
plumbline queue entry --pull $PULL
```

## Freeze merging

Merges nothing through the queue until a time you set. Testing goes on, so whatever passed merges when the freeze ends. Freezing again while it lasts changes its end, which only a person can do if an agent is involved. A freeze by an agent ends after a day at most, unless the settings say otherwise, and only a person can let an agent set another within a day of it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_freeze` |
| Command line | `plumbline queue freeze` |
| API | `POST /api/v1/ORGANIZATION/queue.freeze` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. |
| `until` | number | Milliseconds since 1970, at most 90 days from now. For an agent, at most as far away as the settings allow, which is a day unless a person changed it. |
| `reason` | text | Everyone who has something in line sees this. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue freeze web $UNTIL "Nothing changes during the sale"
```

## Merge queue

The merge queue of a branch: who is in line and why, what is being tested on top of what, when each should merge, and what happened last.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_get` |
| Command line | `plumbline queue get` |
| API | `POST /api/v1/ORGANIZATION/queue.get` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue get web
```

## Queue history

What merged through a queue and what left it, newest first, with the reasons.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_history` |
| Command line | `plumbline queue history` |
| API | `POST /api/v1/ORGANIZATION/queue.history` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {entry, pulls, place, why, expected} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline queue history web
```

## Let agents pause again

Lets an agent pause the queue or freeze its merges once more, though one did so within the last day. Only a person who manages the repository can do this.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_let_agents_pause` |
| Command line | `plumbline queue let-agents-pause` |
| API | `POST /api/v1/ORGANIZATION/queue.let_agents_pause` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue let-agents-pause web   # refused, as a person has to confirm it
```

## Accept lost tests

Accepts that tests which failed before for a pull request can no longer be tried, for example because they were removed on purpose. The pull request can then be queued without them. If one of them fails again later, it has to pass again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_let_cases_go` |
| Command line | `plumbline queue let-cases-go` |
| API | `POST /api/v1/ORGANIZATION/queue.let_cases_go` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `reason` | text | Kept on record. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `tests` | list of text | The tests, by name. |

```sh
plumbline queue let-cases-go $PULL "They tested the old page"   # refused, as no test is missing
```

## Merge queues

The branches that change only through a merge queue, with how many entries wait in each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_list` |
| Command line | `plumbline queue list` |
| API | `POST /api/v1/ORGANIZATION/queue.list` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Optional. Only this repository, by name or identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `queues` | list of {repo, repo_name, branch, waiting, testing, paused, frozen} |  |

```sh
plumbline queue list
```

## Queue measures

How a merge queue did over a time: how long merging took, how much failed and why, how often entries were tested again, and what it cost.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_measures` |
| Command line | `plumbline queue measures` |
| API | `POST /api/v1/ORGANIZATION/queue.measures` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. |
| `days` | number | Optional. How many days back, from 1 to 90. 14 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `since` | number | Milliseconds since 1970. |
| `all` | {merged, removed, usual_time, long_time, tests, failed, retests, cost} |  |
| `days` | list of {day, merged, removed, usual_time, long_time, tests, failed, retests, cost} | The same for each day, oldest first. Days begin at midnight UTC. |
| `causes` | list of {cause, times} |  |
| `unreliable` | list of {check, times} | Checks that failed and then passed on the same contents, most often first. |

```sh
plumbline queue measures web --days 30
```

## Pause merge queue

Stops testing and merging until a time you set, or until someone resumes the queue. Everyone keeps their place, and tests that run already go on. A pause by an agent ends after a day at most, unless the settings say otherwise. Only a person can make it longer, by pausing again while it lasts, or let an agent set another within a day of it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_pause` |
| Command line | `plumbline queue pause` |
| API | `POST /api/v1/ORGANIZATION/queue.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. |
| `until` | number | Optional. When the queue goes on by itself, in milliseconds since 1970, at most 90 days from now. An agent has to give this, at most as far away as the settings allow, which is a day unless a person changed it. Left out by a person, the pause lasts until someone ends it. |
| `reason` | text | Everyone who has something in line sees this. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue pause web "The machines are being replaced"
```

## Try another priority

Shows where an entry would go with another priority, or as an urgent fix, and how many entries would have to be tested again. Changes nothing.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_preview` |
| Command line | `plumbline queue preview` |
| API | `POST /api/v1/ORGANIZATION/queue.preview` |

It takes:

| Field | Value | |
|---|---|---|
| `entry` | text |  |
| `priority` | low\|normal\|high | Optional. |
| `urgent` | yes or no | Optional. Ahead of everything, whatever the limits. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | number | Its place now, from 1. |
| `to` | number | Its place afterwards. |
| `retested` | number | How many entries have to be tested again. |

```sh
plumbline queue preview $ENTRY --priority high
```

## Change queue priority

Gives an entry another priority, or puts an urgent fix ahead of everything, for a reason. An entry passes only those with a lower priority, and each of them only so many times.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_prioritize` |
| Command line | `plumbline queue prioritize` |
| API | `POST /api/v1/ORGANIZATION/queue.prioritize` |

It takes:

| Field | Value | |
|---|---|---|
| `entry` | text |  |
| `priority` | low\|normal\|high | Optional. |
| `urgent` | yes or no | Optional. Ahead of everything, whatever the limits. |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `place` | number | Its place now, from 1. |
| `to` | number | Its place afterwards. |
| `retested` | number | How many entries have to be tested again. |

```sh
plumbline queue prioritize $ENTRY "The shop shows the wrong hours" --priority high
```

## Remove from merge queue

Takes an entry out of the queue. What is behind it is tested again without it. The pull request stays open.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_remove` |
| Command line | `plumbline queue remove` |
| API | `POST /api/v1/ORGANIZATION/queue.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `entry` | text |  |
| `reason` | text | Optional. Shown to its author. |

It answers:

| Field | Value | |
|---|---|---|
| `entry` | {id, repo, branch, pulls, state, by, automatic, bypass, priority, urgent, overtaken, delays, tests, at, ended, history, removal, commit} |  |
| `pulls` | list of {id, title, author, head} |  |
| `place` | number | Optional. Its place in line, from 1. Absent once it is out. |
| `why` | text | Why it is where it is. |
| `expected` | number | Optional. When it should merge, in milliseconds since 1970, if everything passes and tests take as long as they usually do. Absent while nobody can tell. |
| `tests` | list of {test, verdict, checks, runs} | Every test it was in, oldest first, and those that looked for the cause of its failure. |
| `failed_before` | number | How many times it had to leave before because a check failed or took too long, with the same contents of its own. |
| `limit` | number | Optional. After how many times it is refused until its contents change. |
| `too_often` | text | Optional. Why it cannot be queued again with these contents, if it cannot. `queue.allow_try` lets it. |
| `lost` | list of text | Tests that failed before and kept it out because they were not tried again, by name, the first 20. They have to pass, or `queue.let_cases_go` accepts that they are gone. |

```sh
plumbline queue remove $ENTRY --reason "The hours are not decided yet"
```

## Resume merge queue

Lets a paused queue go on where it was.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_resume` |
| Command line | `plumbline queue resume` |
| API | `POST /api/v1/ORGANIZATION/queue.resume` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue resume web
```

## Change queue settings

Sets how many entries are tested together, how long they wait for company, how often a failed check is tried again, and the other limits. Leave out what stays. Only a person can do this. Anyone else can propose it with `rules.propose`.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_set` |
| Command line | `plumbline queue set` |
| API | `POST /api/v1/ORGANIZATION/queue.set` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. |
| `most` | number | Optional. The most entries tested and merged together, from 1 to 50. |
| `least` | number | Optional. Wait until there are this many to test together. At most `most`. |
| `wait_minutes` | number | Optional. But no longer than this many minutes. At most a day. |
| `at_once` | number | Optional. How many groups are tested at the same time, from 1 to 20. |
| `retries` | number | Optional. How many times a failed check is tried again on the same contents, up to 10. |
| `overtakes` | number | Optional. How many times later entries may go ahead of one, up to 100. |
| `failures` | number | Optional. How many times a pull request can leave because a check failed or took too long, before its own contents have to change. 0 for no limit, except for those that merge with no person involved. |
| `test_minutes` | number | Optional. A test that takes longer than this has failed. At most a day. |
| `agent_hours` | number | Optional. How many hours a pause or a freeze by an agent can last, up to 2160, which is 90 days. 0 so that agents cannot set one. |
| `reason` | text | Why, for whoever it affects. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue set web --most 10 --reason "Many small changes arrive at once"   # refused, as a person has to confirm it
```

## End freeze

Lets the queue merge again before the freeze would have ended.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `queue_thaw` |
| Command line | `plumbline queue thaw` |
| API | `POST /api/v1/ORGANIZATION/queue.thaw` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `branch` | text | Optional. The default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `repo_name` | text |  |
| `branch` | text |  |
| `required` | yes or no | The branch changes only through the queue. |
| `checks` | list of text | The checks that have to pass. |
| `settings` | {most, least, wait_minutes, at_once, retries, overtakes, failures, test_minutes, agent_hours} |  |
| `paused` | {by, reason, at, until, by_agent} | Optional. |
| `frozen` | {by, reason, at, until, by_agent} | Optional. |
| `agents_from` | number | Optional. Until then no agent can pause it or freeze its merges, because one did so. Absent if they can. |
| `entries` | list of {entry, pulls, place, why, expected} | Everyone in line, the first to merge first. |
| `tests` | list of {test, verdict, checks, runs} | What is being tested, in the same order. |
| `recent` | list of {entry, pulls, place, why, expected} | The latest that merged or left. |
| `usual` | number | Optional. How long a test usually takes, in milliseconds. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline queue thaw web
```
