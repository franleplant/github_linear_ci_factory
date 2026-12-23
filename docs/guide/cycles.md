# Cycles

A team can plan its work in cycles of a few weeks. Plumbline starts and ends them by itself, and what is unfinished goes on to the next one.

## Turn them on

Cycles are part of [how a team works](teams.md). Say how many weeks each lasts and a day on which one begins. If you like, say how much fits.

```sh
plumbline teams set-workflow --team core --cycles '{"first_day": "2026-01-05", "weeks": 2, "capacity": 20}'
plumbline cycles list core
```

The current cycle is there at once, and so are the next ones, so work can be planned ahead. The first is `core-1`, then `core-2`, and so on. What you send replaces the whole workflow, so include the rest of it if you changed it before.

## Plan work

Put a ticket in a cycle when you create it, or later.

```sh
plumbline tickets create core "Send receipts by email" --estimate 3 --cycle core-1
LATER=$(plumbline tickets create core "Send receipts by text message" --estimate 5 --only id)
plumbline tickets update $LATER --cycle core-2
```

## See how it is going

```sh
plumbline cycles get core-1
plumbline tickets list --team core --filter '{"cycle": "core-1"}'
```

`planned` is all of the work in it and `finished_work` is what is done, both in estimates. A ticket without an estimate counts as 1. When more is planned than the capacity, nothing is refused. It only shows.

When a cycle ends, its open tickets move to the next, and each remembers how many times that has happened.
