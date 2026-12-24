# Actions that wait for a person

Some actions should not happen before a person has looked: a merge, a deletion, a change of access. You name them, and agents and programs then have to wait until a person approved exactly what they want to do.

What a person does on screen needs no approval, because they decide it then and there.

## See what waits

```sh
plumbline approvals policies
plumbline approvals list --waiting
```

The first shows which actions are named, for the whole organization and for each team or repository, and all that can be named. The second shows what agents asked for and nobody has answered yet.

## Name an action

This is a rule for others, so it needs a reason and a person who manages the place. They do it on screen, under Agents, Rules, Actions that need approval.

```sh
plumbline approvals set-policy team:core '["pulls.merge", "code.delete"]' "A repository was deleted by mistake"   # refused
```

An agent or a program can propose it:

```sh
plumbline rules propose approvals.set_policy '{"place": "team:core", "operations": ["tickets.*"]}' "Tickets were closed by mistake"
```

`tickets.*` stands for everything in that area, also what is added later.

## What an agent sees

An agent that tries such an action is told that it needs an approval, and by which rule and why. Nothing has changed then. The people who manage the place are asked, under Now. They see what it is about, everything it would be given, what stands there now where it edits a ticket, and what would happen.

```sh
plumbline approvals get k3f9   # refused
```

- If they approve it, the agent does exactly the same again, and it happens. Agents that run in Plumbline do this by themselves.
- If they refuse it, the agent hears why, and is not to try it again.

An approval is for one action of one agent, and counts once. It lapses after a day, or when something that the action touches changes first. Then people are asked again. If nobody answers in a week, nothing happens.

## What it does not cover

- Deployments have approvals of their own, set on the target.
- What an agent does on its machine, or with a connected service, cannot be named here. Limit that with what the agent is allowed to use.
- The request lists what the action does itself, and not everything that other rules or workflows do because of it.
