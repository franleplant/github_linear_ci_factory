# Whether Plumbline keeps its own rules

Plumbline was built from models of its rules: only one holds a ticket at a time, nothing starts before what it waits for is finished, and nothing waits for itself in a circle. A merge queue only merges exactly what passed every check. Runs of a workflow about the same thing take turns, and nothing goes on in one that was stopped. Every server also carries the models of these rules and holds its own log against them, all the time.

## See what it says

```sh
plumbline conformance get
```

`models` has one entry each for tickets, merge queues and runs of workflows. `allowed` counts the steps that a model allows, and `not_allowed` those that it does not. `items` lists the latter, with the object, the name of the step, the position in the log, and the version of the model. Anything there is a mistake in Plumbline and not something a person did. `reached` and `length` say how much of the log was read.

`covers` says what is checked and what is not. `unknown` counts steps from a time when Plumbline wrote down too little to judge them.

On screen it is on the page of the audit log, under Organization. It takes manage access to the organization.

## When something is listed

1. Look at what it names, and put right by hand what is wrong. Plumbline changes nothing by itself.
2. Report it with the position and the version. Both together are enough to repeat it.

Each one is also in the audit log as `conformance.not_allowed`, so [another service](outgoing.md) can be told.
