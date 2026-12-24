<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: machines

Everything that can be done with machines. [The guide](../guide/machines.md) explains how it fits together.

## Attach machine

Attaches one of your own machines to run commands and agents. Then start the runner program on it with the same key.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_add` |
| Command line | `plumbline machines add` |
| API | `POST /api/v1/ORGANIZATION/machines.add` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | `org` to work for everyone, or a team or repository to work only for that. |
| `name` | text |  |
| `group` | text | Optional. The group that steps ask for with `machines`, such as `gpu`. Empty if left out. Steps can always ask for what the machine is, such as `linux-arm64`, without a group. |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random key of at least 32 bytes. Plumbline never sees the key itself. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | It does work only for this team or repository, or for all if this is `org`. |
| `name` | text |  |
| `group` | text | The group that steps can ask for with `machines`. |
| `is` | {system, processor, processors, memory, bare} | Optional. What it said about itself. Absent until its runner program was started once. |
| `added_by` | {member, client, run} |  |
| `added_at` | number |  |
| `seen_at` | number | When it last took, reported or asked for work. |

```sh
OLD=$(plumbline machines add org "Old machine" $HASH --only id)
plumbline machines add org "Render machine" $HASH --group gpu
MACHINE=$(plumbline machines add org "Build machine" $HASH --only id)
```

## Find cache

For the runner program: the cache to start a step from, and whether it is exactly the one asked for.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_cache` |
| Command line | `plumbline machines cache` |
| API | `POST /api/v1/ORGANIZATION/machines.cache` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `name` | text |  |
| `wanted` | text | The key of the cache it would like. `key` is the machine's own. |

It answers:

| Field | Value | |
|---|---|---|
| `file` | text | Optional. To download with the machine's key. |
| `exact` | yes or no | Not made again if so. |

```sh
plumbline machines cache $MACHINE $KEY "$ATTEMPT" objects 5f2c
```

## Next errand

For the runner program: what the agent of a step it holds wants done next.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_errand` |
| Command line | `plumbline machines errand` |
| API | `POST /api/v1/ORGANIZATION/machines.errand` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |

It answers:

| Field | Value | |
|---|---|---|
| `errand` | {number, what} | Optional. Nothing for now if absent. Ask again soon. |
| `done` | yes or no | The agent is done. Keep what the step keeps, and finish it. |
| `taken` | yes or no | Optional. A person took the machine over. Let them in until this is false. |

```sh
plumbline machines errand $MACHINE $KEY "$ATTEMPT"   # refused
```

## Errand done

For the runner program: what came of something an agent wanted done.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_errand_done` |
| Command line | `plumbline machines errand-done` |
| API | `POST /api/v1/ORGANIZATION/machines.errand_done` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `number` | number |  |
| `text` | text |  |
| `failed` | yes or no | Optional. |
| `picture` | {media, data} | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `counted` | yes or no | False if nobody waits for this answer any more. |

```sh
plumbline machines errand-done $MACHINE $KEY "$ATTEMPT" 0 "All tests passed"   # refused
```

## Finish step

For the runner program: says how a step went. Only the current holder's answer counts.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_finish` |
| Command line | `plumbline machines finish` |
| API | `POST /api/v1/ORGANIZATION/machines.finish` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `ok` | yes or no |  |
| `output` | JSON | Optional. Read by later steps as `steps.id.output`. At most 64 KB. |
| `note` | text | Optional. Why it failed, in a sentence. |
| `by_command` | yes or no | Optional. It failed because the command said so, after it ran to its end. |
| `images` | list of {name, digest} | Optional. The step's image and those of its services, as they were found. |

It answers:

| Field | Value | |
|---|---|---|
| `counted` | yes or no | False if the step was no longer this machine's to finish. |

```sh
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
plumbline machines finish $TESTS $KEY "$FAILING" false --note "A test failed."
```

## Whose line is this

For the server: whether this machine may hold lines open for visitors, and for which preview or terminal.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_line` |
| Command line | `plumbline machines line` |
| API | `POST /api/v1/ORGANIZATION/machines.line` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `state` | open\|closed\|starting\|stopping |  |
| `name` | text |  |
| `note` | text | In words, why it was closed. |
| `from` | text | The run and step it was made from. |
| `at` | number |  |
| `item` | number |  |
| `step` | text |  |
| `workflow` | text |  |
| `version` | number |  |
| `about` | text | What the run was about, such as `pull:k3f9`. A newer preview of the same takes its place. |
| `branch` | text | Optional. |
| `contents` | {repo, commit} | Optional. |
| `run` | text | The run that keeps it open. |
| `port` | number | Where the step serves, for a preview. |
| `opened_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_seq` | number | When it was last started. Of the same, the one that was started last stays. |
| `opened_at` | number | Optional. |
| `minutes` | number | How long it stays open, in minutes. |
| `until` | number | Optional. |
| `closed_at` | number | Optional. |
| `command_first` | yes or no | Optional. For a terminal: the step's command runs before anyone can type. |
| `each` | JSON | Optional. What the item of the step stood for. |
| `taken_from` | text | Optional. The agent at work whose machine this is. It waits until the person hands the machine back. |
| `attempt` | number | Optional. Which attempt of its step it is at. |
| `workbench` | {idle, keep, used_at, stopping, saved_at, kept_until, untrusted, secrets, left, reads_only} | Optional. |

```sh
plumbline machines line $MACHINE $KEY "$ATTEMPT"
```

## Machines

The machines attached to a place, whether each is answering, and what it is doing. Of every place you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_list` |
| Command line | `plumbline machines list` |
| API | `POST /api/v1/ORGANIZATION/machines.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {machine, answering, doing} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline machines list --place org
```

