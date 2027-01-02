# Tickets

A ticket is a piece of work that a person or an agent can take. Tickets can wait on each other, so everyone can always ask what can be started now.

## Plan work

Tickets belong to a team. Create one with a title, and more if you have it.

```sh
FIRST=$(plumbline tickets create core "Retry failed payments once" --description "Try once more with the same key." --only id)
SECOND=$(plumbline tickets create core "Show the retry on the receipt" --priority 1 --only id)
LATER=$(plumbline tickets create core "Retry refunds too" --backlog --only id)
```

Priority goes from 0, urgent, to 4, lowest. A ticket in the backlog is not offered as ready.

Change what a ticket says at any time, even while someone works on it. Only what you send changes.

```sh
plumbline tickets update $FIRST --labels payments --estimate 2
```

Say what has to wait. Here the second ticket waits until the first is finished, and the last is part of the first.

```sh
plumbline tickets link $SECOND blocked_by $FIRST
plumbline tickets link $LATER child_of $FIRST
```

A link that would make tickets wait on each other in a circle is refused, because none of them could ever start.

```sh
plumbline tickets link $FIRST blocked_by $SECOND   # refused
```

Not sure why something cannot be started? Ask. The answer goes all the way down.

```sh
plumbline tickets why $SECOND
```

A parent also waits for its parts. If the refunds turn out to be separate, take the link away.

```sh
plumbline tickets unlink $LATER child_of $FIRST
```

A ticket can be put off until a time, given in milliseconds since 1970, and moved to another status or team.

```sh
plumbline tickets put-off $LATER --until 1900000000000
plumbline tickets put-off $LATER
plumbline tickets set-status $LATER not_started
plumbline access create-team "Refunds" refunds
plumbline tickets move $LATER refunds
```

## Find and take work

`ready` lists only what can be started now: not started, not held, and waiting on nothing.

```sh
plumbline tickets ready core
```

Claiming a ticket stops anyone else from working on it. `claim-next` finds and claims the first ready ticket in one step, so many agents can ask at once and each gets a different one. An agent gets none that has nearly the same title as one that someone has, and is told which that was. If both are needed, it takes the ticket by name.

```sh
plumbline tickets claim-next core
```

To take a certain ticket, claim it by name. The answer has an epoch, which says which claim this is. Quote it when you change the ticket.

```sh
OTHER=$(plumbline tickets create core "Write the release note" --only id)
EPOCH=$(plumbline tickets claim $OTHER --minutes 60 --only hold.epoch)
```

Or give a ticket to an agent. If Plumbline runs the agent, it starts by itself: at once, or as soon as nothing holds the ticket up. If it cannot start, the ticket says why. Assigning a ticket to an agent in any other way does the same. It holds the ticket from the moment it begins. If its run ends before the ticket is finished or in review, it lets go of the ticket, and whoever gave it sees that under what needs them.

If the agent says that all is done, but did not finish the ticket itself and no pull request closes it, the ticket is in review. It stays with the agent, so that nobody does it again, and whoever gave it is asked to look. A person who may write in the team then finishes it with `tickets finish`, sends it back with `tickets give` and says in `why` what is missing, or takes it. The agent reads that first, and then what people wrote on the ticket lately. Many of these stand on one page in the inbox, first those where something is left all the same or where the agent said nothing. If a program finishes it with their access, the ticket says that only its agent says that it is done, until a person confirms it.

An agent that works elsewhere has to take the ticket by itself. Plumbline cannot see whether its program runs, only when it was heard from. If it gives the ticket back, whoever gave it sees that at once, with its note. If its hold ran out or it never took the ticket, and nothing was heard from it for two hours, they see that too. If it does other things and leaves the ticket for a day, they see it then. A ticket that waits for something stays with it meanwhile.

```sh
HELPER=$(plumbline access add-member "Ticket helper" agent --only id)
GIVEN=$(plumbline tickets create core "Check the links in the manual" --only id)
plumbline tickets give $GIVEN $HELPER
```

`tickets free-agents` lists the agents that have nothing left to do, by team, and says why: tickets are ready and nobody took them, the rest waits on something, nothing is planned, or nothing is left. Where tickets wait, it names what comes first. `tickets give-out` gives several agents a ticket each in one step, and leaves what someone took meanwhile. An agent that asks for the next ticket gets one that is assigned to it before the rest.

```sh
IDLE=$(plumbline access add-member "Link checker" agent --only id)
plumbline access give team:core "{\"member\":\"$IDLE\"}" write
plumbline tickets free-agents
MORE=$(plumbline tickets create core "Check the links on the front page" --only id)
plumbline tickets give-out "[{\"ticket\":\"$MORE\",\"agent\":\"$IDLE\"}]"
```

