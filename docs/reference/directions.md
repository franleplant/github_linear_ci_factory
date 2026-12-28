<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: directions

Everything that can be done with directions. [The guide](../guide/directions.md) explains how it fits together.

## Agree to a change of direction

Makes it happen, for everything that you may change yourself. The rest waits for someone who may. Agents at work are told, and go on, stop or start over as agreed. Refused if anything is not as you were shown, and says what.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `directions_agree` |
| Command line | `plumbline directions agree` |
| API | `POST /api/v1/ORGANIZATION/directions.agree` |

It takes:

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `seen` | {direction, goal, tickets} | What you were shown, as `directions.get` gave it. |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | {id, project, kind, goal, why, state, by, at, seq, edited, new, made, goal_done, new_done, begun, origin} |  |
| `project` | text | What the project is called, and what its goal is now. |
| `goal_now` | text |  |
| `tickets` | list of {ticket, description, criteria, fate, work, new_title, new_description, new_criteria, is_default, runs, pulls, spent, may_change, done, now_on} |  |
| `hidden` | number | Other tickets it is about, which the reader cannot see and which are not private. |
| `can_edit` | yes or no | The reader can alter what is to happen. |
| `may_change_goal` | yes or no | The reader may change the goal itself. |
| `may_create` | yes or no | The reader may create the new tickets. |
| `yours` | number | How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. |
| `others` | number | How many would wait for someone else. |
| `seen` | {direction, goal, tickets} | Send this back to agree to exactly what is here. |
| `untrusted` | yes or no | Its words came from outside, and nobody here has accepted them. |

```sh
plumbline directions agree $CHANGE "$SEEN"   # refused
```

## Alter a change of direction

Changes what would happen before anyone agrees: the goal, the reason, what becomes of each ticket and of the work on it, and which tickets are created.

| Through | Call |
|---|---|
| MCP | `directions_alter` |
| Command line | `plumbline directions alter` |
| API | `POST /api/v1/ORGANIZATION/directions.alter` |

It takes:

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `goal` | text | Optional. |
| `why` | text | Optional. |
| `tickets` | list of {ticket, fate, work, title, description, criteria} | Optional. What happens to these tickets. The others stay as they are here. |
| `new` | list of {name, title, description, type, priority, assignee, labels, estimate, start, due, project, milestone, cycle, repositories, needs, fields, criteria, proof, team, backlog, blocked_by, parent} | Optional. All of the tickets to create. |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | {id, project, kind, goal, why, state, by, at, seq, edited, new, made, goal_done, new_done, begun, origin} |  |
| `project` | text | What the project is called, and what its goal is now. |
| `goal_now` | text |  |
| `tickets` | list of {ticket, description, criteria, fate, work, new_title, new_description, new_criteria, is_default, runs, pulls, spent, may_change, done, now_on} |  |
| `hidden` | number | Other tickets it is about, which the reader cannot see and which are not private. |
| `can_edit` | yes or no | The reader can alter what is to happen. |
| `may_change_goal` | yes or no | The reader may change the goal itself. |
| `may_create` | yes or no | The reader may create the new tickets. |
| `yours` | number | How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. |
| `others` | number | How many would wait for someone else. |
| `seen` | {direction, goal, tickets} | Send this back to agree to exactly what is here. |
| `untrusted` | yes or no | Its words came from outside, and nobody here has accepted them. |

```sh
plumbline directions alter $CHANGE --tickets "[{\"ticket\": \"$DOLLAR\", \"fate\": \"cancel\"}]" --new '[{"title": "Accept Swedish krona"}]'
```

## Drop a change of direction

Gives up what has not happened yet. What someone agreed to before stays as it is.

| Through | Call |
|---|---|
| MCP | `directions_drop` |
| Command line | `plumbline directions drop` |
| API | `POST /api/v1/ORGANIZATION/directions.drop` |

It takes:

