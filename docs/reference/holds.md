<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: holds

Everything that can be done with holds. [The guide](../guide/holds.md) explains how it fits together.

## Begin legal hold

From now on, keeps what a member wrote, or what is in a place, although someone deletes or changes it or its time is over. To everyone else it still looks deleted. Nobody is told but the owners. What was deleted before cannot be brought back.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `holds_begin` |
| Command line | `plumbline holds begin` |
| API | `POST /api/v1/ORGANIZATION/holds.begin` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | {member}\|{place} |  |
| `reason` | text | Why, such as the name of a case. Only owners read it. |
| `days` | number | Optional. After how many days you are asked whether it is still needed: 90 if left out, at most 366. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `on` | {member}\|{place} |  |
| `reason` | text |  |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `days` | number | After how many days an owner is asked whether it is still needed. |
| `confirm_by` | number | When an owner is asked next. |
| `confirmed` | {by, at, reason} | Optional. Who last said that it is still needed, and when. |
| `ended` | {by, at, reason} | Optional. |

```sh
plumbline holds begin "{\"member\":\"$MEMBER\"}" "Case 12"   # refused
```

## Confirm legal hold

Says that a legal hold is still needed, and why. Its owners are asked again after the same time.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `holds_confirm` |
| Command line | `plumbline holds confirm` |
| API | `POST /api/v1/ORGANIZATION/holds.confirm` |

It takes:

| Field | Value | |
|---|---|---|
| `hold` | text |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `on` | {member}\|{place} |  |
| `reason` | text |  |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `days` | number | After how many days an owner is asked whether it is still needed. |
| `confirm_by` | number | When an owner is asked next. |
| `confirmed` | {by, at, reason} | Optional. Who last said that it is still needed, and when. |
| `ended` | {by, at, reason} | Optional. |

```sh
plumbline holds confirm HOLD "The hearing is in March"   # refused
```

## End legal hold

Ends a legal hold. What it kept is erased for good, unless another hold keeps it too. That there was a hold stays on record.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `holds_end` |
| Command line | `plumbline holds end` |
| API | `POST /api/v1/ORGANIZATION/holds.end` |

It takes:

| Field | Value | |
|---|---|---|
| `hold` | text |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `on` | {member}\|{place} |  |
| `reason` | text |  |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `days` | number | After how many days an owner is asked whether it is still needed. |
| `confirm_by` | number | When an owner is asked next. |
| `confirmed` | {by, at, reason} | Optional. Who last said that it is still needed, and when. |
| `ended` | {by, at, reason} | Optional. |

```sh
plumbline holds end HOLD "The case is closed"   # refused
```

## Legal holds

What is kept despite deletion and retention, with who decided it, when and why. Only owners who are people can see it. What was kept is not shown here: an export of the organization with private conversations has it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `holds_list` |
| Command line | `plumbline holds list` |
| API | `POST /api/v1/ORGANIZATION/holds.list` |

It answers:

| Field | Value | |
|---|---|---|
| `holds` | list of {id, on, reason, by, at, days, confirm_by, confirmed, ended, kept, due} | Those that stand first, and in each group the newest first. |

```sh
plumbline holds list
```
