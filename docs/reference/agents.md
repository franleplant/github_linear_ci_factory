<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: agents

Everything that can be done with agents. [The guide](../guide/agents.md) explains how it fits together.

## Accept what an agent remembers

Says that something an agent learned from outside can be relied on. Until a person does this, trusted runs do not use it.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_accept_memory` |
| Command line | `plumbline agents accept-memory` |
| API | `POST /api/v1/ORGANIZATION/agents.accept_memory` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `memory` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text |  |
| `text` | text |  |
| `sources` | list of {place, left} |  |
| `untrusted` | yes or no | Written after reading something from outside that nobody had accepted. |
| `accepted` | {member, at} | Optional. |
| `run` | text | The run it was learned in. |
| `corrected_by` | {member, client, run} | Optional. The person who last changed what it says, if one did. |
| `at` | number |  |
| `seq` | number |  |

```sh
plumbline agents accept-memory $TRIAGE k3f9a   # refused
```

## What agents asked for

Access that agents you answer for asked for: what waits for an answer, and what was refused and can still be given.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_access_asked` |
| Command line | `plumbline agents access-asked` |
| API | `POST /api/v1/ORGANIZATION/agents.access_asked` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. Only what this agent asked for. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, agent, agent_name, place, place_name, level, why, untrusted, from_outside, at, refused, can_give, who_can, for_you, because} |  |

```sh
plumbline agents access-asked
```

## Add ready-made workflow

Creates a workflow that comes with the product, and the agents that work in it. You answer for both. It starts nothing until it is turned on.

| Through | Call |
|---|---|
| MCP | `agents_add_ready_made` |
| Command line | `plumbline agents add-ready-made` |
| API | `POST /api/v1/ORGANIZATION/agents.add_ready_made` |

It takes:

| Field | Value | |
|---|---|---|
| `ready_made` | text | Which one, by its `id`. |
| `team` | text | Optional. Such as `team:core`. |
| `repo` | text | Optional. Such as `repo:site`. |
| `channel` | text | Optional. |
| `zone` | text | Optional. The time zone of its schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out. |
| `turn_on` | yes or no | Optional. Turn it on at once. If not, you can look at it and change it first. |

It answers:

| Field | Value | |
|---|---|---|
| `workflow` | {id, place, owner, name, about, status, version, latest, reviewed, waits, path, of_agent, listens, everywhere, uses, shared, held, paused_by, repairs, missed, created_at, created_by} |  |
| `agents` | list of {id, version, definition} | The agents that work in it. Those there already that could do the work are used again. |
| `waits_for` | list of text | Places its agents cannot reach yet, because you do not manage them. Someone who does can give them access. |

```sh
plumbline agents add-ready-made goal-to-tickets --team team:core
```

## Add another like it

Adds an agent with the instructions, tools, places, limits and skills of one that is there. What people kept in its instructions goes along. What it remembers from its own tasks does not. You answer for the new one, and it can never do more than you can.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_another` |
| Command line | `plumbline agents another` |
| API | `POST /api/v1/ORGANIZATION/agents.another` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | The agent that the new one is like. |
| `name` | text | What the new one is called. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | {id, version, definition} |  |
| `waits_for` | list of text | Places the agent asks for and cannot reach yet, because you do not manage them. Someone who does can give it access. |

```sh
plumbline agents another $TRIAGE "Second triage"
```

## Apply improvement

Puts a proposed change to an agent or a workflow in force, exactly as it was compared with the version there is. All tasks of the comparison have to be over, and what it changes must not have changed since.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_apply_improvement` |
| Command line | `plumbline agents apply-improvement` |
| API | `POST /api/v1/ORGANIZATION/agents.apply_improvement` |

It takes:

| Field | Value | |
|---|---|---|
| `comparison` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `version` | number | The version that has the proposed text. |
| `waits_for` | list of text | Optional. Places that the agent asks for and that someone else still has to give it. |
| `waits` | yes or no | It waits until a person accepts it, as every new version of this workflow does. |

```sh
plumbline agents apply-improvement k3f9a   # refused
```

## Ask for access

