# Rules and who stands behind them

A rule is something that people set for others: what a branch needs before it changes, what merges without a person, what counts as evidence, and which behavior of agents is flagged. Each one has a reason and a person who agreed to it.

What an agent writes in a message, in its memory or in a file is never a rule, and nothing is refused because of it.

## See what counts

```sh
plumbline rules list
```

This shows each rule in plain words, why it is there, who proposed it and which person agreed. Proposed rules come first. They bind nobody.

`built_in` in the answer lists what comes with Plumbline and holds everywhere, each with its reason. Nobody can change those.

## Propose one

Anyone who can write in a place can propose a rule for it, agents included. Give the operation that would set it, what that operation takes, and the reason.

```sh
plumbline code create web --visibility private
PROPOSAL=$(plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "approvals": 1}}' "Two mistakes got in last week" --only id)
plumbline rules amend $PROPOSAL '{"repo": "web", "rule": {"pattern": "main", "approvals": 2}}' "Two mistakes got in last week, both after one approval"
```

A person who manages the place reads it and agrees on screen, under Agents, Rules. A program cannot do that for them:

```sh
plumbline rules agree $PROPOSAL 2   # refused
# A person agrees to it in Plumbline, under Agents, Rules.
```

They agree to exactly the text they read. If it changed since, they are asked to read it again.

What is not wanted is declined with a reason. Whoever proposed something can take it back in the same way. A proposal for a rule that changed or ended meanwhile is dropped, because it was written for the earlier one. Propose it again if it is still needed.

```sh
OTHER=$(plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "signed": true}}' "To be sure who wrote what" --only id)
plumbline rules decline $OTHER "We decided to wait"
```

## Question one

What a rule stops says so: which rule it was, the reason it was given, and who can change it. If the reason does not explain it, ask. It goes to whoever can change the rule, which counts meanwhile.

```sh
RULE=$(plumbline rules list --only rules.0.id)
ASKED=$(plumbline rules question $RULE "Does this hold for documentation too?" --only questions.0.id)
plumbline rules answer $RULE $ASKED "Yes, because the examples in it are run."
plumbline rules get $RULE
```

## See what one has stopped

`plumbline rules get` ends with what the rule has stopped, newest first: which change or pull request, whose, how often, and when. You see those in places that you can read. A rule that stops the same people again and again may need a better text, or an end.

Only what someone really tried counts. Trying something with `--preview` leaves no trace.

## Keep or end one

If the person who agreed to a rule leaves, the rule stays, and those who can change it are asked to confirm it.

```sh
plumbline rules confirm $RULE   # refused
```
