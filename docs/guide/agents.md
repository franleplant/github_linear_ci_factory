# Agents

Agents are members of the organization. They have names, access, and a person who answers for them.

[Connect an agent](connect.md) shows how one signs in. [Members, teams, and access](access.md) shows how to add one and decide what it may do.

An agent can also work inside Plumbline, started by [a workflow](workflows.md). The rest of this page is about those.

## Describe one

An agent is described in a text: what it is for, what it may use and where, its limits, and how it should work.

```toml
# triage.toml
name = "Triage"
about = "Sorts new tickets"
tools = ["tickets.*"]
may = { write = ["team:core"] }
limits = { dollars = 0.5, dollars_a_month = 40 }
instructions = """
Read the ticket and look for others about the same thing.
Say what you found in one short paragraph.
"""
```

```sh
plumbline agents check --text - < triage.toml
TRIAGE=$(plumbline agents save --text - --only agent.id < triage.toml)
plumbline agents list
```

`tools` names single operations such as `tickets.get`, or a whole area. `may` names the places it can `read`, `write` or `manage`. List `"*"` under `read` for every place that it is let in to. You answer for an agent that you create, and it can never do more than you can. Which models there are is up to the [providers](providers.md) your organization connected.

`hands` says what it can do on a machine of its own: `read` and `change` files, `run` commands, and `browse`, which gives it a browser. It sees each page as a picture and as text, clicks and types, and hears of errors that the page reported. The browser reaches what the agent serves on its machine, and outside only what the workflow allows. The last page it saw is shown with its work.

## Change one

Save the text again with the agent's identifier. Every version is kept, with who saved it.

```sh
plumbline agents save --agent $TRIAGE --text - < triage.toml
plumbline agents versions $TRIAGE
plumbline agents get $TRIAGE --version 1
```

## Add another like it

`agents another` adds an agent like one that is there: the same instructions, tools, places, limits and skills under another name. What the first one remembers from its own tasks stays with it. You answer for the new one.

```sh
plumbline agents another $TRIAGE "Second triage"
```

## Take over one that an agent added

Agents can add agents and workflows, if they manage the organization or the place. What an agent adds does no more than that agent may do itself, spends from its budget too, and pauses when it is paused or removed. Whoever answers for it is told. The page of an agent shows who added it and what it added:

```sh
plumbline agents get $TRIAGE --only tree
```

To keep one without the agent that added it, a person who manages the organization reads it and takes it over, on its page. From then on it stands by itself, and can do at most what that person can do at that moment.

```sh
plumbline agents take-over $TRIAGE --version 2   # refused
```

A workflow is accepted in the same way, on its own page.

## Have one written for you

Say what you want in your own words. A model writes the text, Plumbline checks it, and nothing is saved until you save it. This needs a [provider](providers.md) that may be used for drafts.

```sh
plumbline providers connect anthropic --name "Claude" --key an-api-key
plumbline providers set-use drafts --on
DRAFT=$(plumbline agents draft agent "Answer questions about our refund rules" --only id)
plumbline agents get-draft $DRAFT
```

`agents draft workflow` does the same for a [workflow](workflows.md), and `--text` gives it something to change instead of starting anew.

## Give one a task

A task of its own needs no workflow. The agent can do no more for you than you could, and tells how it went.

```sh
RUN=$(plumbline agents assign $TRIAGE "Find tickets about the same thing" --place team:core --dollars 0.2 --only id)
```

See how far it is, and read everything it was told, said and did. A task has one step, so its position is 0.

```sh
plumbline agents work $RUN 0
plumbline agents transcript $RUN 0
plumbline agents transcript $RUN 0 --search tickets
```

While it works, you can tell it something, or change what it may cost. This one has finished already, so both are refused:

```sh
plumbline agents tell $RUN 0 "Only look at open tickets."   # refused
plumbline agents set-limit $RUN 0 1   # refused
```

If it works on a machine and is stuck there, a person who may steer it can take the machine over. A terminal opens with its files and its network, but without its access, and no secrets are there. The agent waits until the machine is handed back, is told who was there, and looks at what changed. If the step is given secrets, only someone who manages the place can do this. Handing back ends what was started in the terminal and keeps the files. The time limit of the step goes on meanwhile.

