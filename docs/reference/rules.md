<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: rules

Everything that can be done with rules. [The guide](../guide/rules.md) explains how it fits together.

## Agree to a proposed rule

Makes a proposed rule count from now on, exactly as you read it. Refused if its text changed since, or the rule that it changes did.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_agree` |
| Command line | `plumbline rules agree` |
| API | `POST /api/v1/ORGANIZATION/rules.agree` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `version` | number | The version of the text that you read. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its kind, and which one, such as `branch_rule:k3f9a`. |
| `place` | text |  |
| `steps` | list of {version, reason, proposed_by, agreed_by, at, removed} | Every version, the one in force last. |
| `reads` | {title, says, address} |  |
| `to_confirm` | yes or no | Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. |
| `can_change` | yes or no |  |
| `questions` | list of {id, rule, place, text, by, at, answer} | What was asked about it, the latest last. |
| `stopped` | list of {rule, about, by, times, at, place} | Whom it stopped from what, as far as you may see that, the latest first. |

```sh
plumbline rules agree $PROPOSAL 2   # refused
```

## Change a proposed rule

Changes the text of a proposal that is open. Whoever looks at it has to look again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_amend` |
| Command line | `plumbline rules amend` |
| API | `POST /api/v1/ORGANIZATION/rules.amend` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `input` | JSON | All of what the operation takes, as it should be now. |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `version` | number | Goes up by one with each change to the text. |
| `op` | text | The operation that sets it, and what it takes. |
| `input` | JSON |  |
| `reason` | text |  |
| `rule` | text | Optional. The rule that it changes, and the version of it that the text was written for. |
| `written_for` | number | Optional. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `state` | open\|declined\|agreed\|carried_out\|dropped |  |
| `closed` | {by, at, reason} | Optional. Who closed it, and what they said. |
| `reads` | {title, says, address} | How it would read. |
| `now` | {title, says, address} | Optional. How the rule that it changes reads now. |
| `out_of_date` | yes or no | The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. |
| `can_agree` | yes or no |  |

```sh
plumbline rules amend $PROPOSAL '{"repo": "web", "rule": {"pattern": "main", "approvals": 2}}' "Two mistakes got in last week, both after one approval"
```

## Answer a question about a rule

Answers someone who asked about a rule. To change the rule, do that where it is set.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_answer` |
| Command line | `plumbline rules answer` |
| API | `POST /api/v1/ORGANIZATION/rules.answer` |

It takes:

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `question` | text |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its kind, and which one, such as `branch_rule:k3f9a`. |
| `place` | text |  |
| `steps` | list of {version, reason, proposed_by, agreed_by, at, removed} | Every version, the one in force last. |
| `reads` | {title, says, address} |  |
| `to_confirm` | yes or no | Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. |
| `can_change` | yes or no |  |
| `questions` | list of {id, rule, place, text, by, at, answer} | What was asked about it, the latest last. |
| `stopped` | list of {rule, about, by, times, at, place} | Whom it stopped from what, as far as you may see that, the latest first. |

```sh
plumbline rules answer $RULE $ASKED "Yes, because the examples in it are run."
```

## Confirm a rule

Says that a rule should stay as it is, and that you stand behind it from now on. For rules whose person is gone, and those that were brought in without a reason.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_confirm` |
| Command line | `plumbline rules confirm` |
| API | `POST /api/v1/ORGANIZATION/rules.confirm` |

It takes:

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `reason` | text | Optional. Why it is there. The reason it had, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its kind, and which one, such as `branch_rule:k3f9a`. |
| `place` | text |  |
| `steps` | list of {version, reason, proposed_by, agreed_by, at, removed} | Every version, the one in force last. |
| `reads` | {title, says, address} |  |
| `to_confirm` | yes or no | Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. |
| `can_change` | yes or no |  |
| `questions` | list of {id, rule, place, text, by, at, answer} | What was asked about it, the latest last. |
| `stopped` | list of {rule, about, by, times, at, place} | Whom it stopped from what, as far as you may see that, the latest first. |

```sh
plumbline rules confirm $RULE   # refused
```

## Decline a proposed rule

Closes a proposal without making it a rule, with a reason. Whoever proposed it can take it back in the same way.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_decline` |
| Command line | `plumbline rules decline` |
| API | `POST /api/v1/ORGANIZATION/rules.decline` |

It takes:

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `reason` | text | Why not, for whoever proposed it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `version` | number | Goes up by one with each change to the text. |
| `op` | text | The operation that sets it, and what it takes. |
| `input` | JSON |  |
| `reason` | text |  |
| `rule` | text | Optional. The rule that it changes, and the version of it that the text was written for. |
| `written_for` | number | Optional. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `state` | open\|declined\|agreed\|carried_out\|dropped |  |
| `closed` | {by, at, reason} | Optional. Who closed it, and what they said. |
| `reads` | {title, says, address} | How it would read. |
| `now` | {title, says, address} | Optional. How the rule that it changes reads now. |
| `out_of_date` | yes or no | The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. |
| `can_agree` | yes or no |  |

```sh
plumbline rules decline $OTHER "We decided to wait"
```

## One rule

A rule or a proposed rule: what it says, why, who proposed it, which person agreed, and what was asked about it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_get` |
| Command line | `plumbline rules get` |
| API | `POST /api/v1/ORGANIZATION/rules.get` |