| Field | Value | |
|---|---|---|
| `direction` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `project` | text |  |
| `kind` | new_goal\|stop\|go_on |  |
| `goal` | text | What the goal becomes. Empty unless it becomes another. |
| `why` | text | In the words of whoever wants it. Those who work on it are told. |
| `state` | agreed\|dropped\|open\|partly |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `seq` | number |  |
| `edited` | number | The log position at which someone last altered what is to happen. |
| `new` | list of {name, title, description, type, priority, assignee, labels, estimate, start, due, project, milestone, cycle, repositories, needs, fields, criteria, proof, team, backlog, blocked_by, parent} | Tickets to create. |
| `made` | list of text | The tickets that were created. |
| `goal_done` | {by, at} | Optional. |
| `new_done` | {by, at} | Optional. |
| `begun` | number | Optional. The log position at which someone first agreed. Tickets from after that are not part of it. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline directions drop $CHANGE
```

## Change of direction

What a change of direction does to each ticket, with who holds it, the runs and pull requests about it, and what was spent on each. Says what you may do yourself and what waits for someone else.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `directions_get` |
| Command line | `plumbline directions get` |
| API | `POST /api/v1/ORGANIZATION/directions.get` |

It takes:

| Field | Value | |
|---|---|---|
| `direction` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | {id, project, kind, goal, why, state, by, at, seq, edited, new, made, goal_done, new_done, begun, origin} |  |
| `project` | text | What the project is called, and what its goal is now. |
| `goal_now` | text |  |
| `tickets` | list of {ticket, description, criteria, fate, work, new_title, new_description, new_criteria, is_default, runs, pulls, spent, may_change, done, now_on} |  |
| `hidden` | number | Other tickets it is about, which the reader cannot see and which are not private. |
| `can_edit` | yes or no | The reader can alter what is to happen. |
| `may_change_goal` | yes or no | The reader may change the goal itself. |
| `may_create` | yes or no | The reader may create the new tickets. |
| `yours` | number | How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. |
| `others` | number | How many would wait for someone else. |
| `seen` | {direction, goal, tickets} | Send this back to agree to exactly what is here. |
| `untrusted` | yes or no | Its words came from outside, and nobody here has accepted them. |

```sh
SEEN=$(plumbline directions get $CHANGE --only seen)
plumbline directions get $CHANGE
```

## Say which changes you read

Says that you read what changed, from `directions.mine`, so that people see whom it reached. Answers with what is left. With MCP this happens by itself.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `directions_heard` |
| Command line | `plumbline directions heard` |
| API | `POST /api/v1/ORGANIZATION/directions.heard` |

It takes:

| Field | Value | |
|---|---|---|
| `directions` | list of text | Those of `directions.mine` that you read. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {direction, ticket, fate, work, say, at} |  |

```sh
plumbline directions heard $CHANGE
```

## Changes of direction

What was wanted of a project over time: each version of its goal, who changed it and why, and the changes of direction that wait for someone to agree.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `directions_list` |
| Command line | `plumbline directions list` |
| API | `POST /api/v1/ORGANIZATION/directions.list` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `open` | list of {direction, project, goal_now, tickets, hidden, can_edit, may_change_goal, may_create, yours, others, seen, untrusted} | Those that wait for someone to agree, the latest first. |
| `goals` | list of {project, seq, goal, by, at, why, direction, origin} | What the goal was over time, the latest first, with who changed it and why. |
| `earlier` | list of {id, project, kind, goal, why, state, by, at, seq, edited, new, made, goal_done, new_done, begun, origin} | Changes of direction that are over, the latest first. |

```sh
plumbline directions list $PROJECT
```

## What changed for your tickets

What a change of direction within a week means for tickets that you held, and that you have not said you read. Empty for people. With MCP it comes with the next answer by itself.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `directions_mine` |
| Command line | `plumbline directions mine` |
| API | `POST /api/v1/ORGANIZATION/directions.mine` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {direction, ticket, fate, work, say, at} |  |

```sh
plumbline directions mine
```

## Change direction

Says that a project's goal should become another, that work on it should stop, or that it should be taken up again. Shows what that means for each ticket, run and pull request. Nothing changes until a person agrees with `directions.agree`.

| Through | Call |
|---|---|
| MCP | `directions_propose` |
| Command line | `plumbline directions propose` |
| API | `POST /api/v1/ORGANIZATION/directions.propose` |

It takes:

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `kind` | new_goal\|stop\|go_on |  |
| `goal` | text | Optional. What the goal becomes, for the kind `new_goal`. |
| `why` | text | Why, in your own words. Everyone who works on it is told. |
| `tickets` | list of {ticket, fate, work, title, description, criteria} | Optional. What happens to tickets, where that is not what would happen anyway. |
| `new` | list of {name, title, description, type, priority, assignee, labels, estimate, start, due, project, milestone, cycle, repositories, needs, fields, criteria, proof, team, backlog, blocked_by, parent} | Optional. Tickets to create for it. |

It answers:

| Field | Value | |
|---|---|---|
| `direction` | {id, project, kind, goal, why, state, by, at, seq, edited, new, made, goal_done, new_done, begun, origin} |  |
| `project` | text | What the project is called, and what its goal is now. |
| `goal_now` | text |  |
| `tickets` | list of {ticket, description, criteria, fate, work, new_title, new_description, new_criteria, is_default, runs, pulls, spent, may_change, done, now_on} |  |
| `hidden` | number | Other tickets it is about, which the reader cannot see and which are not private. |
| `can_edit` | yes or no | The reader can alter what is to happen. |
| `may_change_goal` | yes or no | The reader may change the goal itself. |
| `may_create` | yes or no | The reader may create the new tickets. |
| `yours` | number | How many parts would happen if the reader agreed now. The goal and the new tickets count as one each. |
| `others` | number | How many would wait for someone else. |
| `seen` | {direction, goal, tickets} | Send this back to agree to exactly what is here. |
| `untrusted` | yes or no | Its words came from outside, and nobody here has accepted them. |

```sh
CHANGE=$(plumbline directions propose $PROJECT new_goal "We only sell in Europe" --goal "People in Europe can pay by card" --only direction.id)
```
