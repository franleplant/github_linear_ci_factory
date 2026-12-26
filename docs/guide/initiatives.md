# Goals and the roadmap

A goal is what several [projects](projects.md) serve, such as entering a new country. It can span teams. Commands and tools call it an initiative.

## Set a goal and add projects

```sh
GOAL=$(plumbline initiatives create "Sell in Brazil" --teams core --goal "Shops there can pay and be paid" --target 2030-12-13 --only id)
PIX=$(plumbline projects create "Pay with Pix" --teams core --initiative $GOAL --target 2030-09-27 --only id)
plumbline projects create "Invoices in Portuguese" --teams core --initiative $GOAL --after $PIX
```

## See how far it has come

```sh
plumbline initiatives get $GOAL
```

`now` says whether the goal moves, waits for a person, is paused, or is stuck, and who works on it. This comes from what happened to its tickets, not from what someone typed: a goal is stuck when work is left, nobody holds any of it, no person was asked for anything, and nothing moved for a day. Waiting for a review that only agents were asked for counts as moving for two hours, and `on_agents` names those changes. Where someone holds a ticket and nothing was heard from them for two hours, `silent` names them, and holding it does not count as work. Where someone marked the goal or a project otherwise, `doubt` says how the record disagrees.

It lists each project with how far it is and whether it is likely to be late. The percentage counts a project with many tickets for more than one with few.

The roadmap shows every goal with its projects, what each has to wait for, and when each is likely to be done.

```sh
plumbline initiatives roadmap
```

## Change or end it

```sh
plumbline initiatives edit $GOAL --target 2031-02-28
plumbline initiatives edit $GOAL --over
plumbline initiatives roadmap --over
```

A goal that is over leaves the roadmap unless you ask for those too. Its projects stay as they are.
