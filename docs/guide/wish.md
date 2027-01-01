# Whose wish it is

Every piece of work by an agent leads back to someone who wanted it: a person, in their own words, or a workflow that someone answers for.

```sh
LAMP=$(plumbline tickets create core "Light the lamp" --only id)
plumbline wish show ticket:$LAMP
```

The answer begins with the wish. Then come all agents and workflows that passed it on, each with what it was told, so you see how the request changed on the way. The last step is what you asked about. It also names the tickets and goals that the work is for, and whom to ask about it. For a run of a workflow that is whoever answered for the workflow when the run started, and who does now if someone took over. Where you cannot read a step, it says so and still names who answers for the work.

You can ask this of a run, a pull request, a ticket, or a decision.

## Work without a wish

```sh
plumbline wish astray
plumbline wish astray --mine
```

This lists open work of agents that someone should look at, because:

- nobody asked for it, as far as the record shows
- the ticket or goal that it is for was closed
- what was asked for changed after the work began.

With `--mine` you get only the work of agents and workflows that you, or a team of yours, answer for. The same work is on Now for you, and marked in lists.

Changes of agents that nobody may want any more are one line on Now for you once there are three of them, each with the reason:

- its ticket was cancelled, or finished without it. If an agent or a program cancelled the ticket, it says who
- it builds on a pull request that was closed without merging
- someone else's change merged for the same ticket
- nobody asked for it, and nothing has happened in it for two weeks.

They are not among the changes to review or merge, and `pulls get` says the same in `left_over`. Close what was given up in one press, and say of the others whether they stay. Only a person gives work up for good, so what an agent cancelled is never closed with the rest, and neither is what something open builds on. A change whose ticket is cancelled does not merge by itself any more, and agents cannot merge it until a person says that they want it. A question that an agent in a program of its own asked about a ticket is withdrawn when someone else closes that ticket. It stays if it has a deadline, or if the ticket closed because a change merged.

Stop it, change what it is for, or say that you want it:

```sh
plumbline wish want ticket:$LAMP
```

From then on it counts as your wish. Only a person can say this.

## For agents

Say what your work is for. Close a ticket with your pull request, or name your branch after one. If you made the ticket yourself, put it under the ticket or project that it is part of.

If you work from outside Plumbline and give work to another agent, say what it is about, such as a ticket that a person asked for. Otherwise the work leads back to you alone, and is marked as asked for by nobody.

What agents do elsewhere is not recorded here, so it is not listed. An empty list does not mean that all work was asked for.