For an agent that was refused something its task needs. Those who can give the access see it in their inbox, with your reason. Ask the same again later to learn what they said.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_ask_access` |
| Command line | `plumbline agents ask-access` |
| API | `POST /api/v1/ORGANIZATION/agents.ask_access` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Such as `team:core` or `repo:web`. |
| `level` | none\|read\|write\|manage |  |
| `why` | text | What your task needs it for, in a sentence for someone who did not watch. |

It answers:

| Field | Value | |
|---|---|---|
| `state` | waiting\|given\|refused |  |
| `said` | text | What to do now. |

```sh
plumbline agents ask-access team:core write "The ticket asks for a change there"   # refused
```

## Assign a task to an agent

Starts an agent on a task of its own. It can do no more for you than you could, and tells how it went when it is done.

| Through | Call |
|---|---|
| MCP | `agents_assign` |
| Command line | `plumbline agents assign` |
| API | `POST /api/v1/ORGANIZATION/agents.assign` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Its identifier or its name. |
| `task` | text | What it should do, in plain words. |
| `about` | text | Optional. What the task is about, such as `ticket:k3f9`. |
| `place` | text | Optional. The team or repository to work for. That of what it is about, if left out. |
| `dollars` | number | Optional. The most this may cost. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
RUN=$(plumbline agents assign $TRIAGE "Find tickets about the same thing" --place team:core --dollars 0.2 --only id)
```

## Tasks at their limit

Tasks of agents that cost all that they may, asked their model as often as they may, or worked as long as they may, and wait for you: what each cost, how far it is, and what it said last.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_at_limit` |
| Command line | `plumbline agents at-limit` |
| API | `POST /api/v1/ORGANIZATION/agents.at_limit` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text | Optional. Only this run. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, agent, agent_name, name, about, cost, limit, rest_elsewhere, reached, more, done, parts, said, untrusted, repeats, since, until, kept_until, begins_again, for_you, because} |  |

```sh
plumbline agents at-limit
```

## Check an agent

Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_check` |
| Command line | `plumbline agents check` |
| API | `POST /api/v1/ORGANIZATION/agents.check` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. |
| `definition` | {name, about, model, fallback, effort, tools, may, memory, helpers, hands, machine, program, limits, instructions} | Optional. If `text` is given too, it is changed to say this, and its comments stay. |

It answers:

| Field | Value | |
|---|---|---|
| `text` | text |  |
| `definition` | {name, about, model, fallback, effort, tools, may, memory, helpers, hands, machine, program, limits, instructions} | Optional. Absent if the text cannot be read. |
| `problems` | list of {line, field, message} |  |

```sh
plumbline agents check --text - < triage.toml
plumbline agents check --text - < coder.toml
```

## Agents that get nowhere

