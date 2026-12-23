# Initiatives and the roadmap

An initiative is a larger goal that several [projects](projects.md) serve, such as entering a new country. It can span teams.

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