Not every agent can do every ticket. A ticket says in `needs` which skills someone has to have for it, and in `repositories` what it is about. `tickets can-do` says which skills an agent has, in the same words. The agent itself, whoever answers for it, and whoever manages the organization can say so. The services that an agent uses count too, by their short names, such as `sentry`. Where Plumbline chooses, an agent gets only tickets for which it has every skill, and whose repositories it can change. `gives` in `tickets free-agents` says which agent would get which ticket, and `suits_none` which ready tickets no agent of the team can do and what is missing. `tickets who-can` says it for one ticket, and `tickets before-giving` also says whether there is anything to look at first and how many tickets each agent has already. `look_first` names those of them that a person should look at before an agent begins: `only_title` if there is nothing but a title, and `same_as` if another ticket that someone has, or that comes before it, has nearly the same title. Link the two if both are needed, and it is not said again. An agent that says of two tickets in a row that it could not do them no longer counts as having the skills that they need. `gave_up` says so, and `tickets abilities` how many it did and gave up. Name the skill once more with `can-do --add`, and it gets such tickets again. The agent itself cannot do that. A ticket with the same need that it finished in between starts the count again. You can still give any ticket to any agent by hand. `tickets ready` and `tickets claim-next` go by the same skills if the request names no `--abilities`, and by none if nothing was ever said about the agent.

```sh
SIGN=$(plumbline tickets create core "Draw the new sign" --needs design --only id)
plumbline tickets who-can $SIGN
plumbline tickets before-giving $SIGN
plumbline tickets can-do $IDLE --add design
plumbline tickets abilities $IDLE
```

`tickets give-out` gives each agent one ticket. For a night or a weekend, a person lets agents go on until a time, at most 7 days ahead: `tickets keep-on` names the team, the agents, and when it ends. `--first` names tickets to begin with, as `give-out` does. Whenever one of them has nothing left to do, it is given the next ready ticket in the name of that person. Work that waits for a look does not hold it up, and up to two open questions do not either. Agents leave out tickets that an agent stopped at, tickets whose text came from outside, and tickets with nearly the same title as one that someone has, because a person should look at those first. An agent that leaves two tickets in a row takes no more, and all of it ends if the person can no longer change tickets of the team. `keep_on` in `tickets free-agents` says how many each took and what came of them. An agent goes on for one person in one team at a time. Setting it anew for an agent that goes on for someone else is refused with their name, unless `--replace` is given, and then they are told. Anyone who can change the team's tickets can end it, and the agents still finish what they are at.

```sh
UNTIL=$(date -d "6 days" +%s000)
plumbline tickets keep-on core "[\"$IDLE\"]" $UNTIL   # refused
plumbline tickets keep-on-no-more core
```

A person's claim has no time limit unless they set one. An agent's ends after 30 minutes if it is not renewed, so that work does not stay stuck with an agent that stopped.

```sh
plumbline tickets renew $OTHER $EPOCH --minutes 60
```

Leave notes on where the work stands, so that whoever continues it does not start over.

If you had to guess what was meant, say so in `--assumed`. That stands beside the result, and if an agent finishes the ticket, whoever gave it out or answers for the agent is asked whether it is right.

```sh
plumbline tickets note $OTHER $EPOCH --progress "The list of changes is done." --next "Write the introduction." --assumed '["Only changes that customers see are meant."]'
plumbline tickets notes $OTHER
```

If you cannot go on, give it back. Someone else can then take it.

```sh
plumbline tickets release $OTHER $EPOCH
```

Work that is being reviewed stays yours. When the review asks for changes, make them and say that it can be looked at again. Without an open pull request, this is refused.

```sh
plumbline tickets hand-back $OTHER 1   # refused
```

Someone who manages the team can end another's hold, with a reason.

```sh
plumbline tickets claim $OTHER
EPOCH=$(plumbline tickets take-over $OTHER "It is needed today" --only hold.epoch)
```

They can also give it to another agent in one step, and say why. Whoever gave it to the agent that has it can do that too:

```sh
SWAP=$(plumbline tickets create core "Redraw the diagram" --only id)
plumbline tickets claim $SWAP
plumbline tickets give $SWAP $IDLE   # refused
plumbline tickets give $SWAP $IDLE --why "It knows the diagrams"
```

An agent hears of it when a person changes their mind while it works. If the title, the description or the acceptance criteria change, it is told to read the ticket again. If the ticket is cancelled, or goes to someone else, its run ends. What it wrote down and pushed stays for whoever goes on. An agent that works elsewhere is told with its next answer. None of them can finish the ticket before they wrote a note after the change, and `changed` in the hold says so until then.

## Finish

```sh
MINE=$(plumbline tickets get $FIRST --only ticket.hold.epoch)
plumbline tickets finish $FIRST --epoch $MINE
```

Whatever waited only on this ticket is now ready, with nobody doing anything. Work that is no longer wanted is cancelled, and a finished or cancelled ticket can be opened again.

```sh
plumbline tickets release $OTHER $EPOCH
plumbline tickets cancel $OTHER "The release was called off"
plumbline tickets reopen $OTHER --why "The date in it is wrong"
plumbline tickets list --team core --closed
```

