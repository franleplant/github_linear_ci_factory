<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: chat

Everything that can be done with chat. [The guide](../guide/chat.md) explains how it fits together.

## Add emoji

Adds a picture that everyone in the organization can use as an emoji.

| Through | Call |
|---|---|
| MCP | `chat_add_emoji` |
| Command line | `plumbline chat add-emoji` |
| API | `POST /api/v1/ORGANIZATION/chat.add_emoji` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | Written between colons: `shipit` for `:shipit:`. |
| `base64` | text | A PNG, GIF, JPEG or WebP picture of up to 64 KB, in base64. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text | Written between colons, as in `:shipit:`. |
| `image` | text | The picture as a data address: `data:image/png;base64,…`. |
| `by` | {member, client, run} |  |

```sh
plumbline chat add-emoji shipit iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==
```

## Add to channel

Adds members or whole teams to a channel. In a private channel, or for a guest or a team, this needs manage access.

| Through | Call |
|---|---|
| MCP | `chat_add_members` |
| Command line | `plumbline chat add-members` |
| API | `POST /api/v1/ORGANIZATION/chat.add_members` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `members` | list of text | Optional. |
| `teams` | list of text | Optional. |

```sh
plumbline chat add-members $ROOM --members $KIM
```

## Archive channel

Closes a channel to new messages, or opens it again. Everything in it stays and can be searched.

| Through | Call |
|---|---|
| MCP | `chat_archive_channel` |
| Command line | `plumbline chat archive-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.archive_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `archived` | yes or no | False to open it again. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | public\|private\|direct |  |
| `name` | text | Empty for direct messages, which are called after who is in them. |
| `purpose` | text | What it is for. |
| `topic` | text | What is going on now. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `archived` | yes or no | Nothing can be added while it is archived. |
| `keep_days` | number | Optional. Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. |
| `partner_days` | number | Optional. The shortest time of the organizations it is shared with. |
| `between` | list of text | Optional. For direct messages: whom it was opened for, with whoever opened it. |
| `sponsors` | list of {agent, sponsor} | Optional. For direct messages: who answers for the agents in it, and so reads it too. |
| `over` | yes or no | Optional. An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. |

```sh
plumbline chat archive-channel $OLD true
```

## Arrange channels

Marks channels you are in as favorites, or puts them in one of your sections, several at once. Only you see this order.

| Through | Call |
|---|---|
| MCP | `chat_arrange_channels` |
| Command line | `plumbline chat arrange-channels` |
| API | `POST /api/v1/ORGANIZATION/chat.arrange_channels` |

It takes:

| Field | Value | |
|---|---|---|
| `channels` | list of text | Channels and direct conversations that you are in. |
| `favorite` | yes or no | Optional. Whether they are among your favorites, at the top. |
| `section` | text | Optional. The section to put them in, or an empty text for none. |

```sh
plumbline chat arrange-channels --channels $CHANNEL --channels $NOISE --favorite
```

## Catch up

What happened in a conversation since you last read it: who wrote, what was decided or became work, and the messages that matter most. Every item is an original message, and nothing is written by a model.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_catch_up` |
| Command line | `plumbline chat catch-up` |
| API | `POST /api/v1/ORGANIZATION/chat.catch_up` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `since` | number | Optional. The number of the last message you know. What you have read, if left out. |
| `from` | number | Optional. Instead, everything written at this time or later. Milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `since` | number |  |
| `messages` | number |  |
| `from_people` | number |  |
| `by` | list of {id, name, kind} | Who wrote, people before agents. At most 20. |
| `objects` | list of text | Objects that were linked, most often first. |
| `highlights` | list of {why, message, excerpt} | The messages that matter most, in the order they were written. |
| `not_looked_at` | number | Older messages that were not looked at, because there are too many. |

```sh
plumbline chat catch-up channel:$CHANNEL --since 0
```

## Changes in a conversation

What was posted, edited, deleted or reacted to since you last looked. Ask again from the position you get, and nothing is missed or repeated, however long you were away.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_changes` |
| Command line | `plumbline chat changes` |
| API | `POST /api/v1/ORGANIZATION/chat.changes` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `after` | number | The position from the last answer, or 0 for everything. |
| `limit` | number | Optional. About how many messages to get at once. 100 if left out, and at most. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | {id, name, channel, last, upto, follows, can_write, held, can_manage, keep_days, changed} |  |
| `root` | {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} | Optional. For a thread, the message it is under. |
| `messages` | list of {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} | Each message as it is now, once, in the order they last changed. |
| `at` | number | Pass as `after` next time. |
| `more` | yes or no | There is more now. Ask again at once. |
| `first` | number | Messages with lower numbers than this are no longer kept. |

```sh
plumbline chat changes channel:$CHANNEL $AT
AT=$(plumbline chat changes channel:$CHANNEL 0 --only at)
```

## Channel details

A channel, who is in it, and how long its messages are kept.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_channel` |
| Command line | `plumbline chat channel` |
| API | `POST /api/v1/ORGANIZATION/chat.channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `channel` | {id, kind, name, purpose, topic, created_by, created_at, archived, keep_days, partner_days, between, sponsors, over} |  |
| `name` | text |  |
| `members` | list of {author, level, team, presence} |  |
| `teams` | list of text |  |
| `joined` | yes or no | Whether you are in it. |
| `muted` | yes or no |  |
| `bots_muted` | yes or no |  |
| `keep_days` | number | Optional. What applies now, from this channel's setting and the organization's. |
| `sponsors` | list of {agent, sponsor, by_team, people} | For a direct conversation: who answers for the agents in it, and reads it for that reason. |
| `shared` | list of {id, channel, with, name, members, their_days, keep_days, by} | The organizations it is shared with. Their members read everything here. |
| `can_manage` | yes or no |  |
| `version` | number | Pass as `expect` when changing the channel, to be refused if it changed in between. |

```sh
plumbline chat channel $ROOM
```

## Channels

Channels you can see and may join, by name, whether or not you are in them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_channels` |
| Command line | `plumbline chat channels` |
| API | `POST /api/v1/ORGANIZATION/chat.channels` |

