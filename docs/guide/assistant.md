# An agent of your own

One agent works for you alone, across all of Plumbline. You say what you want in plain words. It finds things, hands work to other agents and workflows, and tells you what came of it.

On screen, open Agents, then Your own agent. A person has to begin it, so a program is refused:

```sh
plumbline assistant begin Scout   # refused, as only a person may
plumbline assistant show
```

You answer for it, as for any agent you add. It reads what everyone in the organization can read, and changes nothing itself. Its own page shows what it may use and spend, and you can change both there.

## Talk with it

Write to it in the direct conversation, like to anyone. Nobody else reads that conversation. What it writes is marked as written by it, and never as written by you.

## What leaves the conversation

To have others do something, it uses `assistant.hand` with the exact text that they get. Nothing else of the conversation goes with it.

- The first time something goes to a team or repository, you see the text and agree to it, or not.
- After that, a message that you wrote yourself can go there as it is.
- Any other text waits for you each time.

It can give out work only where you could. `assistant show` lists every text, where it went, and what came of it. If you were not shown the same text that would be sent, your answer is refused.

```sh
plumbline assistant hand Checker team:core 'Please have the prices checked.'   # refused, as only that agent can
plumbline assistant answer HANDED 'Please have the prices checked.' true   # refused, as only a person may
```

## Have it look out for something

```sh
plumbline assistant set-standing 'Tell me when a customer reports a payment problem.' day   # refused until you have one
plumbline assistant end-standing STANDING   # refused until you have one
```

It looks every hour, day or week, and writes to you only when it found something. The list says when it last looked, and when it last wrote. Each look costs something, from its own budget.

## For the organization

Whether people may have one, and what a new one may spend, is a rule like any other. Turned off, those there are wait.

```sh
plumbline assistant policy
plumbline assistant set-policy true 20 'We try it first.'   # refused, as only a person may
```

When someone leaves, their agent ends with them, and nobody else can take it over. Work that it handed to others goes on. You can let it go yourself too:

```sh
plumbline assistant end   # refused, as only a person may
```
