<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: overlaps

Everything that can be done with overlaps. [The guide](../guide/overlaps.md) explains how it fits together.

## Overlapping work

Other work in progress that changes the same code as this, or seems to ask for the same thing, with who does it and what they have done so far.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `overlaps_list` |
| Command line | `plumbline overlaps list` |
| API | `POST /api/v1/ORGANIZATION/overlaps.list` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | A ticket, pull request or run, such as `ticket:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, this, other, code, alike, since, open, settled, waits, can_settle} | Those that nobody has looked at come first. |
| `hidden` | number | Other work that overlaps, in places the reader cannot see and that are not private. |

```sh
OVERLAP=$(plumbline overlaps list ticket:$ONE --only items.0.id)
plumbline overlaps list ticket:$ONE
```

## Settle an overlap

Says how two pieces of work that overlap go on: both as they are, one of them in first, linked to each other, or one of them later. Whoever works on them is told. It is not raised again unless more overlaps.

| Through | Call |
|---|---|
| MCP | `overlaps_settle` |
| Command line | `plumbline overlaps settle` |
| API | `POST /api/v1/ORGANIZATION/overlaps.settle` |

It takes:

| Field | Value | |
|---|---|---|
| `overlap` | text |  |
| `how` | go_on\|link\|put_off\|one_first |  |
| `ticket` | text | Optional. Which of the two waits, for `put_off`. |
| `until` | number | Optional. Until when it waits, in milliseconds since 1970, for `put_off`. |
| `waits` | text | Optional. Which of the two lets the other go in first, such as `ticket:k3f9`, for `one_first`. |
| `also` | list of {overlap, waits} | Optional. More overlaps to settle in the same way, such as when several changes go in one after the other. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `this` | text | The piece of work that was asked about. |
| `other` | {subject, title, holder, progress, noted_at, pulls, files, done} |  |
| `code` | list of {repo, path, from, to} | Code that both change, by file. Worked out from the changes. |
| `alike` | number | Optional. How alike the titles are, in percent, if they seem to ask for the same thing. Only a suggestion. |
| `since` | number |  |
| `open` | yes or no | Nobody has looked at it, or there is more than when someone did. |
| `settled` | {how, by, at} | Optional. |
| `waits` | text | Optional. The piece of work that lets the other go in first, if someone said so. |
| `can_settle` | yes or no | The reader can say how both go on. |

```sh
plumbline overlaps settle $OVERLAP go_on
```