It takes:

| Field | Value | |
|---|---|---|
| `archived` | yes or no | Optional. |
| `text` | text | Optional. Only those with this in the name, topic or purpose. |
| `joined` | yes or no | Optional. Only those you are in, or only those you are not in. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, kind, name, purpose, topic, created_by, created_at, archived, keep_days, partner_days, between, sponsors, over, joined, members, last_at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat channels
plumbline chat channels --joined
plumbline chat channels --text launch
```

## Connect a shared channel

Takes up another organization's offer to share a channel, from the link they sent. Then choose who of this organization is in it.

| Through | Call |
|---|---|
| MCP | `chat_connect_channel` |
| Command line | `plumbline chat connect-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.connect_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `host` | text | The address of the organization that offers it, from the link. |
| `share` | text |  |
| `hash` | text | SHA-256, in lower-case hexadecimal, of the secret in the link. |
| `members` | list of text | Optional. Who of this organization is in it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `host` | text | The address of the organization the channel belongs to. |
| `state` | open\|asking\|refused\|ended |  |
| `now` | {channel, name, purpose, archived, organization, keep_days} | Optional. Absent until the other organization answered. |
| `members` | list of {id, name, kind} | Who of this organization is in it. |
| `path` | text | Optional. Where it opens, if you are in it. |

```sh
plumbline chat connect-channel acme $SHARE $HASH   # refused
```

## New channel

Creates a channel, with you managing it. Anyone in the organization can find and join it, unless it is private.

| Through | Call |
|---|---|
| MCP | `chat_create_channel` |
| Command line | `plumbline chat create-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.create_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `purpose` | text | Optional. What it is for. |
| `private` | yes or no | Optional. Only for those invited. Not even owners of the organization see that it exists. |
| `teams` | list of text | Optional. Everyone in these teams is in it, now and later. |
| `members` | list of text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | public\|private\|direct |  |
| `name` | text | Empty for direct messages, which are called after who is in them. |
| `purpose` | text | What it is for. |
| `topic` | text | What is going on now. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `archived` | yes or no | Nothing can be added while it is archived. |
| `keep_days` | number | Optional. Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. |
| `partner_days` | number | Optional. The shortest time of the organizations it is shared with. |
| `between` | list of text | Optional. For direct messages: whom it was opened for, with whoever opened it. |
| `sponsors` | list of {agent, sponsor} | Optional. For direct messages: who answers for the agents in it, and so reads it too. |
| `over` | yes or no | Optional. An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. |

```sh
OLD=$(plumbline chat create-channel old-plans --only id)
ROOM=$(plumbline chat create-channel prices --private --only id)
NOISE=$(plumbline chat create-channel noise --only id)
```

## Delete message

Deletes a message you wrote, or any message in a place you manage. Its text and files are gone for good, and a mark says that it was there.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_delete` |
| Command line | `plumbline chat delete` |
| API | `POST /api/v1/ORGANIZATION/chat.delete` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |

```sh
plumbline chat delete $TYPO
```

## Delete group

Deletes a group. Messages that mentioned it stay as they are.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_delete_group` |
| Command line | `plumbline chat delete-group` |
| API | `POST /api/v1/ORGANIZATION/chat.delete_group` |

It takes:

| Field | Value | |
|---|---|---|
| `handle` | text |  |

```sh
plumbline chat delete-group designers
```

## Delete section

Removes one of your sections. You stay in its channels, which go back to the others.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_delete_section` |
| Command line | `plumbline chat delete-section` |
| API | `POST /api/v1/ORGANIZATION/chat.delete_section` |

It takes:

| Field | Value | |
|---|---|---|
| `section` | text |  |

```sh
plumbline chat delete-section $SECTION
```

## Leave a shared channel

Ends this organization's part in a channel that another one shares. Its members lose access to it. What they wrote stays there.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_disconnect_channel` |
| Command line | `plumbline chat disconnect-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.disconnect_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `share` | text |  |

```sh
plumbline chat disconnect-channel $SHARE   # refused
```

## Drafts

Messages you began and have not sent.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_drafts` |
| Command line | `plumbline chat drafts` |
| API | `POST /api/v1/ORGANIZATION/chat.drafts` |

It answers:

| Field | Value | |
|---|---|---|
| `drafts` | list of {member, conversation, text, at} |  |

```sh
plumbline chat drafts
```

## Edit message

Changes a message you wrote. It is marked as edited. An agent also uses this to move its progress on, which is not marked.