Agents at work that do the same steps again and again with the same results, or use much of their money, requests or time while no part of their plan gets done, also after they were told: what each repeats, what it cost so far, and how far it is. Tell them what to do with `agents.tell_these`, or end them with `agents.end_tasks`.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_circling` |
| Command line | `plumbline agents circling` |
| API | `POST /api/v1/ORGANIZATION/agents.circling` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, agent, agent_name, name, about, repeats, what, cost, limit, nearest, done, parts, no_further, said, untrusted, since, for_you, because} | What goes on longest first. |

```sh
plumbline agents circling
```

## Compare versions of an agent

Has two versions of an agent do the same past tasks again, to compare how they went, what they cost and how long they took. They only rehearse: nothing they do is kept. It costs what the models cost, for each version and task.

| Through | Call |
|---|---|
| MCP | `agents_compare` |
| Command line | `plumbline agents compare` |
| API | `POST /api/v1/ORGANIZATION/agents.compare` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Its identifier or its name. |
| `first` | number | The versions to compare. |
| `second` | number | Optional. Leave it out if you give `draft`. |
| `draft` | text | Optional. A draft of yours from `agents.improve`, to compare with the version that it would change. |
| `tasks` | list of text | Optional. Runs whose tasks they do again. The agent's latest ones, if left out. |
| `most` | number | Optional. How many of the latest tasks, up to 100. 20 if left out. |
| `dollars` | number | Optional. The most that one version may spend on one task. What the agent may spend, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | Empty if it is about a workflow. |
| `workflow` | text | Optional. The workflow, if it is about one. |
| `first` | number | The versions that are compared. |
| `second` | number |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `tasks` | list of {past, first, second, judged} |  |
| `proposed` | {text, about, goes_by, applied} | Optional. The second version was only proposed. |

```sh
plumbline agents compare $TRIAGE 2 --draft k3f9a   # refused
COMPARISON=$(plumbline agents compare $TRIAGE 1 --second 2 --most 10 --only id)
```

## Compare versions of a workflow

Has two versions of a workflow do again what it did for past events, to compare how they went, what they cost and how long they took. Its agents only rehearse, its commands run without secrets, and every other step only says what it would do. It costs what the models and machines cost, for each version and run.

| Through | Call |
|---|---|
| MCP | `agents_compare_workflow` |
| Command line | `plumbline agents compare-workflow` |
| API | `POST /api/v1/ORGANIZATION/agents.compare_workflow` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `first` | number | The versions to compare. |
| `second` | number | Optional. Leave it out if you give `draft`. |
| `draft` | text | Optional. A draft of yours from `agents.improve_workflow`, to compare with the version that it would change. |
| `runs` | list of text | Optional. Runs to do again. The workflow's latest ones, if left out. |
| `most` | number | Optional. How many of the latest runs, up to 100. 20 if left out. |
| `dollars` | number | Optional. The most that one version may spend on one run. What the workflow may spend, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | Empty if it is about a workflow. |
| `workflow` | text | Optional. The workflow, if it is about one. |
| `first` | number | The versions that are compared. |
| `second` | number |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `tasks` | list of {past, first, second, judged} |  |
| `proposed` | {text, about, goes_by, applied} | Optional. The second version was only proposed. |

```sh
plumbline agents compare-workflow $FLOW 1 --second 2   # refused
```

## Comparison of two versions

How two versions of an agent or a workflow did on the same past tasks: how each task went, what it cost and how long it took. It says how many tasks count, and names a better version only if there were enough.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_comparison` |
| Command line | `plumbline agents comparison` |
| API | `POST /api/v1/ORGANIZATION/agents.comparison` |

It takes:

| Field | Value | |
|---|---|---|
| `comparison` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | Empty if it is about a workflow. |
| `workflow` | text | Optional. The workflow, if it is about one. |
| `first` | number |  |
| `second` | number |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `counted` | number | How many tasks both versions finished. Only these count. |
| `open` | number | Tasks that are still being done. |
| `hidden` | number | Tasks left out because you cannot read all that was read for them. |
| `totals` | list of {done, partly, failed, cost, time} |  |
| `outcome` | {first, second, same, verdict} | By how each went, as the agent says or as a person judged it. |
| `cost` | {first, second, same, verdict} | Only tasks that neither version failed. |
| `time` | {first, second, same, verdict} |  |
| `tasks` | list of {past, task, first, second, judged} |  |
| `proposed` | {text, about, goes_by, applied} | Optional. What the second version would be, if it was only proposed. Absent if you cannot read all that it goes by. |
| `can_apply` | yes or no | Whether you could put it in force now. |

```sh
plumbline agents comparison $COMPARISON
```

## Comparisons of an agent