## Preview is ready

For the runner program: what it does can now be visited.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_ready` |
| Command line | `plumbline machines ready` |
| API | `POST /api/v1/ORGANIZATION/machines.ready` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |

```sh
plumbline machines ready $MACHINE $KEY "$ATTEMPT"
```

## Detach machine

Detaches a machine. What it was doing is given to another.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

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

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_renew` |
| Command line | `plumbline machines renew` |
| API | `POST /api/v1/ORGANIZATION/machines.renew` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `reaches` | text | Optional. An address outside that something in the step is about to be connected to. The machine says so before anything can come back from there, and does not connect it without an answer. |
| `used` | yes or no | Optional. Somebody typed in the workbench that it holds, or something was shown there, since the last time. |

It answers:

| Field | Value | |
|---|---|---|
| `go_on` | yes or no | If not, stop at once. The run was stopped or paused, or the step was given to another. |
| `hold_until` | number |  |
| `close` | yes or no | Optional. A workbench has to stop: send what is not pushed, and finish the step. |

```sh
plumbline machines renew $MACHINE $KEY "$ATTEMPT"
```

## Say what a machine is

For the runner program: that the machine is there, and what it is. Call it at the start, and every minute while there is no work.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_report` |
| Command line | `plumbline machines report` |
| API | `POST /api/v1/ORGANIZATION/machines.report` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `is` | {system, processor, processors, memory, bare} | Optional. Steps can then ask for it by its kind, such as `linux-arm64`, and it gets none that are too large for it. Left out, it keeps what it said before. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | It does work only for this team or repository, or for all if this is `org`. |
| `name` | text |  |
| `group` | text | The group that steps can ask for with `machines`. |
| `is` | {system, processor, processors, memory, bare} | Optional. What it said about itself. Absent until its runner program was started once. |
| `added_by` | {member, client, run} |  |
| `added_at` | number |  |
| `seen_at` | number | When it last took, reported or asked for work. |

```sh
plumbline machines report $MACHINE $KEY --is '{"system": "linux", "processor": "x86_64", "processors": 8, "memory": 16000}'
```

## Write to the log

For the runner program: adds to the log of a step it holds, in whole lines.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_say` |
| Command line | `plumbline machines say` |
| API | `POST /api/v1/ORGANIZATION/machines.say` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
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

For the runner program: the values of the secrets of a step it holds, and proofs of who it is. They are never kept in an answer to a command.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_secrets` |
| Command line | `plumbline machines secrets` |
| API | `POST /api/v1/ORGANIZATION/machines.secrets` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `renew` | yes or no | Optional. Only new proofs, for a step that is under way and was given the rest before. |

It answers:

| Field | Value | |
|---|---|---|
| `values` | JSON |  |
| `proofs` | JSON | Optional. Proofs of who the step is, by the environment variable that says in which file it finds each. Ask again every few minutes, because each lasts 10. |

```sh
plumbline machines secrets $MACHINE $KEY "$ATTEMPT"
```

## Take work

For the runner program: takes the next step, held for a minute at a time.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_take` |
| Command line | `plumbline machines take` |
| API | `POST /api/v1/ORGANIZATION/machines.take` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `doing` | list of {run, at, item, attempt} | Optional. What it is already doing. A step it holds and does not list here is given to it again, because the answer that gave it was lost. |
| `token_hash` | text | Optional. SHA-256, in lower-case hexadecimal, of a new random token. With it the step can fetch code and use Plumbline as its run, until it ends. |

It answers:

| Field | Value | |
|---|---|---|
| `work` | {attempt, workflow, name, kind, command, setup, env, image, size, services, keep, take, cache, split, door, cases, secrets, prove, reach, contents, only, until, hold_until} | Optional. |

```sh
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
FAILING=$(plumbline machines take $TESTS $KEY --only work.attempt)
```

## Ask the model

For the runner program: hands on what an agent's program asks its model. The model is the agent's, whatever the program names, and the cost counts for the agent.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_think` |
| Command line | `plumbline machines think` |
| API | `POST /api/v1/ORGANIZATION/machines.think` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `body` | JSON | The request as the program made it. |

It answers:

| Field | Value | |
|---|---|---|
| `number` | number | Ask for the answer with this. |

```sh
plumbline machines think $MACHINE $KEY "$ATTEMPT" '{"messages": []}'   # refused
```

## What the model said

For the runner program: the answer to something that an agent's program asked its model, once it is there.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_thought` |
| Command line | `plumbline machines thought` |
| API | `POST /api/v1/ORGANIZATION/machines.thought` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |
| `attempt` | {run, at, item, attempt} |  |
| `number` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `answer` | JSON | Optional. What the model answered. Ask again soon if this and `failed` are absent. |
| `failed` | {why, again} | Optional. |

```sh
plumbline machines thought $MACHINE $KEY "$ATTEMPT" 1   # refused
```

## Is there work

For the runner program: whether there is work this machine could take.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `machines_waiting` |
| Command line | `plumbline machines waiting` |
| API | `POST /api/v1/ORGANIZATION/machines.waiting` |

It takes:

| Field | Value | |
|---|---|---|
| `machine` | text |  |
| `key` | text | The key its hash was given for. |

It answers:

| Field | Value | |
|---|---|---|
| `work` | yes or no |  |

```sh
plumbline machines waiting $MACHINE $KEY
```