| Through | Call |
|---|---|
| MCP | `chat_edit` |
| Command line | `plumbline chat edit` |
| API | `POST /api/v1/ORGANIZATION/chat.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `text` | text | Optional. Stays as it is, if left out. |
| `progress` | {state, note} | Optional. |
| `reaches` | number | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `message` | {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden} |  |
| `cannot_read` | list of text | Members that the text mentions but who cannot read this conversation. They were not told. |
| `unclear` | list of text | Names in the text that several members have. Nobody was told. Write `@member:` and the identifier. |

```sh
plumbline chat edit $WORK --text "Every link works." --progress '{"state": "done", "note": ""}'
plumbline chat edit $MESSAGE --text "We launch on **Friday**."
```

## Edit channel

Changes a channel's name, purpose, topic, or how long its messages are kept. What you leave out stays as it is. Anyone who can write can set the topic.

| Through | Call |
|---|---|
| MCP | `chat_edit_channel` |
| Command line | `plumbline chat edit-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.edit_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `name` | text | Optional. |
| `purpose` | text | Optional. |
| `topic` | text | Optional. |
| `keep_days` | number | Optional. Remove messages after this many days. 0 to follow the organization's setting again. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | public\|private\|direct |  |
| `name` | text | Empty for direct messages, which are called after who is in them. |
| `purpose` | text | What it is for. |
| `topic` | text | What is going on now. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `archived` | yes or no | Nothing can be added while it is archived. |
| `keep_days` | number | Optional. Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. |
| `partner_days` | number | Optional. The shortest time of the organizations it is shared with. |
| `between` | list of text | Optional. For direct messages: whom it was opened for, with whoever opened it. |
| `sponsors` | list of {agent, sponsor} | Optional. For direct messages: who answers for the agents in it, and so reads it too. |
| `over` | yes or no | Optional. An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. |

```sh
plumbline chat edit-channel $CHANNEL --topic "Friday, 10:00" --keep-days 365
```

## Emoji

The organization's own emoji.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_emoji` |
| Command line | `plumbline chat emoji` |
| API | `POST /api/v1/ORGANIZATION/chat.emoji` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, image, by} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat emoji
```

## Follow

Follows a thread or an object's discussion, so that new replies show as unread, or stops that. Taking part follows by itself.

| Through | Call |
|---|---|
| MCP | `chat_follow` |
| Command line | `plumbline chat follow` |
| API | `POST /api/v1/ORGANIZATION/chat.follow` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `follow` | yes or no |  |

```sh
plumbline chat follow thread:$MESSAGE true
```

## Message

One message and the conversation it is in.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_get` |
| Command line | `plumbline chat get` |
| API | `POST /api/v1/ORGANIZATION/chat.get` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `message` | {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} |  |
| `place_name` | text | What the conversation is called, for you. |

```sh
plumbline chat get $MESSAGE
```

## Groups

Groups of members that can be mentioned under one name.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_groups` |
| Command line | `plumbline chat groups` |
| API | `POST /api/v1/ORGANIZATION/chat.groups` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {handle, name, members, created_by} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat groups
```

## Agents that hear you

Which agents work or worked on the ticket or run of a conversation, whether they read what you write there without being named, and when they last did.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `chat_hears` |
| Command line | `plumbline chat hears` |
| API | `POST /api/v1/ORGANIZATION/chat.hears` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text | An object such as `ticket:k3f9` or `run:` with an identifier, or `thread:…`. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of {agent, run, at_work, reads, unread, read_at} |  |

```sh
plumbline chat hears channel:$CHANNEL
```

## Join channel

Joins a public channel, so that you can write in it and see what is new.

| Through | Call |
|---|---|
| MCP | `chat_join_channel` |
| Command line | `plumbline chat join-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.join_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | public\|private\|direct |  |
| `name` | text | Empty for direct messages, which are called after who is in them. |
| `purpose` | text | What it is for. |
| `topic` | text | What is going on now. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `archived` | yes or no | Nothing can be added while it is archived. |
| `keep_days` | number | Optional. Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. |
| `partner_days` | number | Optional. The shortest time of the organizations it is shared with. |
| `between` | list of text | Optional. For direct messages: whom it was opened for, with whoever opened it. |
| `sponsors` | list of {agent, sponsor} | Optional. For direct messages: who answers for the agents in it, and so reads it too. |
| `over` | yes or no | Optional. An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. |

```sh
plumbline chat join-channel $OLD
```

## Stay in channels

Says that you want to stay in channels that you have not read for a while. Leaving them is not suggested again for three months.

| Through | Call |
|---|---|
| MCP | `chat_keep_channels` |
| Command line | `plumbline chat keep-channels` |
| API | `POST /api/v1/ORGANIZATION/chat.keep_channels` |

It takes:

| Field | Value | |
|---|---|---|
| `channels` | list of text |  |

```sh
plumbline chat keep-channels $CHANNEL
```

## Leave channel

Leaves a channel. You can join a public one again, but have to be invited to a private one.

| Through | Call |
|---|---|
| MCP | `chat_leave_channel` |
| Command line | `plumbline chat leave-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.leave_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |

```sh
plumbline chat leave-channel $OLD
```

## Leave channels

Leaves several channels at once, and says for each that you are still in why that is. You can join public ones again, but have to be invited to private ones.

| Through | Call |
|---|---|
| MCP | `chat_leave_channels` |
| Command line | `plumbline chat leave-channels` |
| API | `POST /api/v1/ORGANIZATION/chat.leave_channels` |

It takes:

| Field | Value | |
|---|---|---|
| `channels` | list of text |  |

```sh
plumbline chat leave-channels $NOISE
```

## Mentioned in

Messages you can read that link to an object, show its discussion, or that it was made from, newest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_linked` |
| Command line | `plumbline chat linked` |
| API | `POST /api/v1/ORGANIZATION/chat.linked` |

It takes:

| Field | Value | |
|---|---|---|
| `object` | text | Such as `ticket:k3f9`. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {message, place_name} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat linked ticket:$TICKET
```

