# Now

Plumbline opens on Now. It shows what needs you, in the order of who is held up: people first, then agents, then other work.

```sh
ME=$(plumbline access me --only id)
plumbline tickets create core "Choose a winch" --assignee $ME
plumbline home show
plumbline home count
```

It has decisions, reviews, tickets, changes, and messages that wait for you, and says for each who or what is held up. Where one step settles something or takes it further, such as claiming a ticket, you can take that step right there, and `actions` names the operation. A review has none, because you should look at the change first.

A decision is there if it names you, with an operation for each option. The one that whoever asked would take comes first. A conversation is there if it has something unread that was meant for you: a direct message, or a mention. Other unread messages are only in Talk.

A deployment that you can approve is there with what it brings, until enough people approved it or someone refused it.

Below that is what the agents you answer for are doing.

What agents did that a person should look at stands by itself, under what others wait for.

Nothing on it has to be ticked off. It is worked out each time you look, so something leaves once it is done. What only happened, and needs nothing from you, is in your [inbox](inbox.md).

## Who works on what

`home agents` says what every agent is doing, whether Plumbline runs it or it works in a program elsewhere: the tickets it took, its open pull requests, the questions it asked, and the runs it works in. Those that cannot go on come first, with whom they wait for.

```sh
plumbline home agents
```

It shows what is recorded in Plumbline and what you can see. The agents about whom nothing is known are counted under `others`. They can still be at work elsewhere.

## What landed since you last looked

`landed` has the pull requests that merged since your last visit, if they are yours, or an agent's that you or a team of yours answer for, or if you follow them. Reading does not change that. Say that you are looking, and after half an hour without it the next look begins a new visit.

```sh
plumbline home look
```
