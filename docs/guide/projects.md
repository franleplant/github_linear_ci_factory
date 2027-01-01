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

## Is the goal reached?

That every ticket is closed does not say that the goal is reached. Whoever leads the project is asked, in their inbox, and `outcome` in this answer has what to look at first.

```sh
plumbline projects get $PROJECT
```

`cancelled` are the tickets that will not be done, each with the reason that was given. `finished` says for each other ticket what it rests on, those with most against them first: something is left, a guess, only an agent's word, a person's word, or something that shows it. `hidden` is how many tickets you cannot see. There is no `outcome` while a ticket is open, unless an agent says that the project is over.

Say that it is reached with `projects edit`, or open a ticket again, or have more tickets proposed. An agent can mark a project as done or cancelled too, but the person who leads it is still asked. They are asked again if a ticket is closed after they said that it is reached.

Some goals show only later, such as "in January, twenty orders come this way". Then say on which day to look again, and what should be true then. An agent that you name begins to look it up on that day. It can only read.

```sh
plumbline projects look-again $PROJECT 2031-02-01 --what "Twenty orders came in January"   # refused
```

Only a person can say that, with their own sign-in. Until that day nobody is asked. Only if an agent says meanwhile that the project is over, whoever leads it is asked at once. If someone else chose the day, they are told. From that day on they are asked whether it is reached, also if tickets are open again or someone said already that it is done. `look_again` in the project says who chose the day, what should be true, how it goes with the agent (`went`), and what it found, if you can see everything that it read. Marking the project as done, giving it up, or choosing another day answers it.

## Put it first

When one project suddenly matters most, look at what putting it first would do: which of its tickets agents take next, what those wait on elsewhere, how many agents hold no ticket, and which projects wait longer. Then do it, and say why.

```sh
plumbline projects first $PROJECT
plumbline projects put-first $PROJECT "The old checkout is switched off in two weeks"   # refused
```

Only a person can put a project first, with their own sign-in. A program or an agent that acts for you is refused and given a link for you.

Whoever takes the next ticket of its teams gets one of these, and reads why. No priority changes, so its tickets keep their own order, and one that you add later counts too. Urgent tickets of others still go ahead, and nobody has to drop what they hold. It ends at the time you give in `--until`, when the project is paused or over, or when someone says so.

```sh
plumbline projects not-first $PROJECT   # refused
```

## Say how you see it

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

Nobody has to look for this. Once a day it is worked out anew whether a project can still be done by its date. When it cannot, even if the coming weeks go well, whoever leads it finds it in their inbox and on [Now](home.md), or whoever created it if nobody leads it, or whoever answers for that agent. They are told once, and again only when it is twice as late and a week more. It leaves them when the date moves, when it can be in time again, or when a person says on screen, with their own sign-in, that the date stays:

```sh
plumbline projects edit $PROJECT --target 2026-01-15
plumbline projects keep-target $PROJECT   # refused
```

That it is late is still shown to everyone, with who said that the date stays. Or give it a day that can hold:

```sh
plumbline projects edit $PROJECT --target 2030-06-28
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
