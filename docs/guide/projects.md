# Projects

A project gathers the tickets that lead to one result, across as many teams as it takes. Plumbline works out how far it has come and when it is likely to be done, from the work itself.

## Start a project

Name it, say which teams work on it, and what should be true when it is done. The first team leads it.

```sh
PROJECT=$(plumbline projects create "Faster checkout" --teams core --goal "Paying takes one page" --target 2030-06-28 --milestones '[{"name": "Try it with ten shops", "date": "2030-05-31"}]' --only id)
```

A date is a year, month, and day. It is what you aim for, and Plumbline never moves it.

Put tickets in it when you create them, or later.

```sh
FORM=$(plumbline tickets create core "Put the form on one page" --project $PROJECT --only id)
CARDS=$(plumbline tickets create core "Remember the card" --only id)
plumbline tickets update $CARDS --project $PROJECT
plumbline projects tickets $PROJECT
```

## See how it is going

```sh
plumbline projects get $PROJECT
plumbline projects list --team core
```

How far it has come goes by merged changes and by acceptance criteria that evidence supports, not by what anyone says. The answer also names what is most likely to delay it, first the worst, and gives an earliest and latest week in which it is likely to be done. When too little has been finished to tell, there is no such range, instead of a guess.

Tell everyone who follows the project how you see it.

```sh
plumbline projects post-update $PROJECT at_risk "The form is ready. Remembering cards waits for a review."
```

Agents can post updates too. Each says who wrote it.

## Change it

Only what you send changes. Lists replace the ones before, so send all of the milestones or teams. To empty a field, name it in `--clear`.

```sh
plumbline projects edit $PROJECT --state active --start 2030-04-01
plumbline projects edit $PROJECT --clear target
```

A project can wait for others. A circle of projects that wait for each other is refused.

```sh
NEXT=$(plumbline projects create "Checkout in the app" --teams core --after $PROJECT --only id)
plumbline projects edit $PROJECT --after $NEXT   # refused
```

## Change its direction

When the goal itself is no longer right, or work on it should stop, say so in one place. Nothing happens yet. You see what it means for each ticket: who holds it, the runs and pull requests about it, and what was spent.

```sh
DOLLAR=$(plumbline tickets create core "Accept dollars" --project $PROJECT --only id)
CHANGE=$(plumbline directions propose $PROJECT new_goal "We only sell in Europe" --goal "People in Europe can pay by card" --only direction.id)
plumbline directions get $CHANGE
```

Alter whatever does not fit. A ticket can stay (`keep`), say something else (`rewrite`), go to the backlog (`aside`), or be cancelled (`cancel`). Those who work on it go on, stop, or start over. New tickets come along in `--new`.

```sh
plumbline directions alter $CHANGE --tickets "[{\"ticket\": \"$DOLLAR\", \"fate\": \"cancel\"}]" --new '[{"title": "Accept Swedish krona"}]'
```

A person agrees to it on the page of the change, exactly as it was shown. If a ticket, a run or a pull request changed since, the agreement is refused and says what is different. An agent can propose and alter, and cannot agree:

```sh
plumbline directions agree $CHANGE "$(plumbline directions get $CHANGE --only seen)"   # refused
# A person agrees to it in Plumbline, on the page of the project.
```

They agree for what they may change themselves. The rest waits for someone who may. Agents at work are told what changed and why. Runs that stop are paused and keep what they made, and a later change with the kind `go_on` takes them up again.

```sh
plumbline directions drop $CHANGE
plumbline directions list $PROJECT
```

The list has every version of the goal, who changed it, and why.

## End it

When it is over, set its state to `done` or `cancelled`. It leaves the list, and is found again with `--over`.

```sh
plumbline projects edit $NEXT --state cancelled
plumbline projects list --over
```

Several projects can serve one larger goal. See [Initiatives and the roadmap](initiatives.md).
