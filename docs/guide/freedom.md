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

It counts changes that merged and tickets that the agent closed, by place and risk. A change counts as bad if it was taken back, or if a person who looked at it in a [spot check](spotchecks.md) would not have accepted it.

## What the numbers speak for

- With fewer than 20 pieces of work, nothing is said for more, however good they are.
- More freedom is offered with at most 1 bad in 20.
- Less is advised after 2 bad ones, if they are at least 1 in 5.

Nothing changes by itself for the better. The page offers the policy that would let the agent merge such changes alone, and a person agrees to it, with a reason. It is a [rule](rules.md) like any other.

## How it is lost

A policy for [merging without a person](pulls.md) says after how many bad results, within how many days, it stops holding for an agent. The policy itself stays as it was agreed, and goes on for others. Whoever answers for the agent is told, and those who manage the place find it on Now.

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