## Make a document

Creates a document from a message, or from its whole thread, for a team to go on writing in. The document links back, and the message links to it. What was written is copied, so everyone who can see the team can then read it.

| Through | Call |
|---|---|
| MCP | `chat_make_document` |
| Command line | `plumbline chat make-document` |
| API | `POST /api/v1/ORGANIZATION/chat.make_document` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `team` | text |  |
| `title` | text | Optional. The beginning of the message, if left out. |
| `with_thread` | yes or no | Optional. Include the replies. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `conversation` | text | `channel:…`, `thread:…`, or the object it is about. |
| `n` | number | Its place in the conversation, from 1. |
| `place` | text |  |
| `channel` | text | Optional. |
| `by` | text |  |
| `at` | number |  |
| `text` | text | Markdown. `@ada` mentions, and `ticket:k3f9` links. |
| `automatic` | yes or no | It was written by an agent, a workflow or a connected program, not by a person on screen. |
| `workflow` | yes or no | Optional. A step of a workflow posted it, in the name of whoever owns the workflow. |
| `route` | text | Optional. How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. |
| `client` | text | Optional. The program that wrote it for them. It is shown as posted by that program. |
| `run` | text | Optional. The run it came from. |
| `asked_by` | text | Optional. The person an agent wrote it for. |
| `origin` | {hash, untrusted} | Where the text came from, and whether agents may rely on it. |
| `urgent` | yes or no | Optional. |
| `edited_at` | number | Optional. |
| `deleted_by` | text | Optional. Who deleted it. Its text and files are gone. |
| `changed` | number | The log position of its newest change, counting reactions and replies. |
| `files` | list of text | Optional. Identifiers of files. Read them with `files.get`. |
| `objects` | list of text | Optional. Objects the text links to. |
| `shows` | text | Optional. It is here because this object's discussion is followed here. Its thread is that discussion. |
| `part` | text | Optional. The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. |
| `repeats` | text | Optional. This only repeats a reply from a thread, which has this identifier. |
| `repeated_in` | text | Optional. For a reply that was also sent to the channel: the message that repeats it there. |
| `decision` | text | Optional. |
| `became` | list of text | Optional. What was made from it, such as a ticket. |
| `progress` | {state, note} | Optional. |
| `pinned` | yes or no | Optional. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline chat make-document $MESSAGE core --title "How we launch"
```

## Make a ticket

Creates a ticket from a message, or from its whole thread. The ticket links back, and the message shows how the ticket is doing. What was written is copied, so everyone who can see the team can then read it.

| Through | Call |
|---|---|
| MCP | `chat_make_ticket` |
| Command line | `plumbline chat make-ticket` |
| API | `POST /api/v1/ORGANIZATION/chat.make_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `team` | text |  |
| `title` | text | Optional. The beginning of the message, if left out. |
| `with_thread` | yes or no | Optional. Include the replies. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `conversation` | text | `channel:…`, `thread:…`, or the object it is about. |
| `n` | number | Its place in the conversation, from 1. |
| `place` | text |  |
| `channel` | text | Optional. |
| `by` | text |  |
| `at` | number |  |
| `text` | text | Markdown. `@ada` mentions, and `ticket:k3f9` links. |
| `automatic` | yes or no | It was written by an agent, a workflow or a connected program, not by a person on screen. |
| `workflow` | yes or no | Optional. A step of a workflow posted it, in the name of whoever owns the workflow. |
| `route` | text | Optional. How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. |
| `client` | text | Optional. The program that wrote it for them. It is shown as posted by that program. |
| `run` | text | Optional. The run it came from. |
| `asked_by` | text | Optional. The person an agent wrote it for. |
| `origin` | {hash, untrusted} | Where the text came from, and whether agents may rely on it. |
| `urgent` | yes or no | Optional. |
| `edited_at` | number | Optional. |
| `deleted_by` | text | Optional. Who deleted it. Its text and files are gone. |
| `changed` | number | The log position of its newest change, counting reactions and replies. |
| `files` | list of text | Optional. Identifiers of files. Read them with `files.get`. |
| `objects` | list of text | Optional. Objects the text links to. |
| `shows` | text | Optional. It is here because this object's discussion is followed here. Its thread is that discussion. |
| `part` | text | Optional. The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. |
| `repeats` | text | Optional. This only repeats a reply from a thread, which has this identifier. |
| `repeated_in` | text | Optional. For a reply that was also sent to the channel: the message that repeats it there. |
| `decision` | text | Optional. |
| `became` | list of text | Optional. What was made from it, such as a ticket. |
| `progress` | {state, note} | Optional. |
| `pinned` | yes or no | Optional. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline chat make-ticket $MESSAGE core --title "Move the launch to Friday" --with-thread
```

## Mark as read

Says that you have read a conversation up to a message. It never goes backwards, so several devices can say it in any order.

| Through | Call |
|---|---|
| MCP | `chat_mark_read` |
| Command line | `plumbline chat mark-read` |
| API | `POST /api/v1/ORGANIZATION/chat.mark_read` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `upto` | number | Optional. The number of the message. The newest, if left out. |
| `message` | text | Optional. Instead, the identifier of one message in it that was said to you. What else is new stays unread. |

```sh
plumbline chat mark-read channel:$CHANNEL --message $MESSAGE
plumbline chat mark-read channel:$CHANNEL
```

## Mark as unread

Makes a message, and everything after it, unread for you again.

| Through | Call |
|---|---|
| MCP | `chat_mark_unread` |
| Command line | `plumbline chat mark-unread` |
| API | `POST /api/v1/ORGANIZATION/chat.mark_unread` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |

```sh
plumbline chat mark-unread $MESSAGE
```

## Mentions

Messages that mention you or were sent to you directly, newest first. Those held back while you are off are left out.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_mentions` |
| Command line | `plumbline chat mentions` |
| API | `POST /api/v1/ORGANIZATION/chat.mentions` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {alert, found} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat mentions
```

## Mute channel

Chooses what you hear from a channel. Messages that mention you by name still reach you.

| Through | Call |
|---|---|
| MCP | `chat_mute_channel` |
| Command line | `plumbline chat mute-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.mute_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `muted` | yes or no | Everything. |
| `bots_muted` | yes or no | What agents, workflows and connected programs post. |

