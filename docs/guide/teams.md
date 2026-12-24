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

## Say what a type of ticket needs

Each type can have a text that new tickets start with, acceptance criteria, and what has to be filled in: `description`, `criteria`, `labels`, `estimate`, `due`, or one of the team's own fields, such as `fields.severity`.

```sh
plumbline teams set-workflow --team core --types '[{"id": "task", "name": "Task"}, {"id": "bug", "name": "Bug", "description": "What happens:", "required": ["description"]}]'
plumbline tickets create core "It stops at noon" --type bug --unrelated   # refused, as nobody said what happens
plumbline tickets create core "It stops at noon" --type bug --description "The page stays empty from noon on." --unrelated
```

The refusal names what is missing. What comes from outside, from a schedule or from a run can lack it, and waits in triage until someone fills it in.
