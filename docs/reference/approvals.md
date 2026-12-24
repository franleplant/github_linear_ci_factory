<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: approvals

Everything that can be done with approvals. [The guide](../guide/approvals.md) explains how it fits together.

## One approval

What an agent or program wants to do, exactly, what would happen, which rule asks for an approval, and what a person said.

Changes nothing.

Not settled yet: it can still change without notice.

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

Not settled yet: it can still change without notice.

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

## Actions that need approval

Which actions of agents and programs a person has to approve first, for the organization and for each place you can see, and which actions can be named.

Changes nothing.

Not settled yet: it can still change without notice.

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

```sh
plumbline approvals policies
```

## Set which actions need approval

Says which actions of agents and programs wait until a person has approved exactly that action. Only a person who manages the place can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `approvals_set_policy` |
| Command line | `plumbline approvals set-policy` |
| API | `POST /api/v1/ORGANIZATION/approvals.set_policy` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org` for everywhere, or a place such as `repo:k3f9a`. |
| `operations` | list of text | All of them, such as `pulls.merge`, or `chat.*` for a whole area. None ends the rule. |
| `reason` | text | Why, for whoever has to wait. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text | `org` for everywhere, or a place such as `repo:k3f9a`. |
| `operations` | list of text | Names such as `pulls.merge`, or `chat.*` for a whole area. |
| `version` | number | Goes up by one with each change. |

```sh
plumbline approvals set-policy team:core '["pulls.merge", "code.delete"]' "A repository was deleted by mistake"   # refused
```