```sh
plumbline chat mute-channel $CHANNEL --muted false --bots-muted
```

## Mute channels

Mutes several channels you are in at once, or none of them any more. Messages that mention you by name still reach you.

| Through | Call |
|---|---|
| MCP | `chat_mute_channels` |
| Command line | `plumbline chat mute-channels` |
| API | `POST /api/v1/ORGANIZATION/chat.mute_channels` |

It takes:

| Field | Value | |
|---|---|---|
| `channels` | list of text |  |
| `muted` | yes or no | False to hear everything from them again. |

```sh
plumbline chat mute-channels $NOISE --muted
```

## New direct message

Opens the direct conversation between you and up to 8 others, and creates it the first time. Whoever answers for an agent is always part of it.

| Through | Call |
|---|---|
| MCP | `chat_open_direct` |
| Command line | `plumbline chat open-direct` |
| API | `POST /api/v1/ORGANIZATION/chat.open_direct` |

It takes:

| Field | Value | |
|---|---|---|
| `members` | list of text | The others. Nobody, for notes to yourself. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kind` | public\|private\|direct |  |
| `name` | text | Empty for direct messages, which are called after who is in them. |
| `purpose` | text | What it is for. |
| `topic` | text | What is going on now. |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `archived` | yes or no | Nothing can be added while it is archived. |
| `keep_days` | number | Optional. Messages go after this many days. The organization's own setting applies too, and the shorter of the two counts. |
| `partner_days` | number | Optional. The shortest time of the organizations it is shared with. |
| `between` | list of text | Optional. For direct messages: whom it was opened for, with whoever opened it. |
| `sponsors` | list of {agent, sponsor} | Optional. For direct messages: who answers for the agents in it, and so reads it too. |
| `over` | yes or no | Optional. An agent in it got another sponsor, so it goes on in a new conversation. This one can only be read, and not by the agent. |

```sh
plumbline chat open-direct $HELPER
```

## Chat

Your channels, direct messages and threads, with what you have not read.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_overview` |
| Command line | `plumbline chat overview` |
| API | `POST /api/v1/ORGANIZATION/chat.overview` |

It answers:

| Field | Value | |
|---|---|---|
| `sections` | list of {id, name} | Your own sections, in your order. |
| `channels` | list of {channel, name, with, unread, mentions, muted, bots_muted, last_at, favorite, section, unread_since} |  |
| `direct` | list of {channel, name, with, unread, mentions, muted, bots_muted, last_at, favorite, section, unread_since} |  |
| `threads` | list of text | Threads and discussions you follow that have replies you have not seen, newest first. |
| `mentions` | number | Mentions and direct messages you have not read, leaving out those held back while you are off. |

```sh
plumbline chat overview
```

## Pin

Keeps a message at hand for everyone in the conversation, or stops that.

| Through | Call |
|---|---|
| MCP | `chat_pin` |
| Command line | `plumbline chat pin` |
| API | `POST /api/v1/ORGANIZATION/chat.pin` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `pinned` | yes or no | Optional. |

```sh
plumbline chat pin $MESSAGE --pinned
```

## Pinned

The messages pinned in a conversation, newest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_pinned` |
| Command line | `plumbline chat pinned` |
| API | `POST /api/v1/ORGANIZATION/chat.pinned` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `messages` | list of {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} |  |

```sh
plumbline chat pinned channel:$CHANNEL
```

## Send

Posts a message to a channel, a thread, or the discussion of an object. Markdown works, @name mentions someone, and ticket:k3f9 links to an object.

| Through | Call |
|---|---|
| MCP | `chat_post` |
| Command line | `plumbline chat post` |
| API | `POST /api/v1/ORGANIZATION/chat.post` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text | `channel:…`, `thread:…` with the identifier of the message to reply to, or an object such as `ticket:k3f9`. |
| `text` | text | Optional. |
| `files` | list of text | Optional. Identifiers of files you uploaded. |
| `in_channel_too` | yes or no | Optional. For a reply: show it in the channel as well. |
| `urgent` | yes or no | Optional. Reaches people who are off or do not want to be disturbed, if they allow it. |
| `reaches` | number | Optional. Needed to mention more than 20 people: how many you agree to reach. |
| `progress` | {state, note} | Optional. For a lengthy task: post one message, and change it with `chat.edit` as the task goes on. |

It answers:

| Field | Value | |
|---|---|---|
| `message` | {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden} |  |
| `cannot_read` | list of text | Members that the text mentions but who cannot read this conversation. They were not told. |
| `unclear` | list of text | Names in the text that several members have. Nobody was told. Write `@member:` and the identifier. |

```sh
WORK=$(plumbline chat post channel:$CHANNEL --text "Checking every link on the page." --progress '{"state": "working", "note": "12 of 40"}' --only message.id)
TYPO=$(plumbline chat post channel:$CHANNEL --text "Tset" --only message.id)
plumbline chat post ticket:$TICKET --text "Two paragraphs are enough."
```

## Previews

The current state of linked objects, and what can be done with each from here.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_previews` |
| Command line | `plumbline chat previews` |
| API | `POST /api/v1/ORGANIZATION/chat.previews` |