When an agent finishes a ticket, nothing may show that but its word. Such a ticket says so in lists and on its page, with the last words of the agent and what it made. If the agent says that something is left, whoever gave it the ticket hears of it. A person who has looked can say that it is done as it is, on screen and with their own sign-in. A program or an agent that acts for them cannot:

```sh
plumbline tickets confirm $FIRST   # refused
```

Opening a ticket again reaches what came after it. What waited on it waits again. An agent at work on such a ticket is told to stop building on it, and begins once more by itself when the ticket is finished anew. What was finished in between is marked, and whoever gave that out decides if it still holds, with `tickets confirm`, or has it done again:

```sh
plumbline tickets get $OTHER --only ticket.reopened_why
```

A ticket keeps all of its history.

```sh
plumbline tickets history $FIRST
```

It also keeps what it asked for before someone changed its title, description or acceptance criteria:

```sh
plumbline tickets wordings $FIRST
```

Agents may make a ticket clearer. If one of them, or a program that acts for someone, takes away or rewrites something that a person had asked for, that person is asked in their inbox, `reworded` of `tickets get` says what is different, and no agent merges a change for it until a person agreed. What an agent had merge later waits too. They keep the change with `tickets agree` and the `version` that they read, or put their own words back with `tickets update`:

```sh
plumbline tickets agree $FIRST 1   # refused
```

A ticket that was closed a while ago is shown as a summary, if the team chose so. The full text stays available. Write a better summary when you can.

```sh
plumbline tickets summarize $FIRST "Failed payments are tried once more with the same key."
```

## Start with what you need to know

`context` puts together what a ticket asks for, where the work stands, what it waits on, and what is remembered about that work. You decide how long it may be, and it says what was left out.

```sh
plumbline tickets context $SECOND --limit 8000
```

Repositories can tell whoever works in them what to do, in files such as `AGENTS.md`. The context names them, and this reads one in full.

```sh
plumbline code create web
plumbline tickets guidance web AGENTS.md   # refused, there is no such file yet
```

A ticket that came from outside is marked, because its text could try to mislead an agent. A person can say that the text is fine as it is now.

```sh
plumbline tickets accept $SECOND
```

## Many at once

Up to 500 changes happen together or not at all. Give a new ticket a name, and link others to it as `$name`.

```sh
plumbline tickets apply '[{"create": {"name": "form", "title": "Change the form"}}, {"create": {"title": "Announce it", "blocked_by": ["$form"]}}]' --team core
```

For the same group of tickets again and again, use a [template](templates.md). To have a goal broken into tickets, ask for a [proposal](proposals.md).

## Without a connection

Keep a copy of a team's tickets in a folder, such as the one with your code. Then the same commands work on the copy, on a train too.

```sh
plumbline offline start core
plumbline --offline tickets ready
plumbline --offline tickets create core "Explain the retry in the documentation" --blocked-by $FIRST
plumbline offline status
```

When you are connected again, send what you did and get what others did. It does no harm to try too early or twice.

```sh
plumbline offline sync
plumbline offline stop
```

Tickets can be read, created, edited, and linked offline. Claiming one needs a connection, because two people could otherwise hold it. If a new link would make tickets wait on each other in a circle, it is held back as a conflict too.

Programs can do the same through two operations. `pull` gets every ticket of a team, and later only what changed. `sync` sends back what was edited meanwhile. Edits to different fields combine. When two people changed the same field, both versions are kept, and someone decides.

```sh
POSITION=$(plumbline tickets pull core --only position)
plumbline tickets update $SECOND --title "Say on the receipt that it was retried"
plumbline tickets sync $POSITION "[{\"update\": {\"change\": {\"ticket\": \"$SECOND\", \"title\": \"Show retries on receipts\"}}}]"
CONFLICT=$(plumbline tickets conflicts --team core --only items.0.id)
plumbline tickets settle-conflict $CONFLICT --take
```

## Decide on new ones

Tickets that arrive from outside or without a decision wait in triage. This says what similar tickets suggest: whether it is a duplicate, who could take it, its labels, and its priority. Each suggestion names the tickets it rests on.

```sh
plumbline tickets suggest $FIRST
```

Before you create one, ask whether it is there already, in any team that you can see. Tickets that are done or were decided against are named too:

```sh
plumbline tickets like "Show a retry on the receipt"
```

A team can set targets, such as an answer within a day. This lists what is about to miss one or already did, the most pressing first:

```sh
plumbline tickets flagged core
plumbline tickets some $FIRST $SECOND
```

The last one reads several tickets that you know by name.

## When something is refused

- **Someone holds it.** Pick another, or wait. The answer says who.
- **It waits on other work.** The answer lists what it waits on. Take one of those.
- **Your hold has ended.** Someone may have claimed it since. Claim it again before you go on.
