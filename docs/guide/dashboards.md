# Dashboards

A dashboard puts chosen numbers and lists on one page: tickets, finished work, projects, runs, cost, evidence and merge queues. Each reader sees only what they may read, so sharing one gives nobody more to see.

## Make one

```sh
BOARD=$(plumbline dashboards save "This week" --share-with team:core --tiles '[{"show": {"of": "tickets", "look": {"teams": ["core"], "filter": {"ready": true}}}, "title": "Ready to start"}, {"show": {"of": "runs", "place": "team:core", "days": 7}}]' --only id)
plumbline dashboards list
plumbline dashboards get $BOARD
```

Without `--share-with` only you see it. Anyone who can read a place can share a dashboard there. To change one, send all of its tiles back, with their `id`. That is for whoever made it and for those who manage the place.

What a tile can show:

| `of` | Shows | Needs |
| --- | --- | --- |
| `tickets` | How many tickets fit, and the first of them | `view`, or `look` as in [views](views.md) |
| `finished` | What a team finished, by week | `team`, `weeks` |
| `project` | How far a project is | `project` |
| `runs`, `cost` | Runs and what they cost, by day | `days`, and `place` for only one |
| `evidence` | How much of what repositories say always holds is supported | `repo` for only one |
| `queue` | What is in line to merge | `repo` for only one |

## Read it

`numbers` has the `number`, what it is `out_of`, how many of them are `bad`, the days or weeks as `points`, and the first `rows` of what is behind it. `leaves_out` says that the number counts only what you can see. Where a tile is about something you cannot see, `show` and `numbers` are empty.

On screen it can fill a wall screen, and it stays up to date by itself.

## Remove it

```sh
plumbline dashboards remove $BOARD
```