It takes:

| Field | Value | |
|---|---|---|
| `objects` | list of text | Such as `ticket:k3f9`. At most 100. |

It answers:

| Field | Value | |
|---|---|---|
| `cards` | list of {object, kind, title, state, tone, path, actions} | One for each object asked for, in the same order. Nothing, where you do not have access or there is no such object. |

```sh
plumbline chat previews ticket:$TICKET
```

## React

Adds your reaction to a message, or takes it back.

| Through | Call |
|---|---|
| MCP | `chat_react` |
| Command line | `plumbline chat react` |
| API | `POST /api/v1/ORGANIZATION/chat.react` |

It takes:

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `emoji` | text | An emoji, or one of the organization's own as `:shipit:`. |
| `on` | yes or no | Optional. False to take it back. |

```sh
plumbline chat react $MESSAGE 🎉
```

## Conversation

Messages of a channel, a thread, or the discussion of an object, oldest first. Without a block you get the newest.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_read` |
| Command line | `plumbline chat read` |
| API | `POST /api/v1/ORGANIZATION/chat.read` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text | `channel:…`, `thread:…` with the identifier of the message it is under, or an object such as `ticket:k3f9`. |
| `block` | number | Optional. Which 50 messages: block 0 has numbers 1 to 50. The newest, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | {id, name, channel, last, upto, follows, can_write, held, can_manage, keep_days, changed} |  |
| `block` | number |  |
| `messages` | list of {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} |  |
| `earlier` | yes or no | Whether there are earlier ones that are still kept. |
| `root` | {id, conversation, n, place, channel, by, at, text, automatic, workflow, route, client, run, asked_by, origin, urgent, edited_at, deleted_by, changed, files, objects, shows, part, repeats, repeated_in, decision, became, progress, pinned, hidden, author, attached, client_name, reactions, thread, private, original} | Optional. For a thread, the message it is under. |

```sh
plumbline chat read thread:$MESSAGE
plumbline chat read channel:$CHANNEL
plumbline chat read vulnerability:$REPORT
```

## Remove emoji

Removes one of the organization's own emoji. Where it was used, its name shows instead.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_remove_emoji` |
| Command line | `plumbline chat remove-emoji` |
| API | `POST /api/v1/ORGANIZATION/chat.remove_emoji` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |

```sh
plumbline chat remove-emoji shipit
```

## Remove from channel

Takes a member or a team out of a channel. What they wrote stays.

| Through | Call |
|---|---|
| MCP | `chat_remove_member` |
| Command line | `plumbline chat remove-member` |
| API | `POST /api/v1/ORGANIZATION/chat.remove_member` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `who` | {member}\|{team} |  |

```sh
plumbline chat remove-member $ROOM "{\"member\": \"$KIM\"}"
```

## How long messages are kept

How many days messages are kept in each kind of channel. A channel can have a shorter time of its own.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_retention` |
| Command line | `plumbline chat retention` |
| API | `POST /api/v1/ORGANIZATION/chat.retention` |

It answers:

| Field | Value | |
|---|---|---|
| `public` | number | Optional. |
| `private` | number | Optional. |
| `direct` | number | Optional. |

```sh
plumbline chat retention
```

## Save draft

Keeps what you are writing in a conversation, on all your devices. Nobody else sees it.

| Through | Call |
|---|---|
| MCP | `chat_save_draft` |
| Command line | `plumbline chat save-draft` |
| API | `POST /api/v1/ORGANIZATION/chat.save_draft` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `text` | text | Empty to throw the draft away. |

```sh
plumbline chat save-draft channel:$CHANNEL "Thank you all for"
```

## Save group

Creates a group of members to mention under one name, or changes who is in it.

| Through | Call |
|---|---|
| MCP | `chat_save_group` |
| Command line | `plumbline chat save-group` |
| API | `POST /api/v1/ORGANIZATION/chat.save_group` |

It takes:

| Field | Value | |
|---|---|---|
| `handle` | text | What to write after the @: lower-case letters, digits and dashes. |
| `name` | text |  |
| `members` | list of text |  |

It answers:

| Field | Value | |
|---|---|---|
| `handle` | text | What to write after the @. |
| `name` | text |  |
| `members` | list of text |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline chat save-group designers Designers $KIM
```

## Save section

Makes a section for some of your channels, or renames or moves one. Only you see it.

| Through | Call |
|---|---|
| MCP | `chat_save_section` |
| Command line | `plumbline chat save-section` |
| API | `POST /api/v1/ORGANIZATION/chat.save_section` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `section` | text | Optional. The section to rename. A new one, if left out. |
| `at` | number | Optional. Where it comes among your sections, counted from 0. At the end, if left out. |
| `channels` | list of text | Optional. Channels to put in it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |

```sh
plumbline chat save-section "This quarter" --section $SECTION --at 0
SECTION=$(plumbline chat save-section "This month" --channels $CHANNEL --only id)
```

## Send later

Sends a message at a time you choose. Whether you may write there is checked again then, and you are told if it could not be sent.

