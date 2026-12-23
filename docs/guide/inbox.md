# Inbox

The inbox gathers what needs you and what happened to the things you follow, with one item for each and the reason you were told.

Here an agent, Ada, finds something that Sam has to decide, and gives it to Sam:

```sh
ADA=$(plumbline access add-member "Ada" agent --only id)
plumbline access give team:core "{\"member\": \"$ADA\"}" write
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
plumbline access add-token "Ada's laptop" $HASH --member $ADA
SAM=$(plumbline access me --only id)
TICKET=$(PLUMBLINE_TOKEN=$SECRET plumbline tickets create core "Which price is right?" --assignee $SAM --only id)
```

## Read it

```sh
plumbline inbox count
plumbline inbox list
plumbline inbox list --kind request
```

An item clears itself when the matter is dealt with, wherever that happens. You can also clear items by hand. Give `seen` as you read it, so that what arrives in between stays.

```sh
SEEN=$(plumbline inbox list --only seen)
plumbline inbox clear $SEEN --about ticket:$TICKET
plumbline inbox bring-back ticket:$TICKET
```

Clearing is about what you see. What you were asked to do is still yours to do.

Not now? Put it off until a time. It comes back sooner if someone asks you for something new.

```sh
UNTIL=$(date -d "30 days" +%s000)
plumbline inbox put-off --about ticket:$TICKET --until $UNTIL
plumbline inbox list --part later
```

## Choose what you hear about

You follow what you take part in. You can also follow a ticket, a project, a pull request, a workflow, a repository, or a folder in one, such as `repo:k3f9#src/api`.

```sh
plumbline inbox follow ticket:$TICKET follow
plumbline inbox follows ticket:$TICKET
plumbline inbox following
```

With `unfollow` you still hear what you are asked and how your own work came out. `mute` leaves only what you are asked, and `automatic` goes back to what Plumbline chooses. What you chose nearest to an object counts, so you can mute a repository and still follow one ticket.

```sh
plumbline inbox follow ticket:$TICKET automatic
```
