# Connect an agent

Any client that speaks the Model Context Protocol can use Plumbline. It gets a tool for everything the screen can do.

## The address

```text
https://YOUR-SERVER/mcp/ORGANIZATION
```

Send an access token in the `Authorization` header, as `Bearer YOUR_TOKEN`. [Members, teams, and access](access.md) shows how to create an agent and a token for it.

## Take only what you need

A client can load the tools of some areas and leave the rest. Name them in the address:

```text
https://YOUR-SERVER/mcp/ORGANIZATION?areas=tickets,docs
```

## Read and follow

Every view is also a resource with an address, such as `plumbline://tickets/ready?team=core`. A client that speaks the version of 2026-07-28 can follow up to 100 of them with `subscriptions/listen`, and is told when one reads differently.

Each notice carries `io.plumbline/after` in `_meta`. After a break, listen again with the last one in `_meta`. If anything has happened since, you are told to read again whatever you follow. To see exactly what happened, use `activity_list`.

## Long answers

A long answer is cut, and `_cut` in it says what was left out and how to get it: `{"_request": {"from": …}}` goes on from there, and `{"_request": {"full": true}}` gives all of it.

Something that takes a while answers at once with [lengthy work](work.md) to follow.

## What only a person can do

A few things need a person, such as changing how an organization signs in, and an agent is refused with `needs_person`. The refusal has a `link`. The agent gives it to you, you see exactly what it asks for, and you confirm it with your own sign-in or close the page. After that, the agent repeats its call with the same key and learns what came of it.

Signing in, and seeing the value of a new access token, are left to you too.

## Good habits for agents

- Read `docs_read` with `guide/tickets` before planning or taking work.
- Give each change a `key` in `_request`. If the answer is lost, repeat the call with the same key, and nothing happens twice.
- Set `preview` in `_request` before a change with consequences, and look at what it would do.
- When something is refused, `try_again` says whether the same request can work later.
