<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: corrections

Everything that can be done with corrections. [The guide](../guide/corrections.md) explains how it fits together.

## Change a correction

Gives a correction another text, also where it is kept. In the guidance of a repository that is another pull request. Needs the right to change that place, or to have proposed it if nobody agreed yet.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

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
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `kept` | {at, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |

```sh
plumbline corrections change CORRECTION 'Always round prices up to whole cents.'   # refused
```

## Correction

One correction: its exact text, where it can be kept and which agents it would reach there, or where it is kept and which runs were given it.

Changes nothing.

Not settled yet: it can still change without notice.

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
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `kept` | {at, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |

```sh
plumbline corrections get CORRECTION   # refused, as there is none yet
```

## Keep a correction

Agrees to exactly this text and puts it where you say: what the agent remembers, its instructions, or the guidance of a repository, which opens a pull request. Needs the right to change that place.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_keep` |
| Command line | `plumbline corrections keep` |
| API | `POST /api/v1/ORGANIZATION/corrections.keep` |

It takes:

| Field | Value | |
|---|---|---|
| `correction` | text |  |
| `at` | memory\|instructions\|{guidance}\|{rule} | One of its `choices`. |
| `text` | text | The text that you agree to. Refused if it says something else by now. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `kept` | {at, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |

```sh
plumbline corrections keep CORRECTION '"memory"' 'Always round prices to whole cents.'   # refused
```

## Corrections

What people said that agents should do from now on: what is proposed, what is kept and where, and which runs were given it. Can be narrowed to an agent, to what was corrected, or to a run.

Changes nothing.

Not settled yet: it can still change without notice.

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
| `items` | list of {id, agent, about, place, run, text, by, at, untrusted, again, kept, ended, state, choices, before, against, given, runs} | The latest first. |
| `cut` | yes or no | There are more than these. |

```sh
plumbline corrections list
```

## Correct an agent for good

Says what an agent should do from now on, because of something it did. Answers with where that can be kept and which agents it would reach there. Nothing changes until someone who may change that place agrees with corrections.keep.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `corrections_propose` |
| Command line | `plumbline corrections propose` |
| API | `POST /api/v1/ORGANIZATION/corrections.propose` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | The work that you correct, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `text` | text | What should hold from now on, exactly as the agent should read it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `agent` | text | The agent that was corrected. |
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `kept` | {at, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |

```sh
plumbline corrections propose pull:12 'Always round prices to whole cents.'   # refused, as no agent worked here yet
```

## Retire a correction

Ends a correction, with a reason, and takes it out where it is kept. In the guidance of a repository that is a pull request. Also declines one that nobody agreed to yet. It stays on record.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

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
| `about` | text | What it was corrected about, such as `pull:12`, `run:k3f9` or `message:k3f9`. |
| `place` | text | Where that is. Only those who can read it see the correction. |
| `run` | text | Optional. The run that was corrected, if it is known. |
| `text` | text | What should hold from now on, exactly as the agent will read it. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `untrusted` | yes or no | Whoever said it cannot change anything there, so it is only a proposal from outside. |
| `again` | text | Optional. An earlier correction that says much the same, and holds. |
| `kept` | {at, by, when, through} | Optional. |
| `ended` | {by, at, why} | Optional. |
| `state` | holds\|proposed\|waits\|gone\|retired |  |
| `choices` | list of {at, reaches, may} | Where it can be kept, the narrowest place first, and which agents it would reach there. |
| `before` | {correction, given} | Optional. Someone said much the same before, so that did not work. |
| `against` | list of text | Others that hold or are proposed for the same agent and seem to say the opposite. |
| `given` | number | How many runs began with it, and the latest of them that you can read. |
| `runs` | list of text |  |

```sh
plumbline corrections retire CORRECTION 'The till does it now.'   # refused
```
