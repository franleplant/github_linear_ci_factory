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

Work that does not fit is paused, not lost. Its run says which budget is in the way. Raise that budget, or wait until it starts again, and it goes on.
