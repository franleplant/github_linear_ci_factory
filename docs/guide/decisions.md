# Decisions

A question with a few options, a recommendation, and a record of who answered. Agents and workflows ask this way when something is not theirs to decide, and people can too.

## Ask

```sh
TICKET=$(plumbline tickets create core "Choose the color of the logo" --only id)
ASKED=$(plumbline decisions ask ticket:$TICKET "Which color?" '[{"label": "Blue", "consequence": "As on the old signs"}, {"label": "Green", "consequence": "New signs for every shop"}]' --recommended 0 --only id)
plumbline decisions get $ASKED
```

Say what each option means for whoever is asked, because they may read nothing else. The question appears in that conversation, and reaches those named in `--ask`. With nobody named, anyone who can write there may answer. An agent that works elsewhere and names nobody still reaches someone: whoever wrote the ticket is told first, and after four hours whoever gave the agent the ticket or answers for the agent. If an answer would approve or do something, those are told at once. The agent keeps the ticket until its question is over.

`for` in the answer says what the question is for: its ticket, the goal of the project or initiative above that ticket, and what waits for an answer. Nobody has to write that. It is found from `--about`, or from the run that asks, so name the ticket, pull request or run that the question is about.

Look for the answer before you ask, and say where you looked in `--looked-up`. Whoever is asked sees that, and also what a person answered earlier to nearly the same question, if you could have read it.

```sh
plumbline decisions ask ticket:$TICKET "Which color for the signs?" '[{"label": "Blue"}, {"label": "Green"}]' --looked-up '["ticket:'$TICKET' does not name one.", "No document mentions signs."]'
```

Give a `--deadline` when the work cannot wait. With `--on-silence` you say what happens if nobody answers: `"wait"`, `"stop"`, or `{"take": 0}` for an option that is safe to take. No answer never counts as an approval.

## Answer

```sh
plumbline decisions list --mine
plumbline decisions answer $ASKED 0 --comment "The shops cannot replace their signs this year"
plumbline decisions list --about ticket:$TICKET
```

If none of the options fits, answer in your own words, up to 200 characters. That can be a question back. It becomes one more option, so its number is how many there are. What approves something, and what a workflow asks, takes only its own options.

```sh
WHERE=$(plumbline decisions ask ticket:$TICKET "Where does the logo go?" '[{"label": "On the door"}, {"label": "On the bags"}]' --only id)
FIRST=$(plumbline decisions answer $WHERE 2 --own-words "On both, if it stays under 200 euros" --only id)
```

Whoever asked reads the answer in the inbox. An agent that works over MCP is told with the next thing it does, under `_answers`, once. Other programs ask for what they have not read, and say that they did. `heard_at` of a decision is when that was.

```sh
plumbline decisions answers
plumbline decisions heard --decisions $FIRST
```

Think better of it later, and change the answer. The first one stays on record, and a new decision that replaces it has the new answer. Whoever asked is told, and nothing that was done meanwhile is taken back. If an agent handed in or finished a ticket with the old answer, `decisions get` lists it under `built_on`. Add `--send-back` to give each such ticket to its agent again, which reads the new answer first. Without it, whoever looks at that work sees that an answer behind it was changed. An approval cannot be changed this way, because it let something happen already.

```sh
plumbline decisions change $FIRST 0 --comment "The bags cost too much"
```

To ask something new instead of an earlier question, name the old one.

```sh
AGAIN=$(plumbline decisions ask ticket:$TICKET "Which color, now that the signs are paid for?" '[{"label": "Blue"}, {"label": "Green"}]' --instead-of $ASKED --only id)
plumbline decisions withdraw $AGAIN
```

## Settle the same question in advance

If you always say yes to the same kind of question, say so once, with limits. Only a person can, on the page of a decision or under Decisions, Standing answers. Whoever asks then names what an option would do with `does`. Plumbline tries it without keeping anything, shows what it touches, and compares that with your limits. The words of the question count for nothing.

