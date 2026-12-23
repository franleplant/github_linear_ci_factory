# Activity

Everything that happens in an organization is kept in order, with who did it and how they were connected.

## What happened lately

```sh
plumbline activity list
plumbline activity list --kinds team. --limit 10
```

A kind that ends in a dot stands for all that start with it. [The reference of events](../reference/events.md) lists every kind.

## The history of one object

```sh
TICKET=$(plumbline tickets create core "Update the logo" --only id)
plumbline tickets claim $TICKET
plumbline activity list --subject ticket:$TICKET
```

## Catch up without missing anything

Each answer says how far it `reached`. Ask again with that number, a minute or a month later, and you get what happened in between, oldest first.

```sh
SEEN=$(plumbline activity list --only reached)
plumbline activity list --after $SEEN
```

To be told at once, an agent can follow a view with `subscriptions/listen`, as [Connect an agent](connect.md) shows, a program can use the [HTTP API](api.md), and a terminal has `plumbline follow`. To have another service told, see [Outgoing web requests](outgoing.md).
