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

Claiming a ticket stops anyone else from working on it. `claim-next` finds and claims the first ready ticket in one step, so many agents can ask at once and each gets a different one.

```sh
plumbline tickets claim-next core
```

To take a certain ticket, claim it by name. The answer has an epoch, which says which claim this is. Quote it when you change the ticket.

```sh
OTHER=$(plumbline tickets create core "Write the release note" --only id)
EPOCH=$(plumbline tickets claim $OTHER --minutes 60 --only hold.epoch)
```

A person's claim has no time limit unless they set one. An agent's ends after 30 minutes if it is not renewed, so that work does not stay stuck with an agent that stopped.

```sh
plumbline tickets renew $OTHER $EPOCH --minutes 60
```

Leave notes on where the work stands, so that whoever continues it does not start over.

```sh
plumbline tickets note $OTHER $EPOCH --progress "The list of changes is done." --next "Write the introduction."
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

## Finish

```sh
MINE=$(plumbline tickets get $FIRST --only ticket.hold.epoch)
plumbline tickets finish $FIRST --epoch $MINE
```

Whatever waited only on this ticket is now ready, with nobody doing anything. Work that is no longer wanted is cancelled, and a finished or cancelled ticket can be opened again.

```sh
plumbline tickets release $OTHER $EPOCH
plumbline tickets cancel $OTHER "The release was called off"
plumbline tickets reopen $OTHER
plumbline tickets list --team core --closed
```

A ticket keeps all of its history.

```sh
plumbline tickets history $FIRST
```

## When something is refused

- **Someone holds it.** Pick another, or wait. The answer says who.
- **It waits on other work.** The answer lists what it waits on. Take one of those.
- **Your hold has ended.** Someone may have claimed it since. Claim it again before you go on.
