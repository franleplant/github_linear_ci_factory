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

## Good habits for agents

- Read `docs_read` with `guide/tickets` before planning or taking work.
- Give each change a `key` in `_request`. If the answer is lost, repeat the call with the same key, and nothing happens twice.
- Set `preview` in `_request` before a change with consequences, and look at what it would do.
- When something is refused, `try_again` says whether the same request can work later.
