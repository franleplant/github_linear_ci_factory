<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: customers

Everything that can be done with customers. [The guide](../guide/customers.md) explains how it fits together.

## Record a request

Records what a customer asks for, how much it matters to them and where they said it, and links it to tickets and goals. Those show how many customers want them.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_ask` |
| Command line | `plumbline customers ask` |
| API | `POST /api/v1/ORGANIZATION/customers.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `request` | text | Optional. Which request to edit. Leave it out to record one. |
| `customer` | text |  |
| `text` | text | What they ask for, in their words. |
| `matters` | nice_to_have\|important\|blocking |  |
| `said_in` | chat\|email\|form\|service\|elsewhere |  |
| `link` | text | Optional. Where it can be read, such as `message:…` or a web address. |
| `about` | list of text | Optional. The tickets and goals it is about, such as `ticket:k3f9` or `project:p4x2`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `customer` | text |  |
| `text` | text | What they asked for, in their words. |
| `matters` | nice_to_have\|important\|blocking |  |
| `said_in` | chat\|email\|form\|service\|elsewhere |  |
| `link` | text | Optional. The message or the address where it can be read, such as `message:…` or `https://…`. |
| `about` | list of text | The tickets and goals it is about, such as `ticket:k3f9` or `project:p4x2`. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
ASKED=$(plumbline customers ask $ANN "Can I print it?" important elsewhere --about ticket:$WISH --only id)
```

## Customer

Everything a customer asked for, what it is about, and the messages to them.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_get` |
| Command line | `plumbline customers get` |
| API | `POST /api/v1/ORGANIZATION/customers.get` |

It takes:

| Field | Value | |
|---|---|---|
| `customer` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `customer` | {id, name, email, contact, note, by, at, origin} |  |
| `requests` | list of {id, customer, text, matters, said_in, link, about, by, at, origin} | The latest first. |
| `news` | list of {id, customer, about, requests, text, state, at, ended_by, ended_at, emailed, origin} |  |
| `can_edit` | yes or no |  |
| `can_remove` | yes or no |  |

```sh
DRAFT=$(plumbline customers get $ANN --only news.0.id)
plumbline customers get $ANN
```

## Let a workflow write to customers

Allows a workflow to send messages to customers without a person looking at each, or no longer. Everything it sends is on the customer's page.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_let_send` |
| Command line | `plumbline customers let-send` |
| API | `POST /api/v1/ORGANIZATION/customers.let_send` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `allowed` | yes or no |  |

It answers:

| Field | Value | |
|---|---|---|
| `workflows` | list of {workflow, by, at} |  |
| `can_change` | yes or no |  |

```sh
plumbline customers let-send WORKFLOW --allowed   # refused
```

## Customers

Customers by name, with how much each has asked for, what of it is still open and what they cannot go on without, and whether a message to them waits.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_list` |
| Command line | `plumbline customers list` |
| API | `POST /api/v1/ORGANIZATION/customers.list` |

It takes:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. Only those with this in their name. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {customer, requests, open, blocking, drafts} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline customers list
```

## Remove customer

Removes a customer with everything they asked for and every message to them. Tickets stay, and count one customer less.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_remove` |
| Command line | `plumbline customers remove` |
| API | `POST /api/v1/ORGANIZATION/customers.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `customer` | text |  |

```sh
plumbline customers remove $ANN
```

## Remove request

Removes something that a customer asked for, such as one that was recorded twice.

Has consequences that are hard to undo. Preview it first.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_remove_request` |
| Command line | `plumbline customers remove-request` |
| API | `POST /api/v1/ORGANIZATION/customers.remove_request` |

It takes:

| Field | Value | |
|---|---|---|
| `request` | text |  |

```sh
plumbline customers remove-request $ASKED
```

## Save customer

Adds a customer, or edits one: their name, how to write to them, and who is in touch with them. Only those who were let in see customers. An administrator lets them in, with `access.give` for the place `customers`.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_save` |
| Command line | `plumbline customers save` |
| API | `POST /api/v1/ORGANIZATION/customers.save` |

It takes:

| Field | Value | |
|---|---|---|
| `customer` | text | Optional. Which one to edit. Leave it out to add one. |
| `name` | text |  |
| `email` | text | Optional. |
| `contact` | text | Optional. The member who is in touch with them. You, if left out. |
| `note` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `email` | text | Optional. |
| `contact` | text | The member who is in touch with them, and gets the drafts. |
| `note` | text | What to know about them. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
ANN=$(plumbline customers save Acorn --email ann@acorn.example --only id)
```

## Workflows that write to customers

Which workflows may send messages to customers without a person looking at each.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_senders` |
| Command line | `plumbline customers senders` |
| API | `POST /api/v1/ORGANIZATION/customers.senders` |

It answers:

| Field | Value | |
|---|---|---|
| `workflows` | list of {workflow, by, at} |  |
| `can_change` | yes or no |  |

```sh
plumbline customers senders
```

## Tell customer

Sends the message that what a customer asked for is there, or notes that you told them yourself, or that nobody will. Only a person can, or a workflow that a person allowed to.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_tell` |
| Command line | `plumbline customers tell` |
| API | `POST /api/v1/ORGANIZATION/customers.tell` |

It takes:

| Field | Value | |
|---|---|---|
| `news` | text |  |
| `how` | email\|yourself\|not_at_all |  |
| `text` | text | Optional. What the message says. The draft as it is, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `customer` | text |  |
| `about` | text | What was done, such as `ticket:k3f9`. |
| `requests` | list of text | The requests it answers. |
| `text` | text |  |
| `state` | sent\|draft\|dropped |  |
| `at` | number |  |
| `ended_by` | {member, client, run} | Optional. |
| `ended_at` | number | Optional. |
| `emailed` | yes or no | Plumbline sent it by email. Otherwise a person said that they told them. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline customers tell $DRAFT email   # refused
```

## Who wants it

How many customers want a ticket or a goal. Those who may see customers also see who, how much it matters to them, and what they said.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `customers_wanting` |
| Command line | `plumbline customers wanting` |
| API | `POST /api/v1/ORGANIZATION/customers.wanting` |

It takes:

| Field | Value | |
|---|---|---|
| `about` | text | A ticket or a goal, such as `ticket:k3f9` or `project:p4x2`. |

It answers:

| Field | Value | |
|---|---|---|
| `customers` | number | How many customers want it. |
| `requests` | list of {request, customer} | Optional. Absent if the reader may not see customers. |
| `can_ask` | yes or no | The reader can record requests. |

```sh
plumbline customers wanting ticket:$WISH
```
