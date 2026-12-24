<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: exports

Everything that can be done with exports. [The guide](../guide/exports.md) explains how it fits together.

## Stop or delete export

Stops an export that is being made, or deletes one that is ready. That it was asked for stays on record. For whoever asked for it, and administrators.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exports_delete` |
| Command line | `plumbline exports delete` |
| API | `POST /api/v1/ORGANIZATION/exports.delete` |

It takes:

| Field | Value | |
|---|---|---|
| `export` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no | It has private channels, direct messages and what agents did in private, including those that whoever asked for it is not in. The members were told before. |
| `reason` | text | What it is for, as shown to the members. |
| `by` | {member, client, run} | Only they can download it. |
| `asked_at` | number | Milliseconds since 1970, as all times here. |
| `made_at` | number | Optional. |
| `state` | making\|{announced}\|{ready}\|{failed}\|{stopped}\|expired |  |
| `position` | number | The log position at which it began. What changed later may or may not be in it. |
| `records` | JSON | How many records it has of each kind. |
| `files` | number | How many files the archive has, and how large it is. |
| `size` | number |  |
| `missing` | number | Contents that a record names and that could not be found. The archive lists them. |
| `parts` | number | How many parts it is kept in. |

```sh
plumbline exports delete EXPORT   # refused: put its identifier here
```

## Export

How far an export is, and what is in it. Whoever asked for it downloads it from `GET /exports/{organization}/{export}` once it is ready.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exports_get` |
| Command line | `plumbline exports get` |
| API | `POST /api/v1/ORGANIZATION/exports.get` |

It takes:

| Field | Value | |
|---|---|---|
| `export` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no | It has private channels, direct messages and what agents did in private, including those that whoever asked for it is not in. The members were told before. |
| `reason` | text | What it is for, as shown to the members. |
| `by` | {member, client, run} | Only they can download it. |
| `asked_at` | number | Milliseconds since 1970, as all times here. |
| `made_at` | number | Optional. |
| `state` | making\|{announced}\|{ready}\|{failed}\|{stopped}\|expired |  |
| `position` | number | The log position at which it began. What changed later may or may not be in it. |
| `records` | JSON | How many records it has of each kind. |
| `files` | number | How many files the archive has, and how large it is. |
| `size` | number |  |
| `missing` | number | Contents that a record names and that could not be found. The archive lists them. |
| `parts` | number | How many parts it is kept in. |

```sh
plumbline exports get EXPORT      # refused: put its identifier here
```

## Exports

Exports of the organization, and your own. One that has private conversations is shown to everyone, with who asked for it and why.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exports_list` |
| Command line | `plumbline exports list` |
| API | `POST /api/v1/ORGANIZATION/exports.list` |

It answers:

| Field | Value | |
|---|---|---|
| `exports` | list of {id, of, private, reason, by, asked_at, made_at, state, position, records, files, size, missing, parts} | Newest first. |
| `can_export_all` | yes or no | You can export the whole organization. |

```sh
plumbline exports list
```

## Export

Puts all data of the organization, or all that is your own, into one archive in open formats, to download. For the organization you have to be an administrator.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `exports_start` |
| Command line | `plumbline exports start` |
| API | `POST /api/v1/ORGANIZATION/exports.start` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | organization\|mine |  |
| `private` | yes or no | Optional. With private channels, direct messages and private work of agents that you are not part of. Everyone in the organization is told first, and it begins a day later. |
| `reason` | text | Optional. What it is for. Everyone reads it if private conversations are in it, which need a reason. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no | It has private channels, direct messages and what agents did in private, including those that whoever asked for it is not in. The members were told before. |
| `reason` | text | What it is for, as shown to the members. |
| `by` | {member, client, run} | Only they can download it. |
| `asked_at` | number | Milliseconds since 1970, as all times here. |
| `made_at` | number | Optional. |
| `state` | making\|{announced}\|{ready}\|{failed}\|{stopped}\|expired |  |
| `position` | number | The log position at which it began. What changed later may or may not be in it. |
| `records` | JSON | How many records it has of each kind. |
| `files` | number | How many files the archive has, and how large it is. |
| `size` | number |  |
| `missing` | number | Contents that a record names and that could not be found. The archive lists them. |
| `parts` | number | How many parts it is kept in. |

```sh
plumbline exports start organization   # refused: person
```
