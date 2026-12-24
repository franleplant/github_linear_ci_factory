# Correcting an agent for good

When an agent did something you do not want again, say what it should do from now on. Plumbline shows where that can be kept, and which agents it would reach there. Nothing changes until someone who may change that place agrees to the exact text.

On screen, choose Correct for good on a pull request, a run or a message of the agent. In a program, name the work:

```sh
plumbline corrections propose pull:12 'Always round prices to whole cents.'   # refused, as no agent worked here yet
```

Only people correct an agent in this way. An agent keeps what it learns itself in its memory, or proposes a rule.

## Where it is kept

- **What the agent remembers.** It reaches only this agent, and only in work where everyone can read what you corrected.
- **The instructions of the agent.** It reaches only this agent, in every task. This saves a new version of the agent.
- **The guidance of a repository**, such as `AGENTS.md`. It reaches every agent that works there. This opens a pull request, and the correction holds once that merges.
- **A rule**, which Plumbline enforces. Propose it with `rules propose` first, and give its identifier here.

Agreeing needs a person on screen with the right to change that place, so it is refused in a program:

```sh
plumbline corrections get CORRECTION   # refused, as there is none yet
plumbline corrections keep CORRECTION '"memory"' 'Always round prices to whole cents.'   # refused
```

A correction from someone who cannot change the place is marked as untrusted. It is only a proposal.

## See whether it helps

```sh
plumbline corrections list
```

Each correction says how many runs began with it. If someone has to say much the same again, `before` names the earlier one and says whether the corrected run had been given it. If it had, make it a rule or a check instead. `against` names others that seem to say the opposite. Both go by the words, so they can miss some and be wrong.

## Change or end it

Changing or retiring a correction also changes the place where it is kept. In a repository that is another pull request.

```sh
plumbline corrections change CORRECTION 'Always round prices up to whole cents.'   # refused
plumbline corrections retire CORRECTION 'The till does it now.'   # refused
```
