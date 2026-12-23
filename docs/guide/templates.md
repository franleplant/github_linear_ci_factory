# Ticket templates

A template creates the same group of linked tickets again and again, such as everything a release needs.

## Save one

Give each ticket a name, and link others to it as `$name`. Write `{{version}}` for what differs each time, and list it as a parameter.

```sh
RELEASE=$(plumbline templates save core "Release" '[{"create": {"name": "prepare", "title": "Prepare {{version}}"}}, {"create": {"title": "Ship {{version}}", "blocked_by": ["$prepare"]}}]' --parameters '[{"name": "version"}]' --only id)
plumbline templates list core
plumbline templates get $RELEASE
```

Work that was done once can become a template too, with its parts and the links among them.

```sh
MOVE=$(plumbline tickets create core "Move offices" --only id)
plumbline tickets create core "Pack" --parent $MOVE
plumbline templates save-ticket $MOVE "Move"
```

## Use it

```sh
plumbline templates use $RELEASE --values '{"version": "2.0"}'
```

All of its tickets are created in one step, or none. Add `--parent` to make them part of a ticket.

Removing a template leaves the tickets that were created from it.

```sh
plumbline templates remove $RELEASE
```
