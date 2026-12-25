# Proposals

Say what you want to be true, and have it broken into linked tickets. Nothing is created until someone accepts the proposal.

## Ask

Give a goal, or a ticket to break up. You can name the agent or person who should write it, and an agent that Plumbline runs starts by itself. With `--project`, the tickets become part of that project.

```sh
PLAN=$(plumbline proposals ask "Customers can pay in their own currency" --team core --only id)
plumbline proposals list core
```

## Write

Give each ticket a name, and link others to it as `$name`. Writing again replaces what was proposed, so a person can change it before anything exists.

```sh
plumbline proposals write $PLAN '[{"create": {"name": "store", "title": "Store the currency"}}, {"create": {"title": "Show it", "blocked_by": ["$store"]}}]' --remarks "Refunds are left out. They need a decision first."
plumbline proposals get $PLAN
```

## Decide

Create everything in one step, or put the proposal aside. With `--give-to`, an agent gets all the tickets, and starts on each once nothing holds it up. Either way it can still be read.

```sh
plumbline proposals create $PLAN
OTHER=$(plumbline proposals ask "Everything is faster" --team core --only id)
plumbline proposals drop $OTHER
```