Which versions of an agent were compared with each other, the latest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_comparisons` |
| Command line | `plumbline agents comparisons` |
| API | `POST /api/v1/ORGANIZATION/agents.comparisons` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Its identifier. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, first, second, tasks, by, at} | The latest first. |

```sh
plumbline agents comparisons $TRIAGE
```

## Correct what an agent remembers

Changes one thing that an agent remembers. It works by your words from its next task on.

| Through | Call |
|---|---|
| MCP | `agents_correct_memory` |
| Command line | `plumbline agents correct-memory` |
| API | `POST /api/v1/ORGANIZATION/agents.correct_memory` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `memory` | text |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text |  |
| `text` | text |  |
| `sources` | list of {place, left} |  |
| `untrusted` | yes or no | Written after reading something from outside that nobody had accepted. |
| `accepted` | {member, at} | Optional. |
| `run` | text | The run it was learned in. |
| `corrected_by` | {member, client, run} | Optional. The person who last changed what it says, if one did. |
| `at` | number |  |
| `seq` | number |  |

```sh
plumbline agents correct-memory $TRIAGE k3f9a "Payments are in the repository shop"   # refused
```

## Write from a description

Has a model write a workflow or an agent from what you want in your own words, or change one you have. It takes a moment: read it with agents.get_draft. Nothing is saved until you save the text.

| Through | Call |
|---|---|
| MCP | `agents_draft` |
| Command line | `plumbline agents draft` |
| API | `POST /api/v1/ORGANIZATION/agents.draft` |

It takes:

| Field | Value | |
|---|---|---|
| `what` | workflow\|agent |  |
| `wish` | text | What it should do, or what should change, in your words. |
| `text` | text | Optional. The text to change. Leave out for something new. |
| `place` | text | Optional. Where a workflow belongs, such as `team:core`. Not for an agent. |
| `model` | text | Optional. The model that writes it, such as `claude-opus-5-6`. The organization's first one if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `state` | writing\|ready\|unclear\|failed |  |
| `text` | text | What it wrote, once it is ready. It is not saved. |
| `said` | text | What the model says about it, or why there is no text. |
| `model` | text | The model that writes it. |
| `cost` | number | What it cost so far, in millionths of a dollar. |
| `improves` | {agent, workflow, version, runs} | Optional. Which agent it improves, and the runs that went wrong. |

```sh
DRAFT=$(plumbline agents draft agent "Answer questions about our refund rules" --only id)
```

## End these tasks

Ends tasks that used up what they may, or that get nowhere. What the agents did stays, and their tickets are free for others.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_end_tasks` |
| Command line | `plumbline agents end-tasks` |
| API | `POST /api/v1/ORGANIZATION/agents.end_tasks` |

It takes:

| Field | Value | |
|---|---|---|
| `runs` | list of text | The runs, as `agents.at_limit` or `agents.circling` shows them. |

It answers:

| Field | Value | |
|---|---|---|
| `runs` | list of text |  |

```sh
plumbline agents end-tasks '["RUN"]'   # refused
```

## Flow of work

All work of all workflows at once: what is waiting, running, blocked on a person and done, with how much ended, what failed and what it cost.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_flow` |
| Command line | `plumbline agents flow` |
| API | `POST /api/v1/ORGANIZATION/agents.flow` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Only this team or repository. Everything you can see if left out. |
| `days` | number | Optional. How many days back to count what was done, up to 90. 7 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `lanes` | list of {workflow, name, agent, place, place_name, items, ended, usual_time} |  |
| `days` | list of {until, ended} | Oldest first. |
| `stops` | list of {place, by, at} | Emergency stops in force. |
| `cut` | yes or no | There was more than could be counted, so the numbers are too low. |

```sh
plumbline agents flow --days 14
```

## Make an agent forget

Removes one thing that an agent remembers, or everything that you can see of it. It cannot be brought back.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `agents_forget` |
| Command line | `plumbline agents forget` |
| API | `POST /api/v1/ORGANIZATION/agents.forget` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `memory` | text | Optional. One entry. Everything you can see of its memory, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `removed` | number |  |

```sh
plumbline agents forget $TRIAGE
```

## Agent

One agent: how it should work, its model, what it may use and where, its limits, and who answers for it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_get` |
| Command line | `plumbline agents get` |
| API | `POST /api/v1/ORGANIZATION/agents.get` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number | Optional. An earlier version. The one it works by now if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | {id, name, kind, role, sponsor, created_by, changed_by, account, active} |  |
| `agent` | {id, version, definition} | Optional. Absent for an agent that works outside Plumbline. |
| `text` | text | Optional. Its text. Absent if it names places you cannot see. |
| `paused` | yes or no |  |
| `holds` | list of {agent, cause, why, by, at, by_person, until} | Everything that holds it itself. It goes on when all of it is over. |
| `used_up` | {until} | Optional. Something it had to do did not fit in what it may cost, so its work waits. |
| `no_model` | text | Optional. Why it cannot think now, such as that no connected provider has its model. Absent if it can. |
| `can_pause` | yes or no | You can pause it and let it go on. |
| `tree` | {by, held_by, agents, workflows, can_take_over, beyond_you} | Which agents added or changed it, and what it added or changed itself. |
| `can_change` | yes or no |  |
| `at` | number | Pass as `expect` for `member:` and its identifier when changing it. |