| Through | Call |
|---|---|
| MCP | `chat_schedule` |
| Command line | `plumbline chat schedule` |
| API | `POST /api/v1/ORGANIZATION/chat.schedule` |

It takes:

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `text` | text |  |
| `files` | list of text | Optional. |
| `at` | number | Milliseconds since 1970, up to a year from now. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `conversation` | text |  |
| `text` | text |  |
| `files` | list of text |  |
| `at` | number | Milliseconds since 1970. |
| `refused` | text | Optional. Why it could not be sent at that time. Schedule it again or cancel it. |

```sh
LATER=$(plumbline chat schedule channel:$CHANNEL "One month since the launch." $AT --only id)
```

## Scheduled

Your messages that wait for their time, and those that could not be sent.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_scheduled` |
| Command line | `plumbline chat scheduled` |
| API | `POST /api/v1/ORGANIZATION/chat.scheduled` |

It answers:

| Field | Value | |
|---|---|---|
| `messages` | list of {id, conversation, text, files, at, refused} |  |

```sh
plumbline chat scheduled
```

## Search messages

Messages you can read that have all of the words, newest first. Narrow it down by who wrote them, where, when, and what they have attached.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_search` |
| Command line | `plumbline chat search` |
| API | `POST /api/v1/ORGANIZATION/chat.search` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. |
| `by` | text | Optional. The member who wrote it. |
| `channel` | text | Optional. The channel it is in, threads included. |
| `from` | number | Optional. Written at or after this time. Milliseconds since 1970. |
| `to` | number | Optional. Written before this time. |
| `has` | file\|decision\|reaction\|link | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {message, place_name} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline chat search --text Friday --channel $CHANNEL
```

## Set quiet times

Sets your working hours, do not disturb, and whose urgent messages reach you all the same. What is held back arrives when you are back.

| Through | Call |
|---|---|
| MCP | `chat_set_quiet` |
| Command line | `plumbline chat set-quiet` |
| API | `POST /api/v1/ORGANIZATION/chat.set_quiet` |

It takes:

| Field | Value | |
|---|---|---|
| `hours` | {days, from, to, utc_offset} | Optional. When you work. Outside these hours, messages wait until you are back. Leave it out to be reached at any time. |
| `do_not_disturb_until` | number | Optional. Hold everything back until then. Milliseconds since 1970. |
| `urgent_from` | people\|nobody\|anyone | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `emoji` | text | Optional. |
| `text` | text | Optional. |
| `until` | number | Optional. When the status ends. Milliseconds since 1970. |
| `hours` | {days, from, to, utc_offset} | Optional. |
| `do_not_disturb_until` | number | Optional. Hold everything back until then. |
| `urgent_from` | people\|nobody\|anyone | Optional. Whose urgent messages reach them all the same. |

```sh
plumbline chat set-quiet --hours '{"days": [1, 2, 3, 4, 5], "from": 540, "to": 1020, "utc_offset": 0}' --urgent-from people
```

## Set how long messages are kept

Sets how many days messages are kept in public channels, private channels and direct messages. Older ones are removed for good. Discussions of tickets, pull requests and runs are kept as long as those are.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_set_retention` |
| Command line | `plumbline chat set-retention` |
| API | `POST /api/v1/ORGANIZATION/chat.set_retention` |

It takes:

| Field | Value | |
|---|---|---|
| `public` | number | Optional. |
| `private` | number | Optional. |
| `direct` | number | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `public` | number | Optional. |
| `private` | number | Optional. |
| `direct` | number | Optional. |

```sh
plumbline chat set-retention --direct 90
```

## Choose who is in a shared channel

Sets who of this organization is in a channel that another organization shares. Those left out lose access.

| Through | Call |
|---|---|
| MCP | `chat_set_shared_members` |
| Command line | `plumbline chat set-shared-members` |
| API | `POST /api/v1/ORGANIZATION/chat.set_shared_members` |

It takes:

| Field | Value | |
|---|---|---|
| `share` | text |  |
| `members` | list of text | All of them. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `host` | text | The address of the organization the channel belongs to. |
| `state` | open\|asking\|refused\|ended |  |
| `now` | {channel, name, purpose, archived, organization, keep_days} | Optional. Absent until the other organization answered. |
| `members` | list of {id, name, kind} | Who of this organization is in it. |
| `path` | text | Optional. Where it opens, if you are in it. |

```sh
plumbline chat set-shared-members $SHARE $KIM   # refused
```

## Set status

Tells others what you are doing, until a time you choose.

| Through | Call |
|---|---|
| MCP | `chat_set_status` |
| Command line | `plumbline chat set-status` |
| API | `POST /api/v1/ORGANIZATION/chat.set_status` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. Empty to clear the status. |
| `emoji` | text | Optional. |
| `until` | number | Optional. When it ends. Milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `emoji` | text | Optional. |
| `text` | text | Optional. |
| `until` | number | Optional. When the status ends. Milliseconds since 1970. |
| `hours` | {days, from, to, utc_offset} | Optional. |
| `do_not_disturb_until` | number | Optional. Hold everything back until then. |
| `urgent_from` | people\|nobody\|anyone | Optional. Whose urgent messages reach them all the same. |

```sh
plumbline chat set-status --emoji 🌴 --text "Back on Monday"
```

## Share with another organization

Offers a channel to another organization, through a link that works once. Its administrators choose who of their members joins. They see everything in the channel, also what was written before, and messages are kept for the shorter time of the two organizations.

