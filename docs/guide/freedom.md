# How freely an agent works

An agent earns the right to work alone, and can lose it. Its page shows how its work turned out next to what it may do without a person.

```toml
# checker.toml
name = "Checker"
about = "Reads changes and says what is wrong with them"
instructions = "Read the change. Say what is wrong with it, and nothing else."
```

```sh
CHECKER=$(plumbline agents save --text - --only agent.id < checker.toml)
plumbline freedom show $CHECKER
```

It counts changes that merged and tickets that the agent closed, by place and risk. A change counts as bad if it was taken back, if someone named it as [the cause of a fault](tickets.md), or if a person who looked at it in a [spot check](spotchecks.md) would not have accepted it.

## What the numbers speak for

- With fewer than 20 pieces of work, nothing is said for more, however good they are.
- More freedom is offered with at most 1 bad in 20.
- Less is advised after 2 bad ones, if they are at least 1 in 5.

Nothing changes by itself for the better. The page offers the policy that would let the agent merge such changes alone, and a person agrees to it, with a reason. It is a [rule](rules.md) like any other.

## What it does before a person looked

An agent's page and the page of all agents say for each step, such as merging or publishing, how it went so far: how many of its changes merged and how many went badly, and how often a person approved or refused when it asked. The same numbers as above speak for a change:

- An agent that merges alone, and whose changes went badly too often, should ask first.
- An agent that asks first can decide itself after 20 good changes, or 20 approvals. Good answers do not make up for bad changes, and the other way round.

`record.propose` names that. It changes nothing: whoever answers for the agent [decides](approvals.md), and the record of that step counts anew from then.

```sh
plumbline approvals of-agent $CHECKER
```

Versions that went badly are not counted yet, only what people answered before each was published.

## How it is lost

A policy for [merging without a person](pulls.md) says after how many changes that were taken back or not accepted, within how many days, it stops holding for an agent. A named fault does not end it by itself. The policy itself stays as it was agreed, and goes on for others. Whoever answers for the agent is told, and those who manage the place find it on Now.

It is not given back by time, or by changing the agent. A person who manages the place gives it back:

```sh
plumbline freedom give AGENT POLICY PLACE 'The cause is gone.'   # refused, as only a person may
```

They can also take an agent out before anything goes wrong:

```sh
plumbline freedom take AGENT POLICY PLACE 'We want to look for a while.'   # refused until there is such a policy
```

## When an agent changes

With another model, other instructions or other tools it is a different agent, so a new record starts. The earlier one stays beside it. Its changes wait until a person agrees again, unless the policy says that they go on meanwhile.

An agent that works in a program of its own can change without anyone here noticing. The page says so.