```sh
plumbline agents get $TRIAGE --only holds
plumbline agents get $TRIAGE --only tree
plumbline agents get $TRIAGE --version 1
```

## Read a draft

What became of a workflow or an agent that you had written from a description.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_get_draft` |
| Command line | `plumbline agents get-draft` |
| API | `POST /api/v1/ORGANIZATION/agents.get_draft` |

It takes:

| Field | Value | |
|---|---|---|
| `draft` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `state` | writing\|ready\|unclear\|failed |  |
| `text` | text | What it wrote, once it is ready. It is not saved. |
| `said` | text | What the model says about it, or why there is no text. |
| `model` | text | The model that writes it. |
| `cost` | number | What it cost so far, in millionths of a dollar. |
| `improves` | {agent, workflow, version, runs} | Optional. Which agent it improves, and the runs that went wrong. |

```sh
plumbline agents get-draft k3f9a   # refused
plumbline agents get-draft $DRAFT
```

## Give the access

Gives agents exactly the access that they asked for, until you take it back. Work that waits for it goes on by itself. You need to answer for the agent, or manage the organization, and manage the place.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_give_access` |
| Command line | `plumbline agents give-access` |
| API | `POST /api/v1/ORGANIZATION/agents.give_access` |

It takes:

| Field | Value | |
|---|---|---|
| `asks` | list of text | The identifiers, as `agents.access_asked` shows them. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of text | The agents that this was about. |

```sh
plumbline agents give-access '["ID"]'   # refused
```

## Give more

Lets agents go on with tasks that used up what they may: money, requests to their model, or time. Each goes on where it stopped, and only this task gets more. The budgets of the agent, team and organization still hold.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_give_more` |
| Command line | `plumbline agents give-more` |
| API | `POST /api/v1/ORGANIZATION/agents.give_more` |

It takes:

| Field | Value | |
|---|---|---|
| `runs` | list of text | The runs, as `agents.at_limit` shows them. |
| `dollars` | number | Optional. How much more each may cost. As much as it had in the beginning if left out. Leave it out for tasks that need more requests or time, and each gets as much of that as it had in the beginning. |

It answers:

| Field | Value | |
|---|---|---|
| `runs` | list of text |  |

```sh
plumbline agents give-more '["RUN"]' --dollars 2   # refused
```

## Hand its machine back

Closes the terminal on an agent's machine. The agent is told that you were there, and goes on.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_hand_back` |
| Command line | `plumbline agents hand-back` |
| API | `POST /api/v1/ORGANIZATION/agents.hand_back` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |

```sh
plumbline agents hand-back $RUN 0   # refused
```

## Propose an improvement

Has a model read what went wrong in the latest tasks of an agent and propose a change to its text. Read it with agents.get_draft. Nothing changes: give the draft to agents.compare to have it do past tasks beside the version in force, and a person can then put it in force.

| Through | Call |
|---|---|
| MCP | `agents_improve` |
| Command line | `plumbline agents improve` |
| API | `POST /api/v1/ORGANIZATION/agents.improve` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Its identifier or its name. |
| `model` | text | Optional. The model that writes the proposal. The organization's first one if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `state` | writing\|ready\|unclear\|failed |  |
| `text` | text | What it wrote, once it is ready. It is not saved. |
| `said` | text | What the model says about it, or why there is no text. |
| `model` | text | The model that writes it. |
| `cost` | number | What it cost so far, in millionths of a dollar. |
| `improves` | {agent, workflow, version, runs} | Optional. Which agent it improves, and the runs that went wrong. |

```sh
plumbline agents improve $TRIAGE   # refused
```

## Propose an improvement to a workflow

