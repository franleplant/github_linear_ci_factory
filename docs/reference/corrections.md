<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: corrections

Everything that can be done with corrections. [The guide](../guide/corrections.md) explains how it fits together.

## What you asked for before

Whether you asked for much the same in your reviews of other changes by agents, or when you opened tickets of theirs again, and whether a correction says it already. To say it once for all of them, use corrections.propose. It goes by the words, so it can miss some and be wrong.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_asked_before` |
| Command line | `plumbline corrections asked-before` |
| API | `POST /api/v1/ORGANIZATION/corrections.asked_before` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | The work that you asked to be changed, such as `pull:12`, or the ticket that you opened again. |

It answers:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. What you asked for here and elsewhere too, in the words you used here. |
| `before` | list of {about, agent, at} | Where else in the last 28 days, the latest first. |
| `said` | {correction, state, told, unheard} | Optional. |

```sh
plumbline corrections asked-before pull:12
```

## Change a correction

Gives a correction another text, also where it is kept and in what was put right because of it. In the guidance of a repository that is another pull request. Needs the right to change that place, or to have proposed it if nobody agreed yet.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `corrections_change` |
| Command line | `plumbline corrections change` |
| API | `POST /api/v1/ORGANIZATION/corrections.change` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections change CORRECTION 'Always round prices up to whole cents.'   # refused
```

## Finished before a correction

Tickets that agents finished and pull requests of theirs that merged in the 28 days before they heard a correction, and that name what it is about, so they may have the same fault. It goes by words: in the title, in what the agent said, and in the lines that a pull request added and that are still there. So it can miss some and be wrong. Have those that are wrong done again with corrections.redo.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_earlier` |
| Command line | `plumbline corrections earlier` |
| API | `POST /api/v1/ORGANIZATION/corrections.earlier` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, agent, at, said, line, cannot} | Those that name what the correction is about, the latest first. |
| `looked_at` | number | How many were looked through. The others name nothing of it, which does not mean that they are right. |
| `cut` | yes or no | There were more than were looked through or are shown. |
| `again` | list of {ticket, done} | Optional. Tickets in which agents do such work again since someone chose it, as far as you can see them. |

```sh
plumbline corrections earlier CORRECTION   # refused, as there is none yet
```

## Correction

One correction: its exact text, where it can be kept and which agents it would reach there, or where it is kept and which runs were given it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `corrections_get` |
| Command line | `plumbline corrections get` |
| API | `POST /api/v1/ORGANIZATION/corrections.get` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections get CORRECTION   # refused, as there is none yet
```

## Say which corrections you read

Says that you read these corrections of `corrections.mine`, so that people see whom they reached. With MCP this happens by itself.

| Through | Call |
|---|---|
| MCP | `corrections_heard` |
| Command line | `plumbline corrections heard` |
| API | `POST /api/v1/ORGANIZATION/corrections.heard` |

It takes:

| Field | Value | |
|---|---|---|
| `corrections` | list of text | Those of `corrections.mine` that you read. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {correction, text, over, told} | Where two contradict each other, the later one counts. |

```sh
plumbline corrections heard CORRECTION
```

## Keep a correction

Agrees to exactly this text and puts it where you say: what the agent remembers, its instructions, for every agent of a team or of the organization, or the guidance of a repository, which opens a pull request. Needs the right to change that place.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `corrections_keep` |
| Command line | `plumbline corrections keep` |
| API | `POST /api/v1/ORGANIZATION/corrections.keep` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |
| `at` | memory\|instructions\|{guidance}\|team\|everyone\|{rule} | One of its `choices`. |
| `team` | text | Optional. The team of that choice, if it is for one. |
| `text` | text | The text that you agree to. Refused if it says something else by now. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections keep CORRECTION '"memory"' 'Always round prices to whole cents.'   # refused
```

## Corrections

What people said that agents should do from now on: what is proposed, what is kept and where, and which runs were given it. Can be narrowed to an agent, to what was corrected, or to a run.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `corrections_list` |
| Command line | `plumbline corrections list` |
| API | `POST /api/v1/ORGANIZATION/corrections.list` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text | Optional. Only those of this agent. |
| `about` | text | Optional. Only those about this, such as `pull:12`. |
| `run` | text | Optional. Only those that this run began with. |
| `ended` | yes or no | Optional. Those that a person ended, instead of the others. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, agent, about, place, run, text, by, at, untrusted, again, guess, kept, ended, state, choices, before, against, given, runs, reach, helped, again_since} | The latest first. |
| `cut` | yes or no | There are more than these. |

```sh
plumbline corrections list
```

## What people told your teams' agents

What people said that every agent of your teams does from now on. A person who manages the team agreed to each, so it counts like your own instructions. Empty for people.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `corrections_mine` |
| Command line | `plumbline corrections mine` |
| API | `POST /api/v1/ORGANIZATION/corrections.mine` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {correction, text, over, told} | Where two contradict each other, the later one counts. |

```sh
plumbline corrections mine
```

## Correct an agent for good

Says what an agent should do from now on, because of something it did. Answers with where that can be kept and which agents it would reach there. Nothing changes until someone who may change that place agrees with corrections.keep.

| Through | Call |
|---|---|
| MCP | `corrections_propose` |
| Command line | `plumbline corrections propose` |
| API | `POST /api/v1/ORGANIZATION/corrections.propose` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | The work that you correct, such as `pull:12`, `run:k3f9` or `message:k3f9`, or odd behavior, such as `flag:k3f9` or `trouble:k3f9`. `agent:k3f9` is the agent itself, whatever it did. |
| `text` | text | What should hold from now on, exactly as the agent should read it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections propose pull:12 'Always round prices to whole cents.'   # refused, as no agent worked here yet
```

