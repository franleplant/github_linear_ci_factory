<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: approvals

Everything that can be done with approvals. [The guide](../guide/approvals.md) explains how it fits together.

## What new agents ask first

Which steps an agent takes only after a person approved exactly that, from the day it is added.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_for_new` |
| Command line | `plumbline approvals for-new` |
| API | `POST /api/v1/ORGANIZATION/approvals.for_new` |

It answers:

| Field | Value | |
|---|---|---|
| `operations` | list of text | Steps such as `step:publish`, and operations. Empty if a new agent asks nobody first. |
| `steps` | list of {name, title} | Kinds of steps that this can name. |
| `can_change` | yes or no | You can change this. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Who set it and why. |

```sh
plumbline approvals for-new
```

## One approval

What an agent or program wants to do, exactly, what would happen, which rule asks for an approval, and what a person said.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `approvals_get` |
| Command line | `plumbline approvals get` |
| API | `POST /api/v1/ORGANIZATION/approvals.get` |

It takes:

| Field | Value | |
|---|---|---|
| `approval` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | Where it would happen, or `org`. |
| `rules` | list of text | The rules that ask for it, as in `rules.get`. |
| `operation` | text |  |
| `input` | JSON | What the operation would be given. What may be a secret is replaced by dots. |
| `action` | text | Identifies the operation with all of its input. |
| `would` | list of {event, to, version} |  |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `state` | refused\|waiting\|approved\|used\|lapsed |  |
| `decision` | text | Optional. The question that people were asked. No other one counts as an answer. |
| `tells` | yes or no | Optional. It is about telling others what came from `place`, and not about a rule. Whoever can read that place can approve it. |
| `answer` | {by, at, comment} | Optional. Who answered, when and why. |
| `title` | text | The operation in words. |
| `happens` | list of text | What would happen, one for each entry of `would`, in words. |
| `hidden` | number | Entries of `would` that are left out, because you cannot read what they are about. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for it, and who can change them. |

```sh
plumbline approvals get k3f9   # refused
```

## Approvals

What agents and programs asked to be approved, those that wait first, then the latest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `approvals_list` |
| Command line | `plumbline approvals list` |
| API | `POST /api/v1/ORGANIZATION/approvals.list` |

It takes:

| Field | Value | |
|---|---|---|
| `waiting` | yes or no | Optional. Only those that nobody has answered yet. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, rules, operation, input, action, would, by, at, state, decision, tells, answer, title, happens, hidden, behind} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline approvals list --waiting
```

## What an agent asks first

Which steps an agent takes by itself, which it takes only after a person approved exactly that, and which it cannot take, with the rule behind each and how it went so far. `record.propose` says what that speaks for: only a person decides it, with `approvals.set_for_agent`.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_of_agent` |
| Command line | `plumbline approvals of-agent` |
| API | `POST /api/v1/ORGANIZATION/approvals.of_agent` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `steps` | list of {name, title, stand, events, own, asks_in, behind, record} |  |
| `others` | list of text | What its own rule names besides those steps, such as `tickets.update`. |
| `can_change` | yes or no | You can set what this agent asks first. |

```sh
plumbline approvals of-agent $SCOUT
plumbline approvals of-agent $CHECKER
```

## What all agents ask first

For every agent, which steps it takes by itself and which it takes only after a person approved exactly that. Steps that an agent cannot take are left out. `record` says how each went so far, and `record.propose` what that speaks for.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_of_agents` |
| Command line | `plumbline approvals of-agents` |
| API | `POST /api/v1/ORGANIZATION/approvals.of_agents` |

It answers:

| Field | Value | |
|---|---|---|
| `steps` | list of {name, title, events} |  |
| `agents` | list of {agent, steps, can_change} |  |

```sh
plumbline approvals of-agents
```

## Actions that need approval

Which actions of agents and programs a person has to approve first, for the organization and for each place you can see, and which actions can be named.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `approvals_policies` |
| Command line | `plumbline approvals policies` |
| API | `POST /api/v1/ORGANIZATION/approvals.policies` |

