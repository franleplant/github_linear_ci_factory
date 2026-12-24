<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: freedom

Everything that can be done with freedom. [The guide](../guide/freedom.md) explains how it fits together.

## Let it work alone again

Lets a policy hold for an agent again, after its results took it out or its model, instructions or tools changed. Counting starts anew. The policy itself stays as it is. Only a person who manages the place can do this.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `freedom_give` |
| Command line | `plumbline freedom give` |
| API | `POST /api/v1/ORGANIZATION/freedom.give` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `policy` | text | The policy, as `freedom.show` names it. |
| `place` | text | Where it holds, such as `repo:ID`. |
| `why` | text | For whoever wonders later. |

It answers:

| Field | Value | |
|---|---|---|
| `policy` | text |  |
| `agent` | text |  |
| `place` | text |  |
| `lost` | {at, by, why, over} | Optional. It fell outside, and nobody gave it back. |
| `given` | {at, by, why} | Optional. A person last put it, as it was then, inside. |
| `changed` | number | Optional. Since when its model, instructions or tools are others than those a person agreed to, if one has not looked since. |

```sh
plumbline freedom give AGENT POLICY PLACE 'The cause is gone.'   # refused, as only a person may
```

## What it may do alone

How an agent's work turned out, by place, kind and risk, next to what it may do without a person, and whether the record speaks for more or less. Counts changes that merged and tickets that it closed, in places you can read.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `freedom_show` |
| Command line | `plumbline freedom show` |
| API | `POST /api/v1/ORGANIZATION/freedom.show` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `rows` | list of {place, work, risk, now, earlier, says, alone, policies, propose, can_decide} |  |
| `eras` | list of {first, last, at} | What it was, the latest first. Empty if it works in a program of its own. Nobody here can know then when it changes. |
| `enough` | number | With fewer pieces of work than this, nothing speaks for more. |
| `cut` | yes or no | There is older work that is not counted. |

```sh
plumbline freedom show $CHECKER
```

## Have it work with a person

Takes an agent out of a policy that lets its work go on without a person. The policy goes on for the others. Only a person can put the agent back.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `freedom_take` |
| Command line | `plumbline freedom take` |
| API | `POST /api/v1/ORGANIZATION/freedom.take` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `policy` | text | The policy, as `freedom.show` names it. |
| `place` | text | Where it holds, such as `repo:ID`. |
| `why` | text | For whoever wonders later. |

It answers:

| Field | Value | |
|---|---|---|
| `policy` | text |  |
| `agent` | text |  |
| `place` | text |  |
| `lost` | {at, by, why, over} | Optional. It fell outside, and nobody gave it back. |
| `given` | {at, by, why} | Optional. A person last put it, as it was then, inside. |
| `changed` | number | Optional. Since when its model, instructions or tools are others than those a person agreed to, if one has not looked since. |

```sh
plumbline freedom take AGENT POLICY PLACE 'We want to look for a while.'   # refused until there is such a policy
```
