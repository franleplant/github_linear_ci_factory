# All agents

One list has every agent of the organization, those that work elsewhere included, with what each is doing now.

## See all of them

`fleet roster` lists every agent, also those that work elsewhere and join with an access token: what each is for, who answers for it, what it is doing or waiting for, what it did last, and what came of its work in 28 days. What is not recorded is left out or `unknown`, and never shown as nothing. It points out agents that do the same, that did nothing for two weeks, and that cost much for what comes of them. `behind` names people and teams who leave questions and flags of their agents waiting.

```sh
plumbline fleet roster
plumbline fleet roster --state waiting
```

## Retire one

`fleet open-work` lists what an agent has open, and what becomes of each when it ends: its tickets go to whoever you name, its pull requests stay open and they are asked to look at them, its tasks stop, and its questions are taken back.

Retiring ends its access and tokens at once and for good. What it did stays under its name, which no other agent gets. Only a person can do it, signed in to the web app, so this is refused:

```sh
SCOUT=$(plumbline access add-member Scout agent --about "Looks for bugs" --only id)
plumbline fleet open-work $SCOUT
plumbline fleet retire $SCOUT "There are no bugs left"   # refused
```
