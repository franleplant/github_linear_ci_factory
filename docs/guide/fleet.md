# All agents

One list has every agent of the organization, those that work elsewhere included, with what each is doing now.

## See all of them

`fleet roster` lists every agent, also those that work elsewhere and join with an access token: what each is for, who answers for it, what it is doing or waiting for, what it did last, and what came of its work in 28 days. What is not recorded is left out or `unknown`, and never shown as nothing. It points out agents that do the same, that did nothing for two weeks, and that cost much for what comes of them. For one `agent` it also lists its latest work and what came of each piece: whether a change was merged or taken back, and what the agent said about a task. What an agent says is no proof. `behind` names people and teams who leave questions and flags of their agents waiting.

```sh
plumbline fleet roster
plumbline fleet roster --state waiting
```

## Retire one

`fleet open-work` lists what an agent has open, and what becomes of each when it ends: its tickets go to whoever you name, its pull requests stay open and they are asked to look at them, its tasks stop, and its questions are taken back.

Retiring ends its access and tokens at once and for good. What it did stays under its name, which no other agent gets. Only a person can do it, signed in to the web app, so this is refused:

```sh
SCOUT=$(plumbline access add-member Scout agent --about "Looks for bugs" --only id)
plumbline fleet roster --agent $SCOUT
plumbline fleet open-work $SCOUT
plumbline fleet retire $SCOUT "There are no bugs left"   # refused
```

## Take back what one did

An agent can work on a wrong idea for days before someone notices. `fleet made` lists what it made and changed since a time: merged and open pull requests, tickets that it made, closed or edited, documents and saved facts. Each says how it is taken back, and `cannot` says what stands against it, such as a later change of somebody else on the same lines.

```sh
plumbline fleet made $SCOUT
```

Pause the agent first, if it would do the same again. Then take back what you choose, all for one reason:

```sh
TEST=$(plumbline access add-member Tester agent --about "Tries things out" --only id)
plumbline fleet take-back $TEST ticket:none "We do not sell in dollars"   # refused
```

Merged changes get a pull request each that reverts them, and stay until these merge. If two of them are on the same lines, the later one goes first. Open pull requests are closed, tickets that it made are cancelled, those that it closed are opened again, documents and tickets say again what they said before, and saved facts are retired. A document in which others wrote is left, and named. A ticket that it made and finished with one of these changes has `with`: take it back together with the change, or it opens again once the change is gone. The reason stands on each. All of it happens, or none, and nothing is erased. Messages stay. Only a person does this.

## Steer many at once

When a goal changes or something goes wrong, you can pause, stop or reprioritize all agent work for it in one action. It works for a goal (`initiative:ID`), a project, a team with those inside it, a repository, or one agent (`agent:ID`). Look first at what that covers:

```sh
plumbline fleet covers team:core pause
PAUSE=$(plumbline fleet steer team:core pause "The design changed" --only steering.id)
plumbline fleet steering $PAUSE
```

It takes effect where you manage the place that the work belongs to, for tasks that you started, and for agents that you answer for. A new priority needs write access. For the rest, someone who does is asked and answers with `fleet answer-steer`. Work of people is left alone.

While work is paused, agents keep the tickets they hold, no new work starts, and events that would start some are kept with the reason. Each agent that holds a ticket is told, and `not caught up` lists those that have not written a note since. An agent that runs elsewhere is kept from going on in Plumbline, and its own program is not stopped.

Agents that work on a machine of yours stop in the middle of what they do, and the machine holds still with their files for up to two hours. If you resume by then, they go on there as if nothing had been, and are told how long it took. After that the machine is free for others, what was not pushed from it is gone, and they begin again on a new one.

```sh
plumbline fleet steerings
plumbline fleet answer-steer $PAUSE team:core false
plumbline fleet resume $PAUSE
```

Only what this pause stopped goes on. What a budget, another pause or a person stopped stays as it is.

If you answer for an agent or manage the organization, steering that agent covers all it does, in every place, and nobody else is asked. While it is paused it can do nothing here, and so can nothing that it added. Anyone else steers it only in the places that they manage, and asks for the others.

```sh
ROVER=$(plumbline access add-member Rover agent --about "Tidies up" --only id)
plumbline fleet covers agent:$ROVER pause
REST=$(plumbline fleet steer agent:$ROVER pause "It repeats itself" --only steering.id)
plumbline fleet resume $REST
```
