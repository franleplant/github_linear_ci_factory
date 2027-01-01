# Budgets

A budget limits what work may cost, before the money is spent.

## Set one

The organization, a team, a repository, a workflow, or a single run can have one. It starts again every 30 days, unless you give another number of `--days`.

```sh
plumbline budgets set team:core 200
plumbline budgets set org 1000 --days 7
plumbline budgets get team:core
plumbline budgets list
```

Work has to fit in every budget it falls under. Before a step starts, the most it could cost is set aside, so several steps at once cannot spend more than there is.

Amounts are read in millionths of a dollar. `spent` is gone, and `aside` is held for steps that are running.

## When it is used up

Work that does not fit is paused, not lost. Its run says which budget is in the way. See what waits, how far each is, and what it still needs:

```sh
plumbline budgets waiting team:core
```

What is urgent comes first, then what other tickets wait for. `rest` is what the remaining parts may cost, if they cost as much as those that are done. `until` says when it is given up if it still waits.

A person who manages the place then lets it go on. `--dollars` adds money only until the budget starts again:

```sh
plumbline budgets let-go-on team:core --dollars 20
```

Name runs with `--runs` to have only those go on. The rest waits until they are over or the budget starts again, and so does all new work that spends from this budget. Without runs, everything goes on.

To allow more for good, raise the budget. Or wait until it starts again, and everything goes on by itself.
