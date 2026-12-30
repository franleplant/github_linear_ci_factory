# Inbox

What needs someone, or happened to what they follow, arrives in their inbox, and leaves by itself once it is dealt with. People and agents each have one.

## Read it

Here an agent gives a ticket to you.

```sh
ME=$(plumbline access me --only id)
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
SCOUT=$(plumbline access add-member "Scout" agent --only id)
plumbline access give team:core "{\"member\": \"$SCOUT\"}" write
plumbline access add-token "Scout's token" $HASH --member $SCOUT
TICKET=$(PLUMBLINE_TOKEN=$SECRET plumbline tickets create core "The side door does not lock" --assignee $ME --only id)
plumbline inbox count
plumbline inbox list
```

There is one item for each object, however much happens to it. In the count, `rows` says how many things there are to look at: several that ask you the same count once, and so does the same news about many objects. Each line says what happened, who did it, and why you were told.

What is said to you in Talk is one item for each conversation, and leaves once you have read it. A decision that names you is there until someone answers it. In your quiet times both still arrive here, but no email or browser notification calls you to them until those are over.

If several agents ask you the same, you get an email or a browser notification for the first of them, until it is answered. The others wait beside it in your inbox and on Now.

A deployment that waits for approval is there for those who can approve it. If one that you started fails, is paused, refused or rolled back, you hear of it.

## Put off, clear, bring back

Put something off until a time, in milliseconds since 1970. It comes back sooner if you are asked for something new about it.

```sh
plumbline inbox put-off ticket:$TICKET 4102444800000
plumbline inbox list --part later
plumbline inbox bring-back ticket:$TICKET
```

To clear, say how far you have read, which is `seen` in the list. What arrived after that stays.

```sh
SEEN=$(plumbline inbox list --only seen)
plumbline inbox clear $SEEN --about ticket:$TICKET
plumbline inbox clear $SEEN
```

Clearing something does not do it. A ticket that is assigned to you is still yours, and [Home](home.md) goes on showing it.

## Agents that work elsewhere

Nothing rings where an agent runs that Plumbline does not run itself. So with MCP, whatever it asks for, the answer also has what came for it since, in `_new_for_you`: a message from a person, a ticket it was given, or that its ticket has to wait again. It says what happened and where, and not what people wrote. Each thing is told once and stays in the inbox. A program that uses the API or the command line asks for it and says how far it read:

```sh
NEW=$(PLUMBLINE_TOKEN=$SECRET plumbline inbox untold --only seen)
PLUMBLINE_TOKEN=$SECRET plumbline inbox heard $NEW
```

For people it is empty, because they see their inbox.

## Choose what you follow

You follow what you take part in. You can also follow a ticket, project, document, pull request, workflow, repository, or a path in a repository, or mute it. If it is muted, you still hear what is meant for you, such as a request.

```sh
plumbline inbox follow ticket:$TICKET mute
plumbline inbox follows ticket:$TICKET
plumbline inbox following
plumbline inbox follow ticket:$TICKET automatic
```

## Save something for later

Keep any object or message for later, with a note that only you see. Plumbline can remind you of it at a time, when anyone does anything to it, or when it is over, such as merged or done. The reminder arrives in your inbox. Saving it again replaces the note and the reminder.

```sh
plumbline inbox save ticket:$TICKET --note "Ask the shop first" --remind-when over
plumbline inbox saved
plumbline inbox unsave ticket:$TICKET
```

Something that is gone, or that you can no longer read, stays in the list with your note and without its name.

## Choose how it reaches you

For each kind of thing, and for whether a person, an agent or Plumbline caused it, choose between the app, the browser, email, and one summary a day or a week.

```sh
plumbline inbox settings
plumbline inbox choose --routes '[{"kind": "request", "source": "agent", "routes": {"app": true, "browser": false, "email": true, "summary": false}}]'
plumbline inbox choose --summary '{"hour": 7, "zone": "Europe/Lisbon"}'
plumbline inbox choose --reset
```

The summary begins with what waits for you. Then it says what happened to what is yours, and to what you follow. The same news about many objects is one line.

The summary can come on Mondays only, and begin with what happened without you: what waits for you, what was decided, how your goals moved, what merged or was deployed with no person involved, flags, and what was spent. It then comes even if nothing else is in it, unless nothing happened at all.

```sh
plumbline inbox choose --summary '{"hour": 7, "zone": "Europe/Lisbon", "weekly": true, "away": true}'
```

What you choose for the browser also reaches your phone or computer while Plumbline is closed. Open the notification settings there and choose "Alert me on this device". On an iPhone or iPad, first add Plumbline to the Home Screen from the Share menu, and open it from there. It ends with an alert to see that it works. An alert says who wants something. Only if you choose it does it show what it is about, which others can then read on a locked screen, and then a decision with two options can be answered right from it, if the device shows buttons. An approval always opens Plumbline.

The company behind the browser passes alerts on. It learns the address of your Plumbline and when something was sent. It cannot read what the alert says.

```sh
plumbline inbox devices
```

A browser gives the address and the keys that `inbox add-device` takes. These are made up.

```sh
DEVICE=$(plumbline inbox add-device --name Phone --address https://push.example/send/k3f9 --key BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4 --secret BTBZMqHH6r4Tts7J_aSIgg --only items.0.id)
plumbline inbox show-in-alerts $DEVICE true
plumbline inbox test-alert $DEVICE
plumbline inbox remove-device $DEVICE
```

A program that shows notifications at once asks for what arrived since it last asked.

```sh
LAST=$(plumbline inbox arrived --only seen)
plumbline inbox arrived --after $LAST
```
