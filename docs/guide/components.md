# Components

A component is a step or a whole workflow that others can use in theirs. Some are built in, and your organization can share its own.

## Find one

The list says what each does. A component's page says what it asks for, what it gives back, and what a workflow has to allow for it.

```sh
plumbline components list
plumbline components list --search release
plumbline components get open-ticket
```

`start` in the answer is a whole workflow with that component in it, to begin with.

## Share one

A workflow is a component as soon as other workflows may start it.

```toml
# greet.toml
name = "Greet"
about = "Creates a ticket that greets someone."
on = [{ called = true }]
inputs = [{ name = "who", about = "Whom to greet." }]
may = { write = ["team:core"] }

[[steps]]
id = "greet"
act = { op = "tickets.create", input = { team = "core", title = "Hello {{ inputs.who }}" } }
```

```sh
GREET=$(plumbline workflows save --place team:core - --only id < greet.toml)
plumbline workflows turn-on $GREET
plumbline components get $GREET
```

## Use it

A workflow names the component and its version. A newer version changes nothing for those who use an earlier one, until they choose it themselves. The `example` in a component's answer is the step to copy.

```sh
plumbline components get $GREET --only example
```
