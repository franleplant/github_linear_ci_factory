# Looking at what nobody looked at

With many agents, much of their work ends without a person having seen it. A spot check picks a share of that work at random, once it has ended, and asks a person whether they would have accepted it. So you learn how good the rest is without reading all of it.

On screen, open Agents, then Spot checks.

## Set how much is picked

A person sets the share for each risk, in percent, for the whole organization or for a place in it. A higher risk never has a smaller share than a lower one. Saying why is part of it, and the share is a rule like any other.

```sh
plumbline spotchecks policies
plumbline spotchecks set-policy org '{"low": 5, "medium": 20, "high": 100}' 'Nobody reads all of it.'   # refused, as only a person may
```

What counts is a change that merged, and a ticket that agents closed, without a person having looked. Until a share is set, nothing is picked or counted.

## Look at one

```sh
plumbline spotchecks list
plumbline spotchecks list --which done
```

`asked` names the one person who is asked. Anyone else may look instead if they can read the work and took no part in it. Whoever worked on it, or answers for an agent that did, may look only when nobody else can, and the result says so.

```sh
plumbline spotchecks look pull:12 VERSION true   # refused, as only a person may
```

If you would not have accepted it, say why. Then [correct the agent for good](corrections.md), or take the change back.

## Read the numbers

`counts` says how much ended unseen, how much of that was picked and looked at, and how much of it would have been accepted. With `too_few`, so little was looked at that it says nothing about the rest.

## See that nothing was held back

The server picks by signing the name and the version of the work, so no agent can know it before the work has ended. The answer has the signed text, the signature and the key, and anyone can check that the choice follows from them:

```sh
plumbline spotchecks get pull:12   # refused, as no such work was counted yet
```

The first four bytes of the SHA-256 of the signature are a number, and its remainder after dividing by 10,000 is `draw`. It is picked if `draw` is below 100 times the share.
