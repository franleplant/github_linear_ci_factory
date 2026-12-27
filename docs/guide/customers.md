# Customer requests

What customers ask for is kept with who asked, how much it matters to them and where they said it, and is linked to [tickets](tickets.md) and [projects](projects.md).

Everyone who can see a ticket sees how many customers want it. Who those customers are is kept in a place of its own, which only administrators can see until they let others in.

## Add a customer

```sh
ANN=$(plumbline customers save Acorn --email ann@acorn.example --only id)
plumbline customers list
```

You are in touch with them, unless you name someone else with `--contact`. To let a team see customers and record what they ask for:

```sh
plumbline access give customers '{"team":"core"}' write
```

## Record what they ask for

```sh
WISH=$(plumbline tickets create core "Print a receipt" --unrelated --only id)
ASKED=$(plumbline customers ask $ANN "Can I print it?" important elsewhere --about ticket:$WISH --only id)
plumbline customers wanting ticket:$WISH
plumbline customers get $ANN
```

If there is no ticket for it yet, this creates one that is linked to the request. Everyone in the team reads the ticket, so its title and description leave out who asked:

```sh
ALSO=$(plumbline customers ask $ANN "Can I pay by invoice?" nice_to_have elsewhere --only id)
plumbline customers create-ticket $ALSO core "Pay by invoice"
```

`plumbline customers list` says for each customer how many of their requests are still open, and how many of those they cannot go on without.

What someone writes to a team by email or through its public form is recorded by itself, if the address is that of a customer. In lists of tickets, sort by `wanted` to see first what most customers want.

## Tell them that it is there

When all that a request is linked to is over, something of it was done, and what was merged for it runs in production, whoever is in touch with the customer gets a draft. Where Plumbline deploys the code to no [production target](deployments.md#say-what-counts-as-production), merged is enough. If a deployment goes back before the message went out, the draft is dropped. The same happens if someone links a request to work that was done before. It waits under "What needs you" and on the customer's page. If the work is taken up again before the message went out, the draft is dropped.

```sh
plumbline tickets claim $WISH
plumbline tickets finish $WISH --anyway "It works, and has no pull request"
DRAFT=$(plumbline customers get $ANN --only news.0.id)
```

A person reads the draft, changes it if they like, and sends it in Plumbline. Nothing goes out otherwise:

```sh
plumbline customers tell $DRAFT email   # refused
```

A person who may manage customers can let a workflow send messages without anyone reading them first:

```sh
plumbline customers senders
plumbline customers let-send WORKFLOW --allowed   # refused
```

## Remove a request or a customer

A request that was recorded twice can be removed again:

```sh
plumbline customers remove-request $ASKED
```

Removing a customer also removes what they asked for and every message to them. Tickets stay.

```sh
plumbline customers remove $ANN
```
