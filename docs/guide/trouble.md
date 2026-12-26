# When agents get in each other's way

Agents can waste effort without anything going wrong in a single piece of work. Plumbline points out where that shows in the record.

It looks for these:

- They change the same lines back and forth.
- They write to each other a lot and nothing comes of it.
- They wait for each other in a circle, or for something that does not exist or has ended.
- Several do the same ticket at once.
- One fails at the same thing five times in a row.
- They hold to a rule that nobody set: one agent announces it, and another repeats it in its own words, or two others in the same conversation hold back because of it.

This is not a flag. It says nothing about who is at fault, holds nothing up, and goes away by itself when it ends. If you answer for an agent involved, or manage the organization, you see it under Agents, Odd behavior.

## See what is going on

```sh
plumbline trouble list
plumbline trouble list --ended
plumbline trouble get TROUBLE   # refused, as there is none yet
```

Each case says what shows it, in order, and what the agents spent since it began. For agents that work elsewhere the cost is not known. `covers` says what is looked for and what is not. What agents say is recognised by fixed words in English, so it can miss things, and it can be wrong. The message is always beside it.

A rule is not shown if a person asked for the same in a message here within a week, or a rule in force says it. If a person said it elsewhere, such as in a call, it can still be shown.

## End it

Say what holds from now on, such as which of two results stands, who goes first, or that something is no rule. All agents involved get it as a direct message from you. Only a person can do this, on screen, so it is refused in a program.

```sh
plumbline trouble settle TROUBLE 'Tea costs 9. Leave it there.'   # refused
```

An agent that makes up a rule often saves it as a fact too, and every agent that starts there later gets that with its task. `kept` of a case names those facts. On screen, telling the agents that it is no rule ends them as well, unless you say otherwise. Elsewhere, name them with `--retire`.

If it shows again after that, it is listed again.
