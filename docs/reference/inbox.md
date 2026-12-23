<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: inbox

Everything that can be done with inbox. [The guide](../guide/inbox.md) explains how it fits together.

## Bring back

Puts items that were cleared or put off in front of you again. What was dealt with in the meantime stays done.

| Through | Call |
|---|---|
| MCP | `inbox_bring_back` |
| Command line | `plumbline inbox bring-back` |
| API | `POST /api/v1/ORGANIZATION/inbox.bring_back` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | list of text | The objects of the items, such as `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `changed` | list of text | The items that changed, by the objects they are about. |

```sh
plumbline inbox bring-back ticket:$TICKET
```

## Clear

Takes items out of your inbox. They come back when something new happens. What you were asked to do is still yours to do.

| Through | Call |
|---|---|
| MCP | `inbox_clear` |
| Command line | `plumbline inbox clear` |
| API | `POST /api/v1/ORGANIZATION/inbox.clear` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | list of text | Optional. The objects of the items, such as `pull:12`. All open ones, if left out. |
| `seen` | number | `seen` from the inbox as you read it. What arrived later stays. |

It answers:

| Field | Value | |
|---|---|---|
| `changed` | list of text | The items that changed, by the objects they are about. |

```sh
plumbline inbox clear $SEEN --about ticket:$TICKET
```

## Count your inbox

How many items are open in your inbox, and how many of them wait for you to do something.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_count` |
| Command line | `plumbline inbox count` |
| API | `POST /api/v1/ORGANIZATION/inbox.count` |

It answers:

| Field | Value | |
|---|---|---|
| `open` | number |  |
| `waiting` | number | Those with something that waits for you to do it. |

```sh
plumbline inbox count
```

## Follow or mute

Chooses what you hear of a ticket, project, pull request, workflow, repository, or a path in a repository. What was chosen nearest to an object counts: the object itself, then what it is in.

| Through | Call |
|---|---|
| MCP | `inbox_follow` |
| Command line | `plumbline inbox follow` |
| API | `POST /api/v1/ORGANIZATION/inbox.follow` |

It takes:

| Field | Value | |
|---|---|---|
| `subject` | text | As in `inbox.follows`. |
| `choice` | follow\|unfollow\|mute\|automatic |  |

It answers:

| Field | Value | |
|---|---|---|
| `subject` | text |  |
| `title` | text | Optional. |
| `following` | on\|off\|muted | Optional. What counts for it. Absent if nothing was chosen for it or for what it is in. |
| `through` | text | Optional. Where that was chosen: the object itself, or what it is in. |
| `chosen` | yes or no | You chose it. Otherwise it came from taking part. |
| `at` | number | Optional. Milliseconds since 1970. |

```sh
plumbline inbox follow ticket:$TICKET automatic
plumbline inbox follow ticket:$TICKET follow
```

## What you follow

Everything you follow, muted, or chose not to follow, and what taking part made you follow.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_following` |
| Command line | `plumbline inbox following` |
| API | `POST /api/v1/ORGANIZATION/inbox.following` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. From the previous page. |
| `limit` | number | Optional. How many at most, up to 200. 50 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {subject, title, following, through, chosen, at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline inbox following
```

## Whether you follow it

Whether you follow an object, a repository or a path in it, and whether you chose that for it or for something it is in.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_follows` |
| Command line | `plumbline inbox follows` |
| API | `POST /api/v1/ORGANIZATION/inbox.follows` |

It takes:

| Field | Value | |
|---|---|---|
| `subject` | text | What it is about, such as `ticket:k3f9`, `project:k3f9`, `pull:12`, `workflow:k3f9`, `repo:k3f9`, or a path in a repository, such as `repo:k3f9#src/api`. |

It answers:

| Field | Value | |
|---|---|---|
| `subject` | text |  |
| `title` | text | Optional. |
| `following` | on\|off\|muted | Optional. What counts for it. Absent if nothing was chosen for it or for what it is in. |
| `through` | text | Optional. Where that was chosen: the object itself, or what it is in. |
| `chosen` | yes or no | You chose it. Otherwise it came from taking part. |
| `at` | number | Optional. Milliseconds since 1970. |

```sh
plumbline inbox follows ticket:$TICKET
```

## Inbox

What needs you or happened to what you follow, one item for each object, each with why you were told. What is dealt with elsewhere clears itself.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_list` |
| Command line | `plumbline inbox list` |
| API | `POST /api/v1/ORGANIZATION/inbox.list` |

It takes:

| Field | Value | |
|---|---|---|
| `part` | open\|later\|done | Optional. `open` if left out. |
| `kind` | decision\|request\|mention\|outcome\|news | Optional. Only items with something of this kind. |
| `after` | text | Optional. From the previous page. |
| `limit` | number | Optional. How many at most, up to 100. 50 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, notifications, part, at, until, done, by_hand} | Newest first. Those put off: soonest first. |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |
| `seen` | number | Pass it on when clearing, so that what arrives after you read this is not cleared with it. |

```sh
plumbline inbox list --part later
SEEN=$(plumbline inbox list --only seen)
plumbline inbox list --kind request
```

## Put off

Takes items out of the way until a time. They come back sooner if you are asked for something new about them.

| Through | Call |
|---|---|
| MCP | `inbox_put_off` |
| Command line | `plumbline inbox put-off` |
| API | `POST /api/v1/ORGANIZATION/inbox.put_off` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | list of text | The objects of the items, such as `pull:12`. |
| `until` | number | When they come back, in milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `changed` | list of text | The items that changed, by the objects they are about. |

```sh
plumbline inbox put-off --about ticket:$TICKET --until $UNTIL
```
