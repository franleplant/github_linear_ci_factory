<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: spotchecks

Everything that can be done with spotchecks. [The guide](../guide/spotchecks.md) explains how it fits together.

## Spot check

One piece of work that no person had looked at: whether it was picked, how that can be verified, and what whoever looked thinks of it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `spotchecks_get` |
| Command line | `plumbline spotchecks get` |
| API | `POST /api/v1/ORGANIZATION/spotchecks.get` |

It takes:

| Field | Value | |
|---|---|---|
| `subject` | text | What was picked, such as `pull:12`. |
| `version` | text | Optional. Which end of it, if it ended more than once. The latest if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `subject` | text | Such as `pull:12` or `ticket:k3f9`. |
| `version` | text | Which end of it, such as the commit that was merged. |
| `place` | text |  |
| `risk` | low\|medium\|high |  |
| `agents` | list of text | The agents that did it. |
| `at` | number |  |
| `share` | number | The share that was picked for this risk then, in percent. |
| `draw` | number | From 0 to 9,999. It was picked if that is below 100 times the share. |
| `picked` | yes or no |  |
| `key` | text | Proof of the draw: which key of the server signed `text`, and the signature. The draw is the first four bytes of its SHA-256, as a number, modulo 10,000. |
| `signature` | text |  |
| `text` | text |  |
| `asked` | text | Optional. The person who was asked to look, if there is someone. |
| `seen` | {by, at, accept, why, took_part} | Optional. |
| `may` | yes or no | You may say what you think of it. |
| `took_part` | yes or no | You worked on it or answer for an agent that did. You may only because nobody else can look. |

```sh
plumbline spotchecks get pull:12   # refused, as no such work was counted yet
```

## Spot checks

Work that ended without a person having looked at it and was picked for one, and how those who looked found it, out of how much. Only work in places you can read.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `spotchecks_list` |
| Command line | `plumbline spotchecks list` |
| API | `POST /api/v1/ORGANIZATION/spotchecks.list` |

It takes:

| Field | Value | |
|---|---|---|
| `which` | done\|open | Optional. |
| `agent` | text | Optional. Only work of this agent. |
| `subject` | text | Optional. Only this piece of work, such as `pull:12`, whether someone has looked or not. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {subject, version, place, risk, agents, at, share, draw, picked, key, signature, text, asked, seen, may, took_part} | The latest first. |
| `counts` | {unseen, picked, looked, accepted, too_few, cut} |  |

```sh
plumbline spotchecks list --which done
plumbline spotchecks list
```

## Say what you think of it

Says whether you would have accepted work that was picked for a spot check, and why if not. It changes nothing about the work. To take it back, revert it. To have the agent do it differently, correct it for good.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `spotchecks_look` |
| Command line | `plumbline spotchecks look` |
| API | `POST /api/v1/ORGANIZATION/spotchecks.look` |

It takes:

| Field | Value | |
|---|---|---|
| `subject` | text |  |
| `version` | text | Which end of it you looked at. |
| `accept` | yes or no | Whether you would have accepted it. |
| `why` | text | Optional. Needed if you would not have. |

It answers:

| Field | Value | |
|---|---|---|
| `subject` | text | Such as `pull:12` or `ticket:k3f9`. |
| `version` | text | Which end of it, such as the commit that was merged. |
| `place` | text |  |
| `risk` | low\|medium\|high |  |
| `agents` | list of text | The agents that did it. |
| `at` | number |  |
| `share` | number | The share that was picked for this risk then, in percent. |
| `draw` | number | From 0 to 9,999. It was picked if that is below 100 times the share. |
| `picked` | yes or no |  |
| `key` | text | Proof of the draw: which key of the server signed `text`, and the signature. The draw is the first four bytes of its SHA-256, as a number, modulo 10,000. |
| `signature` | text |  |
| `text` | text |  |
| `asked` | text | Optional. The person who was asked to look, if there is someone. |
| `seen` | {by, at, accept, why, took_part} | Optional. |
| `may` | yes or no | You may say what you think of it. |
| `took_part` | yes or no | You worked on it or answer for an agent that did. You may only because nobody else can look. |

```sh
plumbline spotchecks look pull:12 VERSION true   # refused, as only a person may
```

## How much is checked

The share of the work that no person looked at which is picked for a person to look at afterwards, by place and risk.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `spotchecks_policies` |
| Command line | `plumbline spotchecks policies` |
| API | `POST /api/v1/ORGANIZATION/spotchecks.policies` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {place, shares, version, set_by, set_at} | A place without one goes by that of the organization. Without that, nothing is picked. |

```sh
plumbline spotchecks policies
```

## Set how much is checked

Has a share of the work that no person looked at picked at random, for a person to look at afterwards. Riskier work is picked at least as often. Give 0 to stop. Only a person can set it. Anyone else can propose it with `rules.propose`.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `spotchecks_set_policy` |
| Command line | `plumbline spotchecks set-policy` |
| API | `POST /api/v1/ORGANIZATION/spotchecks.set_policy` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org`, a team such as `team:shop`, or a repository such as `repo:k3f9`. |
| `shares` | {low, medium, high} |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `place` | text | The organization, a team or a repository. |
| `shares` | {low, medium, high} |  |
| `version` | number |  |
| `set_by` | {member, client, run} |  |
| `set_at` | number |  |

```sh
plumbline spotchecks set-policy org '{"low": 5, "medium": 20, "high": 100}' 'Nobody reads all of it.'   # refused, as only a person may
```
