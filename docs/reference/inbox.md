<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: inbox

Everything that can be done with inbox. [The guide](../guide/inbox.md) explains how it fits together.

## Alert me in this browser

Alerts you in a browser or on a phone while Plumbline is closed, about what you chose for the browser in the notification settings. The browser gives the address and the keys. Adding the same one again renews it.

| Through | Call |
|---|---|
| MCP | `inbox_add_device` |
| Command line | `plumbline inbox add-device` |
| API | `POST /api/v1/ORGANIZATION/inbox.add_device` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | What to call it, such as `Phone`. |
| `address` | text | The `endpoint` of the browser's push subscription. It starts with `https://`. |
| `key` | text | Its key `p256dh`, in base64url. |
| `secret` | text | Its secret `auth`, in base64url. |
| `whole` | yes or no | Optional. Show there what an alert is about, also on a locked screen, and let a decision be answered from it. Without this, an alert says only what kind of thing it is and whose doing. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, added, whole} | Added first, first. |
| `public_key` | text | Optional. What a browser is given to accept alerts from here. Absent if this installation sends none. |

```sh
DEVICE=$(plumbline inbox add-device --name Phone --address https://push.example/send/k3f9 --key BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4 --secret BTBZMqHH6r4Tts7J_aSIgg --only items.0.id)
```

## What just arrived

What arrived since the last time that you chose to be shown by your browser. For a program that shows it at once.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_arrived` |
| Command line | `plumbline inbox arrived` |
| API | `POST /api/v1/ORGANIZATION/inbox.arrived` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | number | Optional. `seen` from the last time. Left out at first, which returns nothing but `seen`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, what, kind, by, seq} | Oldest first, from the last ten minutes at most. |
| `seen` | number |  |

```sh
plumbline inbox arrived --after $LAST
LAST=$(plumbline inbox arrived --only seen)
```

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

## Change notification settings

Chooses what reaches you in the app, in the browser, by email and in the summary, when that summary is sent and whether it begins with what happened while you were away, and whether taking part in something follows it.

| Through | Call |
|---|---|
| MCP | `inbox_choose` |
| Command line | `plumbline inbox choose` |
| API | `POST /api/v1/ORGANIZATION/inbox.choose` |

It takes:

| Field | Value | |
|---|---|---|
| `routes` | list of {kind, source, routes} | Optional. The ways to change. Those left out stay as they are. |
| `reset` | yes or no | Optional. Forget every way chosen before, and then change `routes`. |
| `follow_by_taking_part` | yes or no | Optional. Whether taking part in something follows it from now on. |
| `summary` | {hour, zone, weekly, away} | Optional. When the summary goes out, and what is in it. |

It answers:

| Field | Value | |
|---|---|---|
| `routes` | list of {kind, source, routes, chosen} | One for each kind and source. |
| `follow_by_taking_part` | yes or no | Taking part in something follows it. |
| `summary` | {hour, zone, weekly, away} |  |
| `next_summary` | number | Optional. When the next summary goes out, in milliseconds since 1970. Absent if there is nothing in it yet. |

```sh
plumbline inbox choose --summary '{"hour": 7, "zone": "Europe/Lisbon", "weekly": true, "away": true}'
plumbline inbox choose --reset
plumbline inbox choose --summary '{"hour": 7, "zone": "Europe/Lisbon"}'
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
plumbline inbox clear $SEEN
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
| `rows` | number | Optional. How many things there are to look at. Items that ask the same count once, and so does the same thing that happened to at least three objects. |
| `waiting_rows` | number | Optional. How many of those wait for you to do something. |

```sh
plumbline inbox count
```

## Browsers that alert you

The browsers and phones that alert you while Plumbline is closed, about what you chose for the browser in the notification settings.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_devices` |
| Command line | `plumbline inbox devices` |
| API | `POST /api/v1/ORGANIZATION/inbox.devices` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, added, whole} | Added first, first. |
| `public_key` | text | Optional. What a browser is given to accept alerts from here. Absent if this installation sends none. |

```sh
plumbline inbox devices
```

## Follow or mute

Chooses what you hear of a ticket, project, document, pull request, workflow, repository, or a path in a repository. What was chosen nearest to an object counts: the object itself, then what it is in.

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
plumbline inbox follow ticket:$TICKET mute
```

## What you follow

Everything you follow, muted, or chose not to follow, and what taking part made you follow. The latest comes first.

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

## Say what you were told

Says that you read what `inbox.untold` had, so that it is not told again. It stays in your inbox. Answers with what came since. With MCP this happens by itself.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `inbox_heard` |
| Command line | `plumbline inbox heard` |
| API | `POST /api/v1/ORGANIZATION/inbox.heard` |

It takes:

| Field | Value | |
|---|---|---|
| `seen` | number | `seen` of `inbox.untold` as you read it. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, what, by, name, answers_for_you, at} | Newest first. |
| `more` | number | How much more is new, and only in `inbox.list`. |
| `seen` | number | Give this to `inbox.heard` once you read them. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline inbox heard $NEW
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
| `items` | list of {about, title, notifications, part, at, until, done, by_hand, same_as, alike_to} | Newest first. Those put off: soonest first. |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |
| `seen` | number | Pass it on when clearing, so that what arrives after you read this is not cleared with it. |

