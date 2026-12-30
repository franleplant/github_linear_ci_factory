# Now

Plumbline opens on Now. It shows what needs you. What may be going wrong comes first: open flags, and deployments to production that failed. Then comes what people wait for, then what agents wait for, and then the rest. In each group, what has waited longest is on top.

```sh
ME=$(plumbline access me --only id)
plumbline tickets create core "Choose a winch" --assignee $ME
plumbline home show
plumbline home count
```

It has decisions, reviews, tickets, changes, and messages that wait for you, and says for each who or what is held up. Where one step settles something or takes it further, such as claiming a ticket, you can take that step right there, and `actions` names the operation. A review has none, because you should look at the change first.

A decision is there if it names you, with an operation for each option. The one that whoever asked would take comes first. A conversation is there if it has something unread that was meant for you: a direct message, or a mention. Other unread messages are only in Talk.

A deployment that you can approve is there with what it brings, until enough people approved it or someone refused it.

A deployment to production that failed is there for whoever manages the place, with what went wrong. It leaves when it goes on, goes back to the version before, or another one is live.

A change of an agent that you answer for is there if a person has to look at it and nobody was asked. It is also there if nothing is missing any more, its agent has gone, and only someone who merges it is needed. Changes that only other agents were asked to review are there once those have not come for two hours, all of them in one line, with the rest under `others`.

A goal that you lead is there when it is stuck: work is left, no person was asked for anything, and nothing happens on it. If agents hold its tickets and nothing was heard from them for hours, one step has them give those back. Pause the goal if it is meant to rest.

If you asked for a goal to be broken into tickets, the proposal is there once an agent wrote it.

Below that is what the agents you answer for are doing.

What agents did that a person should look at stands by itself, under what others wait for.

Nothing on it has to be ticked off. It is worked out each time you look, so something leaves once it is done. What only happened, and needs nothing from you, is in your [inbox](inbox.md).

## Who works on what

`home agents` says what every agent is doing, whether Plumbline runs it or it works in a program elsewhere: the tickets it took, its open pull requests, the questions it asked, and the runs it works in. Those that cannot go on come first, with whom they wait for. A run and the ticket or pull request it made are one piece of work.

```sh
plumbline home agents
```

It shows what is recorded in Plumbline and what you can see. The agents about whom nothing is known are counted under `others`. They can still be at work elsewhere.

## What landed since you last looked

`landed` has the pull requests that merged since your last visit, if they are yours, or an agent's that you or a team of yours answer for, or if you follow them. Reading does not change that. Say that you are looking, and after half an hour without it the next look begins a new visit.

```sh
plumbline home look
```

## What happened while you were away

This tells you on one screen what waits for you, what was decided without you and by whom or by which default, how the goals that you lead or follow moved and which of them are stuck, what merged or was deployed with no person involved, flags on the work of agents, and what was spent. It begins at your last visit, unless you say since when, in milliseconds since 1970.

```sh
plumbline home away
```

Each finished ticket of a goal has in `said` how its agent ended, cut short, so that you can see which work is not what you wanted without opening every ticket. That is the word of the agent and no proof. `costly` is there where one took far more money than the others.

What merged by itself comes with how it turned out: `wrong` if it is said to have brought a fault that is still there, or if checks fail since, and `see` leads to what shows it. `ordinary` means that nothing about it stands out, so that whoever has little time can leave it. `can_change` says that you can still decide a question differently.

After more than eight hours, `home show` has `away_since` until you say that you read it. A short look in between does not lose it.

```sh
plumbline home caught-up
```

Each part has a few lines, and `more` says how many it leaves out. All of it is from the record, and only what you may read is in it.
