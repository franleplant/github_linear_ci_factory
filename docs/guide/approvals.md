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

`tickets.*` stands for everything in that area, also what is added later. `step:publish` stands for a kind of step, whichever way it is taken. There are eight: `step:merge`, `step:publish`, `step:plan`, `step:ticket`, `step:document`, `step:access`, `step:automate` and `step:delete`.

## Have one agent ask first

A rule for a place holds for every agent there. To have only one agent ask, wherever it works, open its page. What it may do says which steps it takes alone, which it asks first, and which it cannot take.

```sh
SCOUT=$(plumbline access add-member Scout agent --about "Looks for bugs" --only id)
plumbline approvals of-agent $SCOUT
```

Whoever answers for the agent sets this, and so can whoever manages the organization. The same people are asked when the agent wants to go on. It also holds for agents that this one added, and for those that help it.

```sh
plumbline approvals set-for-agent $SCOUT '["step:publish"]' "Shops update on the same day"   # refused
```

An agent can propose to do a step alone again, with `rules propose` and `approvals.set_for_agent`. It counts once one of those people agrees.

## Look after many agents

```sh
plumbline approvals of-agents
plumbline approvals set-for-agents step:publish --ask "[\"$SCOUT\"]" "Shops update on the same day"   # refused
```

The first says for every agent which steps it takes alone and which it asks first. The second is for a person, who does it on screen, under Agents, What they do alone. It changes one step for many agents and leaves what else each of them asks first.

A new agent asks nobody first, unless someone who manages the organization says what new ones ask:

```sh
plumbline approvals for-new
plumbline approvals set-for-new '["step:publish"]' "We get to know an agent first"   # refused
plumbline rules propose approvals.set_for_new '{"operations": ["step:publish", "step:access", "step:delete"]}' "We get to know an agent first"
```

Each new agent begins with this as a rule of its own. Agents that are there already do not change, and whoever answers for a new one can change it for that one.

## What an agent sees

An agent that tries such an action is told that it needs an approval, and by which rule and why. Nothing has changed then. The people who manage the place are asked, under Now. They see what it is about, everything it would be given, what stands there now where it edits a ticket, and what would happen.

```sh
plumbline approvals get k3f9   # refused
```

- If they approve it, the agent does exactly the same again, and it happens. Agents that run in Plumbline do this by themselves.
- If they refuse it, the agent hears why, and is not to try it again.

An approval is for one action of one agent, and counts once. It lapses after a day, or when something that the action touches changes first. Then people are asked again. If nobody answers in a week, nothing happens.

## What it does not cover

- Pushing straight to a branch is not merging. The rules of the branch decide who can do that.
- Deployments have approvals of their own, set on the target.
- What an agent does on its machine, or with a connected service, cannot be named here. Limit that with what the agent is allowed to use.
- The request lists what the action does itself, and not everything that other rules or workflows do because of it.
