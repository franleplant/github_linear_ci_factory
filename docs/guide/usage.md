# Usage

Usage shows what runs took and cost, who the money was spent for, and what would reduce it.

## See it

For everything you can see, or one place or workflow. The last 30 days are shown if you do not say.

```sh
plumbline usage get
plumbline usage get --place team:core --days 7
```

`suggestions` names the workflows where a change would help most, and which change.

To limit what may be spent, set a [budget](budgets.md).

## What it costs, and who it was for

```sh
plumbline usage costs
plumbline usage costs --place team:core --days 7
```

This splits spending into models and machines, by team, repository, workflow, agent and person. A person is whoever asked for the work or started it. For work that nobody started, it is whoever answers for the workflow or agent. Where a whole team answers for an agent, no one person is named.

It also has how much is stored in each repository, measured once a day, and how far each budget is used up. Files in conversations are counted together, so that private ones stay unknown.

Whoever manages a budget is told in their inbox when four fifths of it are spent, and when work begins to wait for it.