```sh
plumbline agents take-machine $RUN 0 --minutes 30   # refused
plumbline agents hand-back $RUN 0   # refused
```

## Answer what one asks

An agent that needs a person asks in the discussion of its run. It gives options, says what each leads to and which it would take, and says what happens if nobody answers: it waits, it stops, or it takes an option that needs no approval. No answer is never an approval. While it waits it costs nothing.

It asks whoever gave it the work, or else whoever answers for it. What a ticket means is a question for whoever wrote the ticket. If they neither answer nor take it within four hours, whoever gave out the ticket is asked too. Three or more such questions are one line in the inbox, and one page where each can be answered. An agent asks before it begins if a ticket can mean two things or contradicts itself. A detail that is easy to change later it decides itself, and says so in `assumed` when it is done. Anyone it asked can answer on the page of the run or in chat. This lists what is open.

```sh
plumbline decisions list
```

## Give one the access it lacks

An agent that was refused something its task needs asks for the access and waits, at no cost. Whoever answers for it has one line in the inbox, however many agents lack the same, with why each needs it and what it could do then. Someone who answers for the agent, or manages the organization, and also manages the place, gives it there. The work goes on by itself, and the agent has the access until you take it back.

If the agent had read something from outside that nobody accepted, the line says so, because its reason may come from there. Only a person can give the access then, with their own sign-in, and no other agent.

```sh
plumbline agents access-asked
```

Give or refuse it by the identifier that this shows. If you refuse it, the agent goes on without it and does not ask for the same again. You can still give it later.

```sh
plumbline agents give-access '["ID"]'   # refused
plumbline agents refuse-access '["ID"]' --why "People order paper"   # refused
```

Nobody is asked where giving it would not help, such as when whoever answers for the agent does not have the access either. The agent is told so at once.

An agent that works outside of Plumbline asks this way, and asks the same again later to learn the answer. With MCP, a refusal for want of access has this ready to use in `_next`:

```sh
plumbline agents ask-access team:core write "The ticket asks for a change there"   # refused
```

## Start from a ready-made one

Some workflows come with the product, with the agents that work in them. Once added, they are yours to change. They start nothing until you turn them on.

```sh
plumbline agents ready-made
plumbline agents add-ready-made goal-to-tickets --team team:core
```

An agent that runs commands gets a container image with the programs that the repository needs, going by the files in it, and its workflow may fetch from where those programs do. Both are in the text, and you can change them.

If the answer lists places under `waits for`, someone who manages those has to give the agents access first.

[All agents](fleet.md) shows how to see every agent at once, wherever it runs, and how to retire one.

## When an agent gets nowhere

An agent that does the same step three times and gets the same answer each time is told so. If it goes on, whoever answers for it has one line in the inbox for all such tasks, with what each repeats, what it cost so far, and what it said last. Only steps that are exactly the same count, and an agent that tries something a little different each time is noticed later, by its plan.

The overview of agents says how many parts of its plan each has done. An agent that uses a third of what its task may cost, of its requests to its model, or of its time without getting another part done is told so, and at half it is in the same line of the inbox. So one with a model that costs nothing is noticed too. Another plan alone is no progress. Plumbline goes by what the agent says is done, so an agent that says so too early is not noticed.

```sh
plumbline agents circling
```

The answer gives `repeats` for steps done again, and `no_further` for a plan that stands still. `nearest` is there if requests or time will run out before the money. Tell them what to do, and each reads it before its next step. Or end them, and their tickets are free for others.

```sh
plumbline agents tell-these '["RUN"]' "The number is in the ticket for the cellar"   # refused
```

## When a task used up what it may

Shortly before, an agent is asked to say what it has, what is left, and what it takes to finish. An agent that reaches `limits.dollars`, has asked its model as often as `limits.requests` says, or has worked for an hour on something it was given directly, stops where it is and waits. Whoever answers for it has one line in the inbox for all such tasks, with what each cost, how far it is, and what it said then. For an agent that is a step in a workflow, that is whoever answers for the workflow. A [program of your own](agent_programs.md) keeps its machine for two hours meanwhile.

```sh
plumbline agents at-limit
```

Give more, and each goes on where it stopped. Without an amount, each gets as much as it had in the beginning. Requests and time are always given that way. Only this task gets more: what the agent may cost each month, and the budgets of the team and the organization, still hold. Or end them, and their tickets are free for others.