Has a model read what went wrong in the latest runs of a workflow and propose a change to its text. Read it with agents.get_draft. Nothing changes: give the draft to agents.compare_workflow to have it do past runs again beside the version in force, and a person decides then.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_improve_workflow` |
| Command line | `plumbline agents improve-workflow` |
| API | `POST /api/v1/ORGANIZATION/agents.improve_workflow` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `model` | text | Optional. The model that writes the proposal. The organization's first one if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `state` | writing\|ready\|unclear\|failed |  |
| `text` | text | What it wrote, once it is ready. It is not saved. |
| `said` | text | What the model says about it, or why there is no text. |
| `model` | text | The model that writes it. |
| `cost` | number | What it cost so far, in millionths of a dollar. |
| `improves` | {agent, workflow, version, runs} | Optional. Which agent it improves, and the runs that went wrong. |

```sh
plumbline agents improve-workflow $FLOW   # refused
```

## Judge a task

Says which version did a task better, after reading what both did. That counts instead of how the agents say it went.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_judge` |
| Command line | `plumbline agents judge` |
| API | `POST /api/v1/ORGANIZATION/agents.judge` |

It takes:

| Field | Value | |
|---|---|---|
| `comparison` | text |  |
| `task` | text | The run that did the task in the past. |
| `better` | first\|second\|same | Optional. Which did it better. Leave it out to go by what the agents say again. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | Empty if it is about a workflow. |
| `workflow` | text | Optional. The workflow, if it is about one. |
| `first` | number | The versions that are compared. |
| `second` | number |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `tasks` | list of {past, first, second, judged} |  |
| `proposed` | {text, about, goes_by, applied} | Optional. The second version was only proposed. |

```sh
plumbline agents judge $COMPARISON $RUN --better second   # refused
```

## Lift emergency stop

Lets agents work again. Runs that were paused stay paused unless you choose to continue them all.

| Through | Call |
|---|---|
| MCP | `agents_lift_stop` |
| Command line | `plumbline agents lift-stop` |
| API | `POST /api/v1/ORGANIZATION/agents.lift_stop` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `resume` | yes or no | Optional. Continue every run the stop paused. |

It answers:

| Field | Value | |
|---|---|---|
| `runs` | list of text | Runs that were paused by it and have not ended. |

```sh
plumbline agents lift-stop team:core --resume
```

## Agents

The agents of the organization: what each is for, the model it thinks with, and who answers for it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_list` |
| Command line | `plumbline agents list` |
| API | `POST /api/v1/ORGANIZATION/agents.list` |

It takes:

| Field | Value | |
|---|---|---|
| `able` | text | Optional. Only agents that Plumbline runs and that may use this operation, such as `tickets.claim`. |
| `place` | text | Optional. Where they have to be able to change things. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {member, about, model, outside, paused} |  |
| `can_think` | yes or no | Whether any model provider is connected. Without one, agents that Plumbline runs cannot work. |

```sh
plumbline agents list
```

## What an agent remembers

What an agent keeps from one task to the next, and where each thing came from. You see what came only from places that you can read.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_memory` |
| Command line | `plumbline agents memory` |
| API | `POST /api/v1/ORGANIZATION/agents.memory` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `search` | text | Optional. Only entries with these words. |
| `after` | number | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, agent, text, sources, untrusted, accepted, run, corrected_by, at, seq, held_back, from, can_change} | Latest first. |
| `next` | number | Optional. Give this as `after` for more. |

```sh
plumbline agents memory $TRIAGE
```

## Pause agent

Stops one agent until a person lets it go on. It starts nothing new and can do nothing here, its runs wait with their machines held still for up to two hours, and so do the agents and workflows that it added. If it works in a program of its own, that program does not stop.

| Through | Call |
|---|---|
| MCP | `agents_pause` |
| Command line | `plumbline agents pause` |
| API | `POST /api/v1/ORGANIZATION/agents.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `why` | text | For whoever wonders why it does nothing. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `paused` | yes or no |  |
| `holds` | list of {agent, cause, why, by, at, by_person, until} | Everything that holds it itself. It goes on when all of it is over. |

```sh
plumbline agents pause $TRIAGE --why "It renames tickets that are fine."
```

## Quality of work

What became of the changes that a workflow or an agent made: how many were merged, taken back, sent back by a reviewer or abandoned, about how much time people spent on them, and what a merged change cost. Only work in places you can read is counted.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_quality` |
| Command line | `plumbline agents quality` |
| API | `POST /api/v1/ORGANIZATION/agents.quality` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text | Optional. Either a workflow, or an agent. |
| `agent` | text | Optional. |
| `weeks` | number | Optional. How far to look back, up to 52. 12 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `total` | {runs, cost, open, merged, reverted, abandoned, sent_back, human} |  |
| `cost_of_merged` | number | Optional. What everything cost for each change that was merged and stayed, in millionths of a dollar. Absent if there is none. |
| `weeks` | list of {until, quality} | Oldest first. Work counts in the week in which it began. |
| `versions` | list of {version, quality} | Latest first. |
| `changes` | list of {subject, place, run, workflow, version, agent, agent_version, became, sent_back, human, seen, at} | The latest changes. |
| `cut` | yes or no | There was more than could be counted. |