| Through | Call |
|---|---|
| MCP | `chat_share_channel` |
| Command line | `plumbline chat share-channel` |
| API | `POST /api/v1/ORGANIZATION/chat.share_channel` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes into the link. Plumbline never sees the secret. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `channel` | text |  |
| `with` | text | Optional. The address of the organization it is shared with. Absent while nobody took up the offer. |
| `name` | text |  |
| `members` | list of {id, name, kind} | Who of theirs is in the channel. |
| `their_days` | number | Optional. The other organization's own setting. The shortest one counts. |
| `keep_days` | number | Optional. How long messages are kept now. |
| `by` | {id, name, kind} |  |

```sh
SHARE=$(plumbline chat share-channel $CHANNEL $HASH --only id)
```

## Channels of other organizations

Channels that other organizations share with this one: those you are in, or all of them if you manage the organization.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_shared` |
| Command line | `plumbline chat shared` |
| API | `POST /api/v1/ORGANIZATION/chat.shared` |

```sh
plumbline chat shared
```

## Follow in channel

Shows the discussion of a ticket, pull request or run as a thread in a channel. Replies in either place are the same messages. Only those with access to the object can read them.

| Through | Call |
|---|---|
| MCP | `chat_show_discussion` |
| Command line | `plumbline chat show-discussion` |
| API | `POST /api/v1/ORGANIZATION/chat.show_discussion` |

It takes:

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `object` | text | Such as `ticket:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `conversation` | text | `channel:…`, `thread:…`, or the object it is about. |
| `n` | number | Its place in the conversation, from 1. |
| `place` | text |  |
| `channel` | text | Optional. |
| `by` | text |  |
| `at` | number |  |
| `text` | text | Markdown. `@ada` mentions, and `ticket:k3f9` links. |
| `automatic` | yes or no | It was written by an agent, a workflow or a connected program, not by a person on screen. |
| `workflow` | yes or no | Optional. A step of a workflow posted it, in the name of whoever owns the workflow. |
| `route` | text | Optional. How it got here, unless it was written in the web app: `mcp`, `api`, `cli`, or `run`. |
| `client` | text | Optional. The program that wrote it for them. It is shown as posted by that program. |
| `run` | text | Optional. The run it came from. |
| `asked_by` | text | Optional. The person an agent wrote it for. |
| `origin` | {hash, untrusted} | Where the text came from, and whether agents may rely on it. |
| `urgent` | yes or no | Optional. |
| `edited_at` | number | Optional. |
| `deleted_by` | text | Optional. Who deleted it. Its text and files are gone. |
| `changed` | number | The log position of its newest change, counting reactions and replies. |
| `files` | list of text | Optional. Identifiers of files. Read them with `files.get`. |
| `objects` | list of text | Optional. Objects the text links to. |
| `shows` | text | Optional. It is here because this object's discussion is followed here. Its thread is that discussion. |
| `part` | text | Optional. The part of the object it is about, such as `pull:12#line-3`. Whoever owns the object keeps what that means. |
| `repeats` | text | Optional. This only repeats a reply from a thread, which has this identifier. |
| `repeated_in` | text | Optional. For a reply that was also sent to the channel: the message that repeats it there. |
| `decision` | text | Optional. |
| `became` | list of text | Optional. What was made from it, such as a ticket. |
| `progress` | {state, note} | Optional. |
| `pinned` | yes or no | Optional. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline chat show-discussion $CHANNEL ticket:$TICKET
```

## Your status

Your own status, working hours, and do not disturb.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_status` |
| Command line | `plumbline chat status` |
| API | `POST /api/v1/ORGANIZATION/chat.status` |

It answers:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `emoji` | text | Optional. |
| `text` | text | Optional. |
| `until` | number | Optional. When the status ends. Milliseconds since 1970. |
| `hours` | {days, from, to, utc_offset} | Optional. |
| `do_not_disturb_until` | number | Optional. Hold everything back until then. |
| `urgent_from` | people\|nobody\|anyone | Optional. Whose urgent messages reach them all the same. |

```sh
plumbline chat status
```

## Stop sharing

Ends the sharing of a channel with another organization, or takes back the offer. Its members lose access at once. What they wrote stays.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `chat_stop_sharing` |
| Command line | `plumbline chat stop-sharing` |
| API | `POST /api/v1/ORGANIZATION/chat.stop_sharing` |

It takes:

| Field | Value | |
|---|---|---|
| `share` | text |  |

```sh
plumbline chat stop-sharing $SHARE
```

## Unread

Everything you have not read, in one place, by conversation.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `chat_unread` |
| Command line | `plumbline chat unread` |
| API | `POST /api/v1/ORGANIZATION/chat.unread` |

It takes:

| Field | Value | |
|---|---|---|
| `threads_only` | yes or no | Optional. Only threads and discussions you follow. |

It answers:

| Field | Value | |
|---|---|---|
| `conversations` | list of {about, messages, count, for_you, aside, from_agents} |  |

```sh
plumbline chat unread
```

## Do not send

Takes back a message that waits for its time. You get its text back.

| Through | Call |
|---|---|
| MCP | `chat_unschedule` |
| Command line | `plumbline chat unschedule` |
| API | `POST /api/v1/ORGANIZATION/chat.unschedule` |

It takes:

| Field | Value | |
|---|---|---|
| `id` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `conversation` | text |  |
| `text` | text |  |
| `files` | list of text |  |
| `at` | number | Milliseconds since 1970. |
| `refused` | text | Optional. Why it could not be sent at that time. Schedule it again or cancel it. |

```sh
plumbline chat unschedule $LATER
```