It takes:

| Field | Value | |
|---|---|---|
| `rule` | text | Such as `branch_rule:k3f9a`, or the identifier of a proposal. |

It answers:

| Field | Value | |
|---|---|---|
| `rule` | {id, place, steps, reads, to_confirm, can_change, questions, stopped} | Optional. |
| `proposal` | {id, place, version, op, input, reason, rule, written_for, by, at, state, closed, reads, now, out_of_date, can_agree} | Optional. |

```sh
plumbline rules get $RULE
```

## Rules

The rules that people set for organizations, teams and repositories, each in plain words with its reason, who proposed it and which person agreed. Also the rules that are proposed and bind nobody yet, and those that come with Plumbline.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_list` |
| Command line | `plumbline rules list` |
| API | `POST /api/v1/ORGANIZATION/rules.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Only those that count here, such as `repo:k3f9a`. All that you can see, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `proposed` | list of {id, place, version, op, input, reason, rule, written_for, by, at, state, closed, reads, now, out_of_date, can_agree} | Rules that are proposed and bind nobody yet, the latest first. |
| `rules` | list of {id, place, steps, reads, to_confirm, can_change, questions, stopped} | Rules in force, those that need someone to confirm them first. |
| `built_in` | list of {says, reason} | Rules that come with Plumbline and hold everywhere. They are not set by anyone, and cannot be changed. |

```sh
RULE=$(plumbline rules list --only rules.0.id)
plumbline rules list
```

## Propose a rule

Proposes a new rule, or a change to one, stricter or looser. It binds nobody until a person who may set that rule agrees to exactly this text. Until then the rule in force stays as it is.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_propose` |
| Command line | `plumbline rules propose` |
| API | `POST /api/v1/ORGANIZATION/rules.propose` |

It takes:

| Field | Value | |
|---|---|---|
| `op` | text | The operation that sets or ends such a rule, such as `code.set_rule`. |
| `input` | JSON | What that operation takes. The reason is given beside it. |
| `reason` | text | What the rule is for, in words that whoever it stops can understand. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `version` | number | Goes up by one with each change to the text. |
| `op` | text | The operation that sets it, and what it takes. |
| `input` | JSON |  |
| `reason` | text |  |
| `rule` | text | Optional. The rule that it changes, and the version of it that the text was written for. |
| `written_for` | number | Optional. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `state` | open\|declined\|agreed\|carried_out\|dropped |  |
| `closed` | {by, at, reason} | Optional. Who closed it, and what they said. |
| `reads` | {title, says, address} | How it would read. |
| `now` | {title, says, address} | Optional. How the rule that it changes reads now. |
| `out_of_date` | yes or no | The rule it changes is not the one it was written for any more, so nobody can agree to it before its text is brought up to date. |
| `can_agree` | yes or no |  |

```sh
OTHER=$(plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "signed": true}}' "To be sure who wrote what" --only id)
PROPOSAL=$(plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "approvals": 1}}' "Two mistakes got in last week" --only id)
plumbline rules propose approvals.set_policy '{"place": "team:core", "operations": ["tickets.*"]}' "Tickets were closed by mistake"
```

## Question a rule

Asks whoever can change a rule about it. The rule stays in force meanwhile.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `rules_question` |
| Command line | `plumbline rules question` |
| API | `POST /api/v1/ORGANIZATION/rules.question` |

It takes:

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `text` | text | What you do not understand about it, or why you think that it is wrong. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its kind, and which one, such as `branch_rule:k3f9a`. |
| `place` | text |  |
| `steps` | list of {version, reason, proposed_by, agreed_by, at, removed} | Every version, the one in force last. |
| `reads` | {title, says, address} |  |
| `to_confirm` | yes or no | Whoever can change it is asked to say why it is there, or to end it: it came without a reason, or the person who agreed to it is gone. |
| `can_change` | yes or no |  |
| `questions` | list of {id, rule, place, text, by, at, answer} | What was asked about it, the latest last. |
| `stopped` | list of {rule, about, by, times, at, place} | Whom it stopped from what, as far as you may see that, the latest first. |

```sh
ASKED=$(plumbline rules question $RULE "Does this hold for documentation too?" --only questions.0.id)
```