## Have it done again

Has the agents that did this work do it again, with the text of a correction as the reason. A finished ticket is opened again, and so is the ticket that a merged pull request was made for. For pull requests without one, each agent gets one new ticket in a repository. Answers with what is left of corrections.earlier. Needs write access to each ticket, or to a team of the agent.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_redo` |
| Command line | `plumbline corrections redo` |
| API | `POST /api/v1/ORGANIZATION/corrections.redo` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |
| `work` | list of text | Finished tickets and merged pull requests that have the fault, such as `ticket:k3f9` and `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, agent, at, said, line, cannot} | Those that name what the correction is about, the latest first. |
| `looked_at` | number | How many were looked through. The others name nothing of it, which does not mean that they are right. |
| `cut` | yes or no | There were more than were looked through or are shown. |
| `again` | list of {ticket, done} | Optional. Tickets in which agents do such work again since someone chose it, as far as you can see them. |

```sh
plumbline corrections redo CORRECTION '["ticket:k3f9", "pull:12"]'   # refused, as there is none yet
```

## Retire a correction

Ends a correction, with a reason, and takes it out where it is kept. In the guidance of a repository that is a pull request. Also declines one that nobody agreed to yet. It stays on record.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `corrections_retire` |
| Command line | `plumbline corrections retire` |
| API | `POST /api/v1/ORGANIZATION/corrections.retire` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |
| `why` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections retire CORRECTION 'The till does it now.'   # refused
```

## What rests on the same guess

Everything you can see that takes the same for granted: merged changes, open pull requests, tickets that agents hold, and what agents remember. Ask with the work and its guess before you say what is right, or with the correction to see what came of each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_same_belief` |
| Command line | `plumbline corrections same-belief` |
| API | `POST /api/v1/ORGANIZATION/corrections.same_belief` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Optional. Where it was taken for granted, such as `pull:12`. Leave it out if you give a correction. |
| `guess` | text | Optional. What was taken for granted there, word for word. |
| `correction` | text | Optional. Instead of both: a correction that says what is right. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, who, stage, said, also_said, shows, cannot, came, ticket} | What you asked about first. For a correction, what was put right already has `came`. |
| `unseen` | yes or no | More rests on it, and you cannot see what. |
| `cut` | yes or no | Not everything was looked through. |
| `choices` | list of {at, team, reaches, may} | Where the correction can be kept for all that begins later. Empty if you asked with a correction. |

```sh
plumbline corrections same-belief --about pull:12 --guess 'Prices are whole pesos.'   # refused, as there is none yet
```

## Say what is right, everywhere

Says once what holds instead of something that agents took for granted. Of what you choose, merged changes are repaired by the agents that made them, open pull requests go back to their authors, tickets that agents hold ask for it, and agents remember it instead. It can be kept for all that begins later. Needs write access to each.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_set_right` |
| Command line | `plumbline corrections set-right` |
| API | `POST /api/v1/ORGANIZATION/corrections.set_right` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Optional. Where it was taken for granted, such as `pull:12`. Leave it out if you give a correction. |
| `guess` | text | Optional. What was taken for granted there, word for word. |
| `text` | text | Optional. What holds instead, as you would tell an agent. With a correction, the text that you read there: it is refused if that says something else by now. |
| `correction` | text | Optional. Instead of `about` and `guess`: a correction that says it already. Then more is put right because of it. |
| `work` | list of text | What to put right, as `corrections.same_belief` names it. |
| `keep` | memory\|instructions\|{guidance}\|team\|everyone\|{rule} | Optional. Where to keep it for all that begins later: one of the `choices`. If left out, it can be chosen afterwards. |
| `team` | text | Optional. The team of that choice, if it is for one. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9`, `message:k3f9` or `flag:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `guess` | text | Optional. What the agent had taken for granted and is wrong, in its words, if that is what was corrected. |
| `kept` | {at, team, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, team, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |
| `reach` | {told, waiting} | Optional. If it is kept for a team or for everyone. |
| `helped` | {before, since} | Optional. If Plumbline watches for what was corrected, such as odd behavior, or people asked for it in reviews or when they opened a ticket again. |
| `again_since` | number | How often people had to say much the same again since. |

```sh
plumbline corrections set-right '["pull:12", "ticket:k3f9"]' --about pull:12 --guess 'Prices are whole pesos.' --text 'Prices have cents.'   # refused
```