```sh
plumbline agents quality --workflow $FLOW
plumbline agents quality --agent $TRIAGE
```

## Ready-made workflows

Workflows that you can add as they are, with the agents that work in them. Once added, they are yours to change.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_ready_made` |
| Command line | `plumbline agents ready-made` |
| API | `POST /api/v1/ORGANIZATION/agents.ready_made` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, about, group, asks, starts, agents} |  |

```sh
plumbline agents ready-made
```

## Refuse the access

Refuses agents the access that they asked for. They are told, go on without it, and cannot ask for the same again. You can still give it later.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_refuse_access` |
| Command line | `plumbline agents refuse-access` |
| API | `POST /api/v1/ORGANIZATION/agents.refuse_access` |

It takes:

| Field | Value | |
|---|---|---|
| `asks` | list of text | The identifiers, as `agents.access_asked` shows them. |
| `why` | text | Optional. Why, or what to do instead. The agents are told. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of text | The agents that this was about. |

```sh
plumbline agents refuse-access '["ID"]' --why "People order paper"   # refused
```

## Let agent go on

Ends every pause of this agent that someone set by hand. If something else holds it, such as nobody answering for it or an agent that added it, it stays paused, and the answer says so.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_resume` |
| Command line | `plumbline agents resume` |
| API | `POST /api/v1/ORGANIZATION/agents.resume` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `paused` | yes or no |  |
| `holds` | list of {agent, cause, why, by, at, by_person, until} | Everything that holds it itself. It goes on when all of it is over. |

```sh
plumbline agents resume $TRIAGE   # refused
```

## Save agent

Creates an agent from its text or its form, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there.

| Through | Call |
|---|---|
| MCP | `agents_save` |
| Command line | `plumbline agents save` |
| API | `POST /api/v1/ORGANIZATION/agents.save` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. To change an agent there is. A new one if left out. |
| `text` | text | Optional. The agent as text. |
| `definition` | {name, about, model, fallback, effort, tools, may, memory, helpers, hands, machine, program, limits, instructions} | Optional. The agent as data. If `text` is given too, that is changed to say this, and what else is written there stays. |
| `sponsor` | {member}\|{team} | Optional. Who answers for a new agent. You, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | {id, version, definition} |  |
| `waits_for` | list of text | Places the agent asks for and cannot reach yet, because you do not manage them. Someone who does can give it access. |

```sh
plumbline agents save --agent $TRIAGE --text - < triage.toml
TRIAGE=$(plumbline agents save --text - --only agent.id < triage.toml)
CHECKER=$(plumbline agents save --text - --only agent.id < checker.toml)
```

## Change an agent's limit

Changes the most a working agent may cost in this step. The budgets of its run, workflow, team and organization still hold.

| Through | Call |
|---|---|
| MCP | `agents_set_limit` |
| Command line | `plumbline agents set-limit` |
| API | `POST /api/v1/ORGANIZATION/agents.set_limit` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `dollars` | number | The most this step may cost in all, what it cost already included. |

```sh
plumbline agents set-limit $RUN 0 1   # refused
```

## Stop all agents

Stops all agent activity in a place at once. Every agent run there pauses, nothing is cleaned up, and no new one starts until it is lifted. Machines are taken away with everything on them that was not pushed. To look for a moment and go on after that, use fleet.steer with a pause.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `agents_stop_all` |
| Command line | `plumbline agents stop-all` |
| API | `POST /api/v1/ORGANIZATION/agents.stop_all` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org`, a team or a repository. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `by` | {member, client, run} |  |
| `at` | number |  |

