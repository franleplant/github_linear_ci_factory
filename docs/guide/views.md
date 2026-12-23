# Views

A view is a way of looking at tickets: which ones, in what groups, in what order, and drawn how. Look once, or save it for yourself or your team.

```sh
plumbline tickets create core "Publish the price list" --priority 1
FIRST=$(plumbline tickets create core "Agree on prices" --estimate 2 --only id)
plumbline tickets create core "Print the price list" --blocked-by $FIRST
```

## Look at tickets

```sh
plumbline views show --look '{"teams": ["core"], "group": "status", "sort": "due"}'
plumbline views show --look '{"filter": {"assignee": "me", "ready": true}}'
```

Leave `teams` out to look in every team that you can read. `closed_days` also shows what was closed in that many past days. The groups are `status`, `assignee`, `priority`, `type`, `label`, `project`, `milestone`, `cycle`, `parent`, or `team`.

## Save it

```sh
VIEW=$(plumbline views save "Core by status" '{"teams": ["core"], "layout": "board", "group": "status"}' --share-with core --only id)
plumbline views list
plumbline views get $VIEW
plumbline views show --view $VIEW
```

`layout` says how it is drawn on screen: as a `list`, a `board`, a `timeline`, or a `graph`. Without `--share-with`, only you see the view. A shared view never shows anyone a ticket that they may not read.

To change a view, save it again with its identifier. Pin the ones you use most, and they come first for you.

```sh
plumbline views save "Core, most urgent first" '{"teams": ["core"], "layout": "board", "group": "priority"}' --share-with core --view $VIEW
plumbline views pin $VIEW --pinned
```

## See what holds up what

```sh
plumbline views graph --look '{"teams": ["core"]}'
```

The answer has every open ticket that fits, what each waits on, and what finishing it makes ready. `chain` is the longest line of work that is left. Its first ticket is the one to start with, because nothing shortens the whole more.

## Remove it

This removes a shared view for the whole team. The tickets stay as they are.

```sh
plumbline views remove $VIEW
```
