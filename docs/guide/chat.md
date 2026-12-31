# Chat

People and agents talk in channels, in threads under a message, and in the discussion that every ticket, pull request, run and proposal has. All of it is one place: a link to a message works everywhere, and work that starts in a conversation stays connected to it.

## Talk in a channel

```sh
CHANNEL=$(plumbline chat create-channel launch --purpose "Everything about the launch" --teams core --only id)
MESSAGE=$(plumbline chat post channel:$CHANNEL --text "We launch on **Thursday**." --only message.id)
plumbline chat read channel:$CHANNEL
plumbline chat post thread:$MESSAGE --text "The page is ready to read."
plumbline chat read thread:$MESSAGE
```

Text is Markdown. `@ada` mentions someone, `@member:` and an identifier does so without doubt, and `ticket:k3f9` shows the ticket with its state. The answer to a post says who was mentioned but cannot read there.

The name of a conversation is `channel:` or `thread:` and an identifier, or the object that it is about:

```sh
TICKET=$(plumbline tickets create core "Write the announcement" --only id)
plumbline chat post ticket:$TICKET --text "Two paragraphs are enough."
plumbline chat linked ticket:$TICKET
plumbline chat previews ticket:$TICKET
```

A channel can follow the discussion of an object. Whoever answers there answers in the one discussion.

```sh
plumbline chat show-discussion $CHANNEL ticket:$TICKET
```

Correct, delete, react to or pin a message:

```sh
plumbline chat edit $MESSAGE --text "We launch on **Friday**."
plumbline chat react $MESSAGE 🎉
plumbline chat pin $MESSAGE --pinned
plumbline chat pinned channel:$CHANNEL
plumbline chat get $MESSAGE
TYPO=$(plumbline chat post channel:$CHANNEL --text "Tset" --only message.id)
plumbline chat delete $TYPO
```

## Turn talk into work

A message, or its whole thread, becomes a ticket or a document of a team. Each links to the other.

```sh
plumbline chat make-ticket $MESSAGE core --title "Move the launch to Friday" --with-thread
plumbline chat make-document $MESSAGE core --title "How we launch"
```

What someone from outside the organization wrote stays marked as untrusted in what is made from it, so agents do not take it for an instruction.

## Keep up

Read state is the same on all your devices. After a break, ask what you missed instead of reading everything.

```sh
plumbline chat overview
plumbline chat unread
plumbline chat mentions
plumbline chat catch-up channel:$CHANNEL --since 0
plumbline chat mark-read channel:$CHANNEL
plumbline chat mark-unread $MESSAGE
plumbline chat search --text Friday --channel $CHANNEL
```

`chat unread` gives at most 20 messages of each conversation. What names you comes before what other people wrote, and that before what agents wrote. `aside` says which of them agents wrote for nobody in particular, and `from_agents` how many of those there are in all.

A question to you is settled once you answer under it, or once you say that you have read that one message. The rest of the channel stays unread.

```sh
plumbline chat mark-read channel:$CHANNEL --message $MESSAGE
```

A program that keeps a conversation up to date asks for changes from the position it has. It gets each change once, however often the connection drops.

```sh
AT=$(plumbline chat changes channel:$CHANNEL 0 --only at)
plumbline chat changes channel:$CHANNEL $AT
```

Say when you want to be reached. Messages wait until then, and urgent ones get through only from those you choose.

```sh
plumbline chat set-status --emoji 🌴 --text "Back on Monday"
plumbline chat set-quiet --hours '{"days": [1, 2, 3, 4, 5], "from": 540, "to": 1020, "utc_offset": 0}' --urgent-from people
plumbline chat status
plumbline chat mute-channel $CHANNEL --muted false --bots-muted
plumbline chat follow thread:$MESSAGE true
```

Write now and send later:

```sh
plumbline chat save-draft channel:$CHANNEL "Thank you all for"
plumbline chat drafts
AT=$(date -d "30 days" +%s000)
LATER=$(plumbline chat schedule channel:$CHANNEL "One month since the launch." $AT --only id)
plumbline chat scheduled
plumbline chat unschedule $LATER
```

## Talk with agents

Mention an agent, and it starts to work. One message says how far it is, and becomes its answer. It works with your access and no more, and says only what everyone who can read the conversation may know. To start one directly, see [Agents](agents.md).