```sh
plumbline agents stop-all team:core
```

## Take over its machine

Opens a terminal on the machine that an agent works on now, with its files and its network. The agent waits until you hand it back. Its access is not there, and no secrets are. What is typed and shown is kept in the log of its step.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_take_machine` |
| Command line | `plumbline agents take-machine` |
| API | `POST /api/v1/ORGANIZATION/agents.take_machine` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `minutes` | number | Optional. How long you want it, in minutes. 30 if left out, and 240 at most. |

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
plumbline agents take-machine $RUN 0 --minutes 30   # refused
```

## Take over agent

Accepts an agent as it stands. The agents that added or changed it do not count any more, so it no longer pauses with them or spends from their budgets. From then on it can do at most what you can do now.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `agents_take_over` |
| Command line | `plumbline agents take-over` |
| API | `POST /api/v1/ORGANIZATION/agents.take_over` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number | Optional. The version that you read, for an agent that Plumbline runs. If it was changed since, nothing happens. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
plumbline agents take-over $TRIAGE --version 2   # refused
```

## Tell a working agent

Sends a message to an agent while it works. It reads it before it goes on thinking, and treats it as part of its task.

| Through | Call |
|---|---|
| MCP | `agents_tell` |
| Command line | `plumbline agents tell` |
| API | `POST /api/v1/ORGANIZATION/agents.tell` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `text` | text |  |

```sh
plumbline agents tell $RUN 0 "Only look at open tickets."   # refused
plumbline agents tell RUN 0 "Use the green table, not the blue one."   # refused, as no such run is there
```

## Tell several working agents

Sends the same message to several agents while they work. Each reads it before it goes on thinking, and treats it as part of its task. If one of them cannot be told, none is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `agents_tell_these` |
| Command line | `plumbline agents tell-these` |
| API | `POST /api/v1/ORGANIZATION/agents.tell_these` |

It takes:

| Field | Value | |
|---|---|---|
| `runs` | list of text | The runs in which they work. |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `runs` | list of text |  |

```sh
plumbline agents tell-these '["RUN"]' "The number is in the ticket for the cellar"   # refused
```

## Record of an agent

Everything an agent was told, said, did and got back in a step of a run, in order. It can be searched.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_transcript` |
| Command line | `plumbline agents transcript` |
| API | `POST /api/v1/ORGANIZATION/agents.transcript` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |
| `from` | number | Optional. Begin at this line, counted from 0. |
| `search` | text | Optional. Only lines with this text in them, in upper or lower case. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, at, item, number, time, part} |  |
| `next` | number | Optional. Where to go on, if there is more. |

```sh
plumbline agents transcript $RUN 0 --search tickets
plumbline agents transcript $RUN 0
```

## Versions of an agent

Every version of an agent, newest first, with who saved it and when.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_versions` |
| Command line | `plumbline agents versions` |
| API | `POST /api/v1/ORGANIZATION/agents.versions` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number | Optional. An earlier version. The one it works by now if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {number, by, at} |  |

```sh
plumbline agents versions $TRIAGE
```

## Agent at work

How far an agent is with its step of a run: its plan, what it does now, and what it cost so far.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_work` |
| Command line | `plumbline agents work` |
| API | `POST /api/v1/ORGANIZATION/agents.work` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | The step's position in its workflow, from 0. |
| `item` | number | Optional. For a step with `each`, which item, from 1. |

It answers:

| Field | Value | |
|---|---|---|
| `work` | {agent, agent_version, model, program, phase, plan, guidance, helpers, now, cost, limit, used, requests, entries, started_at, ended_at, can_steer, has_machine, still, taken, screen, outcome, unread, heard} | Optional. Absent if the agent has not begun. |

```sh
plumbline agents work $RUN 0
```

## Comparisons of a workflow

Which versions of a workflow were compared with each other, the latest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `agents_workflow_comparisons` |
| Command line | `plumbline agents workflow-comparisons` |
| API | `POST /api/v1/ORGANIZATION/agents.workflow_comparisons` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, first, second, tasks, by, at} | The latest first. |

```sh
plumbline agents workflow-comparisons $FLOW
```
