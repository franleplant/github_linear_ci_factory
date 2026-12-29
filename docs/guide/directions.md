# Changes of direction

A change of direction gives the goal of a [project](projects.md) other words, stops work on it, or takes it up again, together with every ticket, run and pull request that serves it.

## Say what should change

When the goal itself is no longer right, or work on it should stop, say so in one place. Nothing happens yet. You see what it means for each ticket: who holds it, the runs and pull requests about it, and what was spent.

```sh
PROJECT=$(plumbline projects create "Pay by card" --teams core --goal "People anywhere can pay by card" --only id)
DOLLAR=$(plumbline tickets create core "Accept dollars" --project $PROJECT --only id)
CHANGE=$(plumbline directions propose $PROJECT new_goal "We only sell in Europe" --goal "People in Europe can pay by card" --only direction.id)
plumbline directions get $CHANGE
```

## Alter what it means

Alter whatever does not fit. A ticket can stay (`keep`), say something else (`rewrite`), go to the backlog (`aside`), or be cancelled (`cancel`). Those who work on it go on, stop, or start over. New tickets come along in `--new`.

```sh
plumbline directions alter $CHANGE --tickets "[{\"ticket\": \"$DOLLAR\", \"fate\": \"cancel\"}]" --new '[{"title": "Accept Swedish krona"}]'
```

## Agree

A person agrees to it on the page of the change, exactly as it was shown. If a ticket, a run or a pull request changed since, the agreement is refused and says what is different. An agent can propose and alter, and cannot agree:

```sh
SEEN=$(plumbline directions get $CHANGE --only seen)
plumbline directions agree $CHANGE "$SEEN"   # refused
# A person agrees to it in Plumbline, on the page of the project.
```

They agree for what they may change themselves. The rest waits for someone who may. Agents at work are told what changed and why. Runs that stop are paused and keep what they made, and a later change with the kind `go_on` takes them up again.

What stops leaves the merge queue and no longer merges by itself, until someone asks for that again. Nobody is asked to review it meanwhile.

## How agents hear of it

An agent that Plumbline runs is told in its run, or before its next task. One that works elsewhere gets it over MCP with the next answer, whatever it asked for, in `_from_a_person`. A program that uses the API or the command line asks for it and says what it read:

```sh
plumbline directions mine
plumbline directions heard $CHANGE
```

The page of the change says for each ticket whether the agent that held it knows it yet, and what that agent holds now. That it knows it does not mean that it follows. Work that goes on all the same stands first.

## Drop it, or look back

```sh
plumbline directions drop $CHANGE
plumbline directions list $PROJECT
```

The list has every version of the goal, who changed it, and why.