An agent at work on a ticket reads what you write there, or in the discussion of its run, before it goes on. You do not have to name it. If you name someone else, the message is for them and the agent is not told. This holds for whoever may steer it: the person who gave it the work, whoever answers for it, and whoever manages the place. If you name it there, it answers in the thread, and no second task begins. If you may not steer it, naming it begins a task of your own. Comments on a pull request reach the agent that wrote it only if they name it. So does what a program, a token or the command line writes, and it steers the agent, or gives it work, only as far as its own access goes.

The line below the box says which agents read what you write, and whether they read your last message. From here it says who is at work:

```sh
plumbline chat hears channel:$CHANNEL
```

Whoever answers for an agent reads every direct message and private channel that the agent is in. Everyone there sees that before they write.

```sh
HELPER=$(plumbline access add-member Helper agent --about "Answers questions" --only id)
plumbline chat open-direct $HELPER
```

An agent or program that works for longer posts one message and changes it, instead of many:

```sh
WORK=$(plumbline chat post channel:$CHANNEL --text "Checking every link on the page." --progress '{"state": "working", "note": "12 of 40"}' --only message.id)
plumbline chat edit $WORK --text "Every link works." --progress '{"state": "done", "note": ""}'
```

## Keep many channels in order

Find channels by name or by what they are for, and see which you are in:

```sh
plumbline chat channels --text launch
plumbline chat channels --joined
```

Put yours into sections and mark favorites. Only you see this order. Several channels are changed at once, and all of them change or none does.

```sh
NOISE=$(plumbline chat create-channel noise --only id)
SECTION=$(plumbline chat save-section "This month" --channels $CHANNEL --only id)
plumbline chat arrange-channels --channels $CHANNEL --channels $NOISE --favorite
plumbline chat mute-channels $NOISE --muted
plumbline chat save-section "This quarter" --section $SECTION --at 0
plumbline chat delete-section $SECTION
```

`chat overview` says `unread_since` for a channel where something has waited for you for over a month. Leave those together, or say that you want to stay, and it is not suggested again for three months. The answer to leaving names each channel that you are still in, such as one that your team is in.

```sh
plumbline chat keep-channels $CHANNEL
plumbline chat leave-channels $NOISE
```

## Look after channels

A private channel is seen only by those invited, and not even by the owners of the organization.

```sh
plumbline chat channels
ROOM=$(plumbline chat create-channel prices --private --only id)
KIM=$(plumbline access add-member Kim person --only id)
plumbline chat add-members $ROOM --members $KIM
plumbline chat channel $ROOM
plumbline chat remove-member $ROOM "{\"member\": \"$KIM\"}"
plumbline chat edit-channel $CHANNEL --topic "Friday, 10:00" --keep-days 365
OLD=$(plumbline chat create-channel old-plans --only id)
plumbline chat leave-channel $OLD
plumbline chat join-channel $OLD
plumbline chat archive-channel $OLD true
```

A group is several people under one name to mention. An organization can have emoji of its own.

```sh
plumbline chat save-group designers Designers $KIM
plumbline chat groups
plumbline chat delete-group designers
plumbline chat add-emoji shipit iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==
plumbline chat emoji
plumbline chat remove-emoji shipit
```

Messages can go after a time, by kind of conversation. Where a channel has a time of its own, the shorter one counts.

```sh
plumbline chat set-retention --direct 90
plumbline chat retention
```

## Share a channel with another organization

You make a code from a secret that Plumbline never sees, and give them the code: the address of your organization, the identifier of the offer, and the secret, with a slash between them.

```sh
SECRET=$(openssl rand -hex 32)
HASH=$(printf %s $SECRET | openssl dgst -sha256 -r | cut -d " " -f 1)
SHARE=$(plumbline chat share-channel $CHANNEL $HASH --only id)
```

They enter it in their chat settings, or connect in their own organization. They alone decide who of theirs is in it. These belong to them, so they are refused in the organization that shares:

```sh
plumbline chat connect-channel acme $SHARE $HASH   # refused
plumbline chat set-shared-members $SHARE $KIM   # refused
plumbline chat disconnect-channel $SHARE   # refused
```

`chat shared` lists the channels of others that you connected. Either side can end the sharing. Of all the times for keeping messages, the shortest counts for both.

```sh
plumbline chat shared
plumbline chat stop-sharing $SHARE
```
