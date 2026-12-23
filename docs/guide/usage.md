# Usage

Usage shows what runs took: time, cost and waiting, and what would reduce them.

## See it

For everything you can see, or one place or workflow. The last 30 days are shown if you do not say.

```sh
plumbline usage get
plumbline usage get --place team:core --days 7
```

`suggestions` names the workflows where a change would help most, and which change.

To limit what may be spent, set a [budget](budgets.md).