```sh
UNTIL=$(date -d "30 days" +%s000)
plumbline decisions set-standing tickets.cancel '["team:core"]' 5 $UNTIL "Duplicates can always be reopened"   # refused, so do it on its page
STANDING=$(plumbline decisions standing --only 0.id)
TWICE=$(plumbline tickets create core "Choose a color for the logo" --only id)
plumbline decisions ask ticket:$TWICE "Cancel this duplicate?" '[{"label": "Leave it"}, {"label": "Cancel it", "does": {"operation": "tickets.cancel", "inputs": [{"ticket": "'$TWICE'", "reason": "Twice"}]}}]'
plumbline decisions standing
plumbline decisions list --standing $STANDING
plumbline decisions end-standing $STANDING "I want to look at these again"   # refused, until a person confirms it
```

When a run asks, the question is answered at once, says whose standing answer it was, and nobody is told. That run may do no more of it than you allowed, however it goes about it. If several standing answers let it go on, their limits never add up. Anything beyond goes to a person, and so does everything about what a person asked again. An agent that works from outside has no run that could be held to the limits, so its questions go to a person too.

If you end or change a standing answer, runs that it let go on ask again before the next thing they do.

It covers only everyday work that can be put right afterwards, never an approval, and it ends when you could no longer answer such questions yourself. Agents can propose one with `rules propose`. After you say yes three times in a row, Plumbline offers one.

## Answer several at once

If a step of a workflow asks about many cases, such as one refund after another, each is a question of its own. Now shows three or more of them on one page, each with what was found out for it. `alike` in `home show` has the same `key` for those that belong together. Answer each by itself.

If several ask the same, with the same options, in the same place, and about the same kind of thing, [Now](home.md) shows them as one question, with everyone who asks and what each will do. `same` in `home show` lists them. One answer settles all that you name:

```sh
ONE=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
TWO=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
plumbline decisions answer-together --option 0 --decisions $ONE --decisions $TWO
```

What a workflow asks about two different things, such as two tickets, stays two questions, each with what its run found out under `found`. Leave one out to answer it separately. A question that approves something, or that needs a person to confirm who they are, is never put together with others.

## In a workflow

A step with `ask` puts its question in the discussion of the run and waits. The next steps can use the answer.

```toml
[[steps]]
id = "ship"
ask = { question = "Ship version 12 to customers?", options = ["Ship", "Hold"], recommend = "Hold", hours = 24 }
```

Without an answer within 24 hours the step fails. When the run is stopped, the question is withdrawn. [Workflows](workflows.md) has more about steps.

## See how much an agent asks

For an agent, or a workflow as `workflow:ID`: how many questions it asked in the last 12 weeks, how long they waited, and how often the answer was the one it had recommended. One whose advice is always taken may not need to ask.

```sh
BOT=$(plumbline access add-member Bot agent --only id)
plumbline decisions questions member:$BOT
plumbline decisions list --by member:$BOT
```

## Pass a question on

When several people were asked, or a whole team, say that you will answer. The question then waits only for you, and the others see that you have it. Give it back if you cannot.

```sh
OPEN=$(plumbline decisions ask ticket:$TICKET "Which hinge?" '[{"label": "Brass"}, {"label": "Steel"}]' --only id)
plumbline decisions take $OPEN
plumbline decisions give-back $OPEN
```

A question that a team was asked and that nobody takes within 4 hours moves on to one person who may answer it, and after 4 more hours to another. It never goes to an agent.

Hand a question to someone who knows better, or all of yours for a while, such as when you are on leave. Whoever gets it has to be able to write where it was asked. Whoever asked sees who has it now.

Whoever answers for you for a while also decides what your agents need: more money for a task, what an agent that gets nowhere should do, and access that they could give themselves. They also decide whether access tokens of your agents work longer, whether what an agent kept trying was harmless, and what agents that get in each other's way should do. They cannot change your agents, pause them, or sign in as them. When you are back, `home.away` lists what they decided. What nobody decides within a day is also asked of those who manage the organization.

```sh
ZOE=$(plumbline access add-member Zoe person --only id)
plumbline access give team:core '{"member": "'$ZOE'"}' write
plumbline decisions hand-over $OPEN $ZOE --why "Zoe chose the last ones"
plumbline decisions stand-in --to $ZOE --until $UNTIL
plumbline decisions stand-ins
plumbline decisions stand-in
```
