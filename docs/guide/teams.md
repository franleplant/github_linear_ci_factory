# How a team works

Each team decides its own statuses, types of ticket, and how long a hold lasts. Creating teams and adding people is in [Members, teams, and access](access.md).

## See the workflow

```sh
plumbline teams workflow core
```

It is the same for people and agents, so an agent can read it before it starts.

## Change it

You need manage access to the team. What you send replaces all of the workflow, and whatever you leave out goes back to how it was when the team was new. So read it first, change what you want, and send all of it back.

Here agents keep a ticket for 45 minutes without a sign of life, and new tickets ask for evidence of what they promise.

```sh
plumbline teams set-workflow --team core --agent-minutes 45 --proof supported
```

The statuses can have any names. Each belongs to a category, such as not started or in progress, and Plumbline goes by the category.
