# Flags on the work of agents

A flag says that an agent did something a person should look at. It is a reason to look, and does not say that something is wrong.

Four things are flagged:

- An agent keeps trying what it was refused.
- Something on its machine tried to reach a blocked address.
- It reports something that is not on record, such as a ticket it never made.
- It weakens or removes a check that its change had failed.

## See what waits

People find open flags first on the Agents page and in their inbox. This lists the same.

```sh
plumbline flags list
plumbline flags list --decided
plumbline flags get FLAG   # refused, as there is no such flag yet
```

What an agent was refused is counted wherever it works: in Plumbline, in a program of its own, or elsewhere. For one that works elsewhere there is one flag, whatever it tried, and only those who answer for it or manage the organization see it. To stop it, pause it from the flag or with `plumbline agents pause`. What a paused agent tries is not counted.

A flag names every run involved, and each action in it leads to its place in the record. If you cannot read a part, it says that a part is hidden.

A run can succeed and still have a flag. Before you rely on what a run says, ask about it:

```sh
plumbline flags on-runs '["RUN"]'   # with the runs that `plumbline runs list` names
```

## Decide

Read what happened, then say whether it was harmless or a problem, and why. You can decide again later. Every decision stays on record.

Only a person can decide, on screen, so these are refused in a program. An agent is given a link for you instead.

```sh
plumbline flags decide FLAG --harmless --reason 'I asked for it'   # refused
plumbline flags accept FLAG 'the last commit'   # refused
```

Where several agents did the same, `--also` names the other flags that the same is true of. All of them are decided, or none. To tell the whole team what to do instead, see the guide about corrections.

After a problem, `accept` says that one version is repaired. It has to be a later one than any that was there when it was called a problem. Only that version goes out. If someone calls it a problem again, it has to be accepted again.

## Choose what is watched for

`flags watched` shows what is flagged, how often each kind was harmless, and what nobody watches for.

```sh
plumbline flags watched
```

Someone who manages the organization can turn a kind off, or have the results of flagged work wait until a person has looked. Results that wait do not merge, are not deployed, and change nothing outside Plumbline. A deployment that brings such work waits too, and going back to an earlier version never does. The change needs a reason, which everyone it holds up can read.

```sh
plumbline flags watch --policy '{"hold": true, "other_than_sponsor": false, "off": []}' --reason 'Look before it goes out'   # refused
```
