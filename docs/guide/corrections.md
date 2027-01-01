# Correcting an agent for good

When an agent did something you do not want again, say what it should do from now on. Plumbline shows where that can be kept, and which agents it would reach there. Nothing changes until someone who may change that place agrees to the exact text.

On screen, choose Correct for good on a pull request, a run or a message of the agent, on a ticket that it finished and you opened again, or on odd behavior. In a program, name the work:

```sh
plumbline corrections propose pull:12 'Always round prices to whole cents.'   # refused, as no agent worked here yet
```

If you ask for changes in a review and asked other agents for much the same in the last 28 days, the pull request says so, with Say it once for all of them. It also says when a correction says it already, and when the agent was told. The same goes for a ticket that an agent finished and that you open again with a reason. In a program:

```sh
plumbline corrections asked-before pull:12
```

Only people correct an agent in this way. An agent keeps what it learns itself in its memory, or proposes a rule.

## Where it is kept

- **What the agent remembers.** It reaches only this agent, and only in work where everyone can read what you corrected.
- **The instructions of the agent.** It reaches only this agent, in every task. This saves a new version of the agent.
- **All agents of a team**, with those of the teams inside it, or **all agents** there are. It is for what several of them do wrong. It needs someone who manages the team, or the organization.
- **The guidance of a repository**, such as `AGENTS.md`. It reaches every agent that works there. This opens a pull request, and the correction holds once that merges.
- **A rule**, which Plumbline enforces. Propose it with `rules propose` first, and give its identifier here.

Agreeing needs a person on screen with the right to change that place, so it is refused in a program:

```sh
plumbline corrections get CORRECTION   # refused, as there is none yet
plumbline corrections keep CORRECTION '"memory"' 'Always round prices to whole cents.'   # refused
```

A correction from someone who cannot change the place is marked as untrusted. It is only a proposal.

## What rests on the same guess

An agent says what it took for granted where nobody had said. If that is wrong, other agents may have taken the same for granted. Press "Correct it" beside the guess, also on a pull request that merged. The form lists what else rests on it, as far as you can see it: merged changes, open pull requests, tickets that agents are on, and what agents remember. Say once what holds instead. For what you choose:

- A merged change is repaired by the agent that made it, in its ticket.
- An open pull request goes back to its author, and its ticket asks for what is right.
- A ticket that an agent is on asks for it from then on. The agent is told, and cannot finish before it wrote down that it read that.
- An agent remembers what you said instead.

You can also choose where to keep it, so that nobody begins on the old guess. The page of the correction then says what came of each, and names what takes the same for granted later. If you change its text, all of these ask for the new one. Retiring it takes none of this back. In a program:

```sh
plumbline corrections same-belief --about pull:12 --guess 'Prices are whole pesos.'   # refused, as there is none yet
plumbline corrections set-right '["pull:12", "ticket:k3f9"]' --about pull:12 --guess 'Prices are whole pesos.' --text 'Prices have cents.'   # refused
```

The same guess is found by its words, so one that is said quite differently is missed. The latest 100 open and 100 finished pull requests of the repository and of the agent are looked through.

## What was finished before it

Work that agents finished before they heard a correction may have the same fault. The page of the correction lists the tickets that name what it is about, with what their agents said at the end, and the merged pull requests, with the line that names it. If you corrected a merged pull request, others are listed for the same words in a line. What was repaired since is left out. Choose those that are wrong, and have them done again: each goes back to its agent, with the correction as the reason. A pull request that was made for no ticket gets a new one, together with the others of that agent in the repository. In a program:

```sh
plumbline corrections earlier CORRECTION   # refused, as there is none yet
plumbline corrections redo CORRECTION '["ticket:k3f9", "pull:12"]'   # refused, as there is none yet
```

It goes by the words, and only tickets from the 28 days before are looked through, so it can miss some and be wrong.

## See whether it helps

```sh
plumbline corrections list
```

Each correction says how many runs began with it. If someone has to say much the same again, `before` names the earlier one and says whether the corrected run had been given it. If it had, make it a rule or a check instead. `against` names others that seem to say the opposite. Both go by the words, so they can miss some and be wrong.

One for a team or for all agents says in `reach` who was told and who was not yet. If it is about odd behavior, `helped` says how often the same agents did that in the week before and since. If it is about a pull request or a ticket, `helped` counts the reviews in which people asked these agents for it and the tickets they opened again for it, by their words, so it can miss some and be wrong. Comments on lines are not counted there.

## How agents hear of it

An agent that Plumbline runs reads the corrections for its teams before every task. If it is at work when you agree, it is told before its next step. One that works elsewhere finds them in `tickets context`. With MCP they also come with the next answer it gets, whatever it asked for, so agents at work already do not have to start again. The answer has them in `_from_a_person`, and once more with each ticket it takes. A program that uses the API or the command line asks for them and says which ones it read:

```sh
plumbline corrections mine
plumbline corrections heard CORRECTION
```

When one is changed or retired, those who heard it are told that too, within a week. That an agent was told is on record. Whether it follows is what you see in its work.

## Change or end it

Changing or retiring a correction also changes the place where it is kept. In a repository that is another pull request.

```sh
plumbline corrections change CORRECTION 'Always round prices up to whole cents.'   # refused
plumbline corrections retire CORRECTION 'The till does it now.'   # refused
```
