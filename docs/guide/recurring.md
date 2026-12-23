# Repeating tickets

Work that comes back, such as a monthly review, can create its own ticket each time.

## Repeat a ticket

Say how often: every so many `days`, on some days of the week, or on a day of the month. Monday is 0.

```sh
BACKUP=$(plumbline recurring save core "Try the backup" '{"months": {"every": 1, "day": 1}}' --only id)
plumbline recurring save core "Read the messages of the weekend" '{"weeks": {"every": 1, "on": [0]}}' --wait
plumbline recurring save core "Water the plants" '{"days": 3}' --set '{"labels": ["office"], "estimate": 1}'
```

With `--wait`, a time is skipped while the ticket before is still open, so they do not pile up. `--set` gives each ticket whatever else a ticket can say. If a month is shorter than the day you name, the last day counts.

## See and change

```sh
plumbline recurring list core
plumbline recurring get $BACKUP
plumbline recurring save core "Try the backup" '{"months": {"every": 3, "day": 1}}' --schedule $BACKUP
plumbline recurring save core "Try the backup" '{"months": {"every": 3, "day": 1}}' --schedule $BACKUP --paused
```

The tickets that were created stay when you stop.

```sh
plumbline recurring remove $BACKUP
```