```sh
SEEN=$(plumbline inbox list --only seen)
plumbline inbox list --part later
plumbline inbox list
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
plumbline inbox put-off ticket:$TICKET 4102444800000
```

## Stop alerts in a browser

Stops the alerts in one of your browsers or phones, such as one you no longer have.

| Through | Call |
|---|---|
| MCP | `inbox_remove_device` |
| Command line | `plumbline inbox remove-device` |
| API | `POST /api/v1/ORGANIZATION/inbox.remove_device` |

It takes:

| Field | Value | |
|---|---|---|
| `device` | text | From `inbox.devices`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, added, whole} | Added first, first. |
| `public_key` | text | Optional. What a browser is given to accept alerts from here. Absent if this installation sends none. |

```sh
plumbline inbox remove-device $DEVICE
```

## Save for later

Keeps any object or message for later, with a note that only you see. Reminds you of it in your inbox at a time, when anything happens to it, or when it is over. Saving it again replaces the note and the reminder.

| Through | Call |
|---|---|
| MCP | `inbox_save` |
| Command line | `plumbline inbox save` |
| API | `POST /api/v1/ORGANIZATION/inbox.save` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Any object, such as `ticket:k3f9`, `pull:12` or `message:k3f9`. |
| `note` | text | Optional. For yourself. Nobody else sees it. |
| `remind_at` | number | Optional. Remind me then, in milliseconds since 1970. |
| `remind_when` | changes\|over | Optional. Remind me when this happens. With `remind_at` too, both remind you. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text | The object, such as `pull:12`. |
| `title` | text | Optional. What it is called now. Absent if it is gone or you can no longer read it. |
| `note` | text | Your own note. |
| `at` | number | Milliseconds since 1970, as the times below. |
| `remind_at` | number | Optional. |
| `remind_when` | changes\|over | Optional. |
| `reminded` | number | Optional. When you were last reminded. |

```sh
plumbline inbox save ticket:$TICKET --note "Ask the shop first" --remind-when over
```

## Saved

What you saved for later, newest first, with your notes and when you will be reminded.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_saved` |
| Command line | `plumbline inbox saved` |
| API | `POST /api/v1/ORGANIZATION/inbox.saved` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | Optional. Only this object, such as `pull:12`. |
| `after` | text | Optional. `next` from the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, title, note, at, remind_at, remind_when, reminded} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline inbox saved
```

## Notification settings

What reaches you in the app, in the browser, by email and in the daily summary, for each kind of thing and whoever caused it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `inbox_settings` |
| Command line | `plumbline inbox settings` |
| API | `POST /api/v1/ORGANIZATION/inbox.settings` |

It answers:

| Field | Value | |
|---|---|---|
| `routes` | list of {kind, source, routes, chosen} | One for each kind and source. |
| `follow_by_taking_part` | yes or no | Taking part in something follows it. |
| `summary` | {hour, zone, weekly, away} |  |
| `next_summary` | number | Optional. When the next summary goes out, in milliseconds since 1970. Absent if there is nothing in it yet. |

```sh
plumbline inbox settings
```

## Choose what alerts show

Chooses whether alerts in one of your browsers or phones show what they are about, which others can then read on a locked screen. If not, they say only what kind of thing it is and whose doing.

| Through | Call |
|---|---|
| MCP | `inbox_show_in_alerts` |
| Command line | `plumbline inbox show-in-alerts` |
| API | `POST /api/v1/ORGANIZATION/inbox.show_in_alerts` |

It takes:

| Field | Value | |
|---|---|---|
| `device` | text | From `inbox.devices`. |
| `whole` | yes or no | Whether alerts there show what they are about. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, added, whole} | Added first, first. |
| `public_key` | text | Optional. What a browser is given to accept alerts from here. Absent if this installation sends none. |

```sh
plumbline inbox show-in-alerts $DEVICE true
```

## Send a test alert

Sends an alert to one of your browsers or phones, to see whether it arrives.

| Through | Call |
|---|---|
| MCP | `inbox_test_alert` |
| Command line | `plumbline inbox test-alert` |
| API | `POST /api/v1/ORGANIZATION/inbox.test_alert` |

It takes:

| Field | Value | |
|---|---|---|
| `device` | text | From `inbox.devices`. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text | The browser that it was sent to. |

```sh
plumbline inbox test-alert $DEVICE
```

## Do not keep

Takes something off what you saved, with its note and its reminder.

| Through | Call |
|---|---|
| MCP | `inbox_unsave` |
| Command line | `plumbline inbox unsave` |
| API | `POST /api/v1/ORGANIZATION/inbox.unsave` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | The object, such as `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `about` | text |  |

```sh
plumbline inbox unsave ticket:$TICKET
```

## What you were not told yet

What came into your inbox and is meant for you, and that you have not said you heard: a message from a person, a ticket that you were given or that has to wait again. For agents, and empty for people. With MCP it comes with the next answer by itself.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `inbox_untold` |
| Command line | `plumbline inbox untold` |
| API | `POST /api/v1/ORGANIZATION/inbox.untold` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {about, what, by, name, answers_for_you, at} | Newest first. |
| `more` | number | How much more is new, and only in `inbox.list`. |
| `seen` | number | Give this to `inbox.heard` once you read them. |

```sh
NEW=$(PLUMBLINE_TOKEN=$SECRET plumbline inbox untold --only seen)
```