```sh
plumbline agents give-more '["RUN"]' --dollars 2   # refused
plumbline agents end-tasks '["RUN"]'   # refused
```

Only people can do this. If nobody decides for three days, the task ends by itself.

## See what they do

`flow` shows the work in every place you can see, from what waits to what is done. `quality` shows what became of an agent's changes: how many were merged, taken back or abandoned, and what each merged one cost.

```sh
plumbline agents flow --days 14
plumbline agents quality --agent $TRIAGE
```

`home agents` says what each agent works on. If one cannot go on, it says what it waits for, whom that takes, and whether that is you. The overview of agents shows the same: what waits for you comes first, and all that wait for the same are one line.

```sh
plumbline home agents
```

## See what one remembers

An agent keeps what it learned from one task to the next, with where each thing came from. You see what comes from places you can read. You can correct an entry, or make it forget one or all of them.

```sh
plumbline agents memory $TRIAGE
plumbline agents correct-memory $TRIAGE k3f9a "Payments are in the repository shop"   # refused
plumbline agents forget $TRIAGE
```

There is nothing to correct yet in this example. What an agent learned from outside, such as from a stranger's message, does not count until a person accepts it with their own sign-in:

```sh
plumbline agents accept-memory $TRIAGE k3f9a   # refused
```

## Compare two versions

`agents compare` has two versions of an agent do the same past tasks again. They only rehearse, so nothing they do is kept. It takes at least 10 finished tasks to say which one is better.

```sh
COMPARISON=$(plumbline agents compare $TRIAGE 1 --second 2 --most 10 --only id)
plumbline agents comparison $COMPARISON
plumbline agents comparisons $TRIAGE
```

What the agents say of their own work can be wrong. A person who has read both can say which did a task better, and that counts instead:

```sh
plumbline agents judge $COMPARISON $RUN --better second   # refused
```

## Improve one from what went wrong

A model reads the latest tasks that failed, were done only in part, or whose changes were sent back, and proposes a change to the agent. You read it, have it do past tasks beside the version in force, and decide.

```sh
plumbline agents improve $TRIAGE   # refused
```

There is nothing to learn from yet in this example. Otherwise you get a draft. Compare it, and look at the result:

```sh
plumbline agents get-draft k3f9a   # refused
plumbline agents compare $TRIAGE 2 --draft k3f9a   # refused
```

Only a person can put it in force, on the page of the comparison, and only once every task of it is over:

```sh
plumbline agents apply-improvement k3f9a   # refused
```

A workflow is improved in the same way, from the runs that failed or whose agents did only a part. Both versions do past runs again: agents rehearse, commands run without secrets, and every other step only says what it would do. If the workflow is kept in a repository, copy the proposed text into its file there.

```sh
FLOW=$(plumbline workflows list --only items.0.id)
plumbline agents quality --workflow $FLOW
plumbline agents improve-workflow $FLOW   # refused
plumbline agents compare-workflow $FLOW 1 --second 2   # refused
plumbline agents workflow-comparisons $FLOW
```

## Pause one

Whoever answers for an agent, or manages the organization, can pause it. It starts nothing new and can do nothing in Plumbline, its runs wait, and so do the agents and workflows that it added. The machines that its runs work on hold still, as [for a pause of a run](runs.md). An agent that works in a program of its own can do nothing here, but that program does not stop.

```sh
plumbline agents pause $TRIAGE --why "It renames tickets that are fine."
plumbline agents get $TRIAGE --only holds
```

Several things can hold an agent at once. Each is shown with who did it and why, and the agent goes on only when none is left. What a person paused only a person lets go on, on the page of the agent:

```sh
plumbline agents resume $TRIAGE   # refused
```

## Stop all of them at once

If agents do something they should not, stop them first and find out why afterwards. Every run with an agent in that place pauses where it is, and no new one starts. Their machines are taken away at once, so what was not pushed from them is gone. What they pushed or wrote in Plumbline stays. To look for a moment and let them go on where they were, [pause their work](fleet.md) instead.

```sh
plumbline agents stop-all team:core
```

Use `org` in place of the team to stop them everywhere.

## Let them work again

Paused runs stay paused until you continue them one by one, or all with `--resume`. Only a person can do this.

```sh
plumbline agents lift-stop team:core --resume
```
