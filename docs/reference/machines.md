<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: machines

Everything that can be done with machines. [The guide](../guide/machines.md) explains how it fits together.

## Attach machine

Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.

| Through | Call |
|---|---|
| MCP | `machines_add` |
| Command line | `plumbline machines add` |
| API | `POST /api/v1/ORGANIZATION/machines.add` |

It takes:

| Field | Value | |
|---|---|---|
| `group` | text | Optional. The group that steps ask for with `machines`. Empty if left out, for steps that do not ask. |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random key of at least 32 bytes. Plumbline never sees the key itself. |
| `name` | text |  |
| `place` | text | `org` to work for everyone, or a team or repository to work only for that. |

It answers:

| Field | Value | |
|---|---|---|
| `added_at` | number |  |
| `added_by` | text |  |
| `group` | text | The group that steps can ask for with `machines`. |
| `id` | text |  |
| `name` | text |  |
| `place` | text | It does work only for this team or repository, or for all if this is `org`. |
| `seen_at` | number | When it last took, reported or asked for work. |

```sh
OLD=$(plumbline machines add org "Old machine" $HASH --only id)
MACHINE=$(plumbline machines add org "Build machine" $HASH --only id)
```

## Find cache

For the runner program: the cache to start a step from, and whether it is exactly the one asked for.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `machines_cache` |
| Command line | `plumbline machines cache` |
| API | `POST /api/v1/ORGANIZATION/machines.cache` |

It takes:

| Field | Value | |
|---|---|---|
| `attempt` | {at, attempt, item, run} |  |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |
| `name` | text |  |
| `wanted` | text | The key of the cache it would like. `key` is the machine's own. |

It answers:

| Field | Value | |
|---|---|---|
| `exact` | yes or no | Not made again if so. |
| `file` | text | Optional. To download with the machine's key. |

```sh
plumbline machines cache $MACHINE $KEY "$ATTEMPT" objects 5f2c
```

## Finish step

For the runner program: says how a step went. Only the current holder's answer counts.

| Through | Call |
|---|---|
| MCP | `machines_finish` |
| Command line | `plumbline machines finish` |
| API | `POST /api/v1/ORGANIZATION/machines.finish` |

It takes:

| Field | Value | |
|---|---|---|
| `attempt` | {at, attempt, item, run} |  |
| `by_command` | yes or no | Optional. It failed because the command said so, after it ran to its end. |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |
| `note` | text | Optional. Why it failed, in a sentence. |
| `ok` | yes or no |  |
| `output` | JSON | Optional. Read by later steps as `steps.id.output`. At most 64 KB. |

It answers:

| Field | Value | |
|---|---|---|
| `counted` | yes or no | False if the step was no longer this machine's to finish. |

```sh
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
```

## Machines

The machines attached to a place, whether each is answering, and what it is doing.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `machines_list` |
| Command line | `plumbline machines list` |
| API | `POST /api/v1/ORGANIZATION/machines.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `place` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {answering, doing, machine} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline machines list org
```

## Detach machine

Detaches a machine. What it was doing is given to another.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `machines_remove` |
| Command line | `plumbline machines remove` |
| API | `POST /api/v1/ORGANIZATION/machines.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |

```sh
plumbline machines remove $OLD
```

## Still working

For the runner program: keeps its hold on a step, and learns whether to go on.

| Through | Call |
|---|---|
| MCP | `machines_renew` |
| Command line | `plumbline machines renew` |
| API | `POST /api/v1/ORGANIZATION/machines.renew` |

It takes:

| Field | Value | |
|---|---|---|
| `attempt` | {at, attempt, item, run} |  |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `go_on` | yes or no | If not, stop at once. The run was stopped or paused, or the step was given to another. |
| `hold_until` | number |  |

```sh
plumbline machines renew $MACHINE $KEY "$ATTEMPT"
```

## Write to the log

For the runner program: adds to the log of a step it holds, in whole lines.

| Through | Call |
|---|---|
| MCP | `machines_say` |
| Command line | `plumbline machines say` |
| API | `POST /api/v1/ORGANIZATION/machines.say` |

It takes:

| Field | Value | |
|---|---|---|
| `attempt` | {at, attempt, item, run} |  |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |
| `part` | number | How many parts came before this one. A part that is already there is not added again. |
| `text` | text | Ends with a line break, unless it is the last. At most 512 KB. |

It answers:

| Field | Value | |
|---|---|---|
| `parts` | number | How many parts there are now. |

```sh
plumbline machines say $MACHINE $KEY "$ATTEMPT" 0 "Compiling"
```

## Secrets for a step

For the runner program: the values of the secrets of a step it holds. They are never kept in an answer to a command.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `machines_secrets` |
| Command line | `plumbline machines secrets` |
| API | `POST /api/v1/ORGANIZATION/machines.secrets` |

It takes:

| Field | Value | |
|---|---|---|
| `attempt` | {at, attempt, item, run} |  |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `values` | JSON |  |

```sh
plumbline machines secrets $MACHINE $KEY "$ATTEMPT"
```

## Take work

For the runner program: takes the next step, held for a minute at a time.

| Through | Call |
|---|---|
| MCP | `machines_take` |
| Command line | `plumbline machines take` |
| API | `POST /api/v1/ORGANIZATION/machines.take` |

It takes:

| Field | Value | |
|---|---|---|
| `doing` | list of {at, attempt, item, run} | Optional. What it is already doing. A step it holds and does not list here is given to it again, because the answer that gave it was lost. |
| `key` | text | The key its hash was given for. |
| `machine` | text |  |
| `token_hash` | text | Optional. SHA-256, in lower-case hexadecimal, of a new random token. With it the step can fetch code and use Plumbline as its run, until it ends. |

It answers:

| Field | Value | |
|---|---|---|
| `work` | {agent, attempt, cache, cases, command, contents, env, hold_until, image, keep, kind, name, reach, secrets, services, size, split, take, until, workflow} | Optional. |

```sh
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
```

## Is there work

For the runner program: whether there is work this machine could take.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `machines_waiting` |
| Command line | `plumbline machines waiting` |
| API | `POST /api/v1/ORGANIZATION/machines.waiting` |

It takes:

| Field | Value | |
|---|---|---|
| `key` | text | The key its hash was given for. |
| `machine` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `work` | yes or no |  |

```sh
plumbline machines waiting $MACHINE $KEY
```
