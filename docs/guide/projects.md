# Projects

A project gathers the tickets that lead to one result, across as many teams as it takes. Plumbline works out how far it has come and when it is likely to be done, from the work itself.

## Start a project

Name it, say which teams work on it, and what should be true when it is done. The first team leads it.

```sh
PROJECT=$(plumbline projects create "Faster checkout" --teams core --goal "Paying takes one page" --target 2030-06-28 --milestones '[{"name": "Try it with ten shops", "date": "2030-05-31"}]' --only id)
```

A date is a year, month, and day. It is what you aim for, and Plumbline never moves it. When someone else does, the project keeps what it was, and its lead is told.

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

## When it is late

```sh
plumbline projects get $PROJECT --only slip
```

`late` says by how many days it is likely to miss its date, at least and at most. The rest says what moved it: tickets that were added after it began, and by whom (`grown`), the longest wait for an answer (`waited`), and every change of its date (`moved`).

Then something has to go, or the date has to move. Try it before you decide: this changes nothing, and says when the project would likely be done without these tickets.

```sh
plumbline projects without $PROJECT $CARDS
plumbline projects leave-out $PROJECT $CARDS
```

What you leave out goes to the backlog, so nobody begins it. A ticket that someone works on stays, and so does one that others in the project wait on. The project lists what was left out, and it can come back.

```sh
plumbline projects take-back $PROJECT $CARDS
```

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

When the goal itself is no longer right, or work on it should stop, change it in one place, with everything that hangs on it. See [Changes of direction](directions.md).

## End it

When it is over, set its state to `done` or `cancelled`. It leaves the list, and is found again with `--over`.

```sh
plumbline projects edit $NEXT --state cancelled
plumbline projects list --over
```

Several projects can serve one goal. See [Goals and the roadmap](initiatives.md).
