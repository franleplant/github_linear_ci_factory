<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: workbenches

Everything that can be done with workbenches. [The guide](../guide/workbenches.md) explains how it fits together.

## Allow secret in workbenches

Lets one person have a secret in their workbenches in a repository. They will be able to read its value, and so will every program that runs there. Takes a person who manages the repository and the secret, signed in themselves.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_allow_secret` |
| Command line | `plumbline workbenches allow-secret` |
| API | `POST /api/v1/ORGANIZATION/workbenches.allow_secret` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `member` | text | Who opens the workbenches. A person who can change the repository. |
| `secret` | text | The name of a secret of the repository, or of the organization. |
| `they_can_read_it` | yes or no | Optional. Say `true` once you know that they will be able to read the value and keep it. |

```sh
plumbline workbenches allow-secret $REPO $ME SHOP_KEY --they-can-read-it   # refused, so do it on its page
```

## Workbenches

Running environments that people opened on a branch, and closed ones whose work is still kept. The newest first. Of every place you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_list` |
| Command line | `plumbline workbenches list` |
| API | `POST /api/v1/ORGANIZATION/workbenches.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:k3f9`. |
| `mine` | yes or no | Optional. Only your own. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, kind, state, name, note, from, at, item, step, workflow, version, about, branch, contents, run, port, opened_by, created_at, created_seq, started_seq, opened_at, minutes, until, closed_at, command_first, each, taken_from, attempt, workbench} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workbenches list --mine
```

## Open workbench

Opens a running environment on a branch for you, with the repository's dependencies ready and a terminal. If you had one on that branch, it goes on with what you had not pushed. If you are an agent, your tools for commands and files work in it from then on, in /work, until you close it with previews.close or your run ends.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_open` |
| Command line | `plumbline workbenches open` |
| API | `POST /api/v1/ORGANIZATION/workbenches.open` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. The default branch if left out. |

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
plumbline workbenches open $REPO --branch main
WORKBENCH=$(plumbline workbenches open $REPO --branch main --only id)
```

## Remove workbench

Removes a closed workbench and what was not pushed from it.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_remove` |
| Command line | `plumbline workbenches remove` |
| API | `POST /api/v1/ORGANIZATION/workbenches.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `workbench` | text |  |

```sh
plumbline workbenches remove $WORKBENCH
```

## Secrets in workbenches

Who may have which secret in their workbenches, and who allowed it. Never the values. Of every repository you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_secrets` |
| Command line | `plumbline workbenches secrets` |
| API | `POST /api/v1/ORGANIZATION/workbenches.secrets` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. Such as `repo:k3f9`. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {place, member, secret, name, by, at, like, holds} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workbenches secrets --place repo:$REPO
```

## Take secret away

Gives someone a secret in their workbenches no more, from the next time they open one. They may have read its value, so save a new one if they must not know it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `workbenches_take_secret` |
| Command line | `plumbline workbenches take-secret` |
| API | `POST /api/v1/ORGANIZATION/workbenches.take_secret` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `member` | text |  |
| `secret` | text | The name of the secret. |

```sh
plumbline workbenches take-secret $REPO $ME SHOP_KEY
```