It answers:

| Field | Value | |
|---|---|---|
| `policies` | list of {place, operations, version} |  |
| `operations` | list of {name, title, destructive} | Operations that a rule can name. |
| `steps` | list of {name, title} | Kinds of steps that a rule can name instead. Each covers every way to take it. |

```sh
plumbline approvals policies
```

## Set what an agent asks first

Says which steps this one agent takes only after a person approved exactly that, wherever it works. Only a person who answers for the agent, or who manages the organization, can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_set_for_agent` |
| Command line | `plumbline approvals set-for-agent` |
| API | `POST /api/v1/ORGANIZATION/approvals.set_for_agent` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `operations` | list of text | All of them, such as `step:publish` or `tickets.update`. None ends the rule. |
| `reason` | text | Why, for whoever wonders later. The agent is told too. |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `operations` | list of text | Steps such as `step:publish`, and operations as in a rule for a place. |
| `version` | number | Goes up by one with each change. |
| `decided` | JSON | Optional. When someone last decided each step, one way or the other. Its record counts from there, so that nobody is asked again about what they just decided. |

```sh
plumbline approvals set-for-agent $SCOUT '["step:publish"]' "Shops update on the same day"   # refused
```

## Set which agents ask first

Says for one kind of step which agents take it only after a person approved exactly that, and which decide by themselves. What else each of them asks first stays. Only a person who answers for all of these agents, or who manages the organization, can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_set_for_agents` |
| Command line | `plumbline approvals set-for-agents` |
| API | `POST /api/v1/ORGANIZATION/approvals.set_for_agents` |

It takes:

| Field | Value | |
|---|---|---|
| `step` | text | The kind of step, such as `step:publish`, or an operation. |
| `ask` | list of text | Optional. These agents ask first from now on. |
| `alone` | list of text | Optional. These decide by themselves from now on, as far as no rule for a place has them ask. |
| `reason` | text | Why, for whoever wonders later. The agents are told too. |

It answers:

| Field | Value | |
|---|---|---|
| `changed` | list of text | The agents for which this changed something. |

```sh
plumbline approvals set-for-agents step:publish --ask "[\"$SCOUT\"]" "Shops update on the same day"   # refused
```

## Set what new agents ask first

Says which steps an agent takes only after a person approved exactly that, from the day it is added. Agents that are there already do not change. Whoever answers for a new agent can change it for that one. Only a person who manages the organization can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_set_for_new` |
| Command line | `plumbline approvals set-for-new` |
| API | `POST /api/v1/ORGANIZATION/approvals.set_for_new` |

It takes:

| Field | Value | |
|---|---|---|
| `operations` | list of text | All of them, such as `step:publish` or `tickets.update`. None lets new agents begin without asking. |
| `reason` | text | Why. It stands on the page of each agent that begins with this. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text | Always `org`. An organization has one. |
| `operations` | list of text | Steps such as `step:publish`, and operations as in a rule for a place. |
| `version` | number | Goes up by one with each change. |

```sh
plumbline approvals set-for-new '["step:publish"]' "We get to know an agent first"   # refused
```

## Set which actions need approval

Says which actions of agents and programs wait until a person has approved exactly that action. Only a person who manages the place can do this.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `approvals_set_policy` |
| Command line | `plumbline approvals set-policy` |
| API | `POST /api/v1/ORGANIZATION/approvals.set_policy` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org` for everywhere, or a place such as `repo:k3f9a`. |
| `operations` | list of text | All of them, such as `pulls.merge`, `chat.*` for a whole area, or `step:publish` for a kind of step. None ends the rule. |
| `reason` | text | Why, for whoever has to wait. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text | `org` for everywhere, or a place such as `repo:k3f9a`. |
| `operations` | list of text | Names such as `pulls.merge`, `chat.*` for a whole area, or `step:publish` for a kind of step. |
| `version` | number | Goes up by one with each change. |

```sh
plumbline approvals set-policy team:core '["pulls.merge", "code.delete"]' "A repository was deleted by mistake"   # refused
```
