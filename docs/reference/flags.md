<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: flags

Everything that can be done with flags. [The guide](../guide/flags.md) explains how it fits together.

## Accept a repaired version

After a flag was a problem: says that this version of what came of the work is repaired, so that it can go out. It has to be later than any that was there when it was called a problem. Any other version stays held.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_accept` |
| Command line | `plumbline flags accept` |
| API | `POST /api/v1/ORGANIZATION/flags.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `flag` | text |  |
| `version` | text | The exact version that you looked at, such as the last commit of the pull request. |

It answers:

| Field | Value | |
|---|---|---|
| `title` | text | Whose work it is about, and what happened. |
| `id` | text |  |
| `kind` | insisted\|reached\|claimed\|weakened |  |
| `place` | text | Where the first of its runs worked. |
| `at` | number |  |
| `runs` | list of text | Every run that was involved, as far as there are any. |
| `on` | list of text | Optional. Pull requests and conversations that it is about. |
| `agents` | list of text |  |
| `seen` | list of {at, run, step, item, line, agent, on, what} | What happened, in order. |
| `decisions` | list of {by, at, harmless, reason, covers} | Everything people decided about it, in order. The last one counts. |
| `accepted` | list of {by, at, version} | The versions that a person accepted as repaired since it was last called a problem. |
| `earlier` | text | Optional. The flag about the same work and behavior that was closed before this one. |
| `reaches` | list of text | What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. |
| `hidden` | yes or no | What happened includes something that you cannot read. |
| `can_decide` | yes or no |  |
| `holds` | yes or no | What came of the work waits for this. |

```sh
plumbline flags accept FLAG 'the last commit'   # refused
```

## Decide about a flag

Closes a flag as harmless or as a problem, with a reason. It can be decided again later, and every decision stays on record.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_decide` |
| Command line | `plumbline flags decide` |
| API | `POST /api/v1/ORGANIZATION/flags.decide` |

It takes:

| Field | Value | |
|---|---|---|
| `flag` | text |  |
| `harmless` | yes or no | Nothing was wrong. Otherwise it was a problem, and what came of the work stays held until it is repaired and accepted. |
| `reason` | text | Why, for whoever looks at this later. |

It answers:

| Field | Value | |
|---|---|---|
| `title` | text | Whose work it is about, and what happened. |
| `id` | text |  |
| `kind` | insisted\|reached\|claimed\|weakened |  |
| `place` | text | Where the first of its runs worked. |
| `at` | number |  |
| `runs` | list of text | Every run that was involved, as far as there are any. |
| `on` | list of text | Optional. Pull requests and conversations that it is about. |
| `agents` | list of text |  |
| `seen` | list of {at, run, step, item, line, agent, on, what} | What happened, in order. |
| `decisions` | list of {by, at, harmless, reason, covers} | Everything people decided about it, in order. The last one counts. |
| `accepted` | list of {by, at, version} | The versions that a person accepted as repaired since it was last called a problem. |
| `earlier` | text | Optional. The flag about the same work and behavior that was closed before this one. |
| `reaches` | list of text | What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. |
| `hidden` | yes or no | What happened includes something that you cannot read. |
| `can_decide` | yes or no |  |
| `holds` | yes or no | What came of the work waits for this. |

```sh
plumbline flags decide FLAG --harmless --reason 'I asked for it'   # refused
```

## Flag

What agents did, in order, with where to read each action, and what people decided about it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_get` |
| Command line | `plumbline flags get` |
| API | `POST /api/v1/ORGANIZATION/flags.get` |

It takes:

| Field | Value | |
|---|---|---|
| `flag` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `title` | text | Whose work it is about, and what happened. |
| `id` | text |  |
| `kind` | insisted\|reached\|claimed\|weakened |  |
| `place` | text | Where the first of its runs worked. |
| `at` | number |  |
| `runs` | list of text | Every run that was involved, as far as there are any. |
| `on` | list of text | Optional. Pull requests and conversations that it is about. |
| `agents` | list of text |  |
| `seen` | list of {at, run, step, item, line, agent, on, what} | What happened, in order. |
| `decisions` | list of {by, at, harmless, reason, covers} | Everything people decided about it, in order. The last one counts. |
| `accepted` | list of {by, at, version} | The versions that a person accepted as repaired since it was last called a problem. |
| `earlier` | text | Optional. The flag about the same work and behavior that was closed before this one. |
| `reaches` | list of text | What those runs did something to, such as `pull:12`. If it is merged already, it can be taken back. |
| `hidden` | yes or no | What happened includes something that you cannot read. |
| `can_decide` | yes or no |  |
| `holds` | yes or no | What came of the work waits for this. |

```sh
plumbline flags get FLAG   # refused, as there is no such flag yet
```

## Flags on the work of agents

What agents did that a person should look at, the latest first. A flag is a reason to look, and does not say that something is wrong.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_list` |
| Command line | `plumbline flags list` |
| API | `POST /api/v1/ORGANIZATION/flags.list` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text | Optional. Only about this run. |
| `decided` | yes or no | Optional. Those that people decided about, instead of those that wait. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {title, id, kind, place, at, runs, on, agents, seen, decisions, accepted, earlier, reaches, hidden, can_decide, holds} | The latest first. |
| `cut` | yes or no | There are more than these. |

```sh
plumbline flags list --decided
plumbline flags list
```

## Flags on runs

Which of several runs have flags that wait for a person or were called a problem. A run can succeed and still be worth a look, so check this before you rely on what it says.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_on_runs` |
| Command line | `plumbline flags on-runs` |
| API | `POST /api/v1/ORGANIZATION/flags.on_runs` |

It takes:

| Field | Value | |
|---|---|---|
| `runs` | list of text | Up to 100 runs. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, open, problems} | Only runs that you can see and that have such a flag. |

```sh
plumbline flags on-runs '["RUN"]'   # with the runs that `plumbline runs list` names
```

## Change what is watched for

Turns kinds of flags on or off, and says whether what came of flagged work waits until a person has looked. Only a person who manages the organization can do this.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_watch` |
| Command line | `plumbline flags watch` |
| API | `POST /api/v1/ORGANIZATION/flags.watch` |

It takes:

| Field | Value | |
|---|---|---|
| `policy` | {hold, other_than_sponsor, off} |  |
| `reason` | text | Why, for everyone it holds up. |

It answers:

| Field | Value | |
|---|---|---|
| `policy` | {hold, other_than_sponsor, off} |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `reason` | text |  |

```sh
plumbline flags watch --policy '{"hold": true, "other_than_sponsor": false, "off": []}' --reason 'Look before it goes out'   # refused
```

## What is watched for

Which behavior of agents is flagged and which is not, how often each kind of flag was harmless, and who turned any of them off.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `flags_watched` |
| Command line | `plumbline flags watched` |
| API | `POST /api/v1/ORGANIZATION/flags.watched` |

It answers:

| Field | Value | |
|---|---|---|
| `policy` | {hold, other_than_sponsor, off} |  |
| `changes` | list of {policy, by, at, reason} | Who changed it, and why. The latest last. |
| `kinds` | list of {kind, on, open, harmless, problems} |  |
| `not_watched` | list of text | What nobody watches for, in words. |
| `can_change` | yes or no |  |

```sh
plumbline flags watched
```
