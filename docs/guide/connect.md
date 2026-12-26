# Connect an agent

Any client that speaks the Model Context Protocol can use Plumbline. It can use a tool for everything the screen can do.

## The address

```text
https://YOUR-SERVER/mcp/ORGANIZATION
```

Most clients need nothing more. On first use they open a page here, where you [decide what they may do](programs.md).

A client without a browser, such as one in a script, sends an access token in the `Authorization` header instead, as `Bearer YOUR_TOKEN`. [Members, teams, and access](access.md) shows how to create an agent and a token for it.

## Set up your program

Put your own address in place of the one shown.

### Claude Code

```text
claude mcp add --transport http plumbline https://YOUR-SERVER/mcp/ORGANIZATION
claude mcp login plumbline
```

With an access token, leave out the second line and add `--header "Authorization: Bearer YOUR_TOKEN"` to the first.

### Codex

```text
codex mcp add plumbline --url https://YOUR-SERVER/mcp/ORGANIZATION
codex mcp login plumbline
```

With an access token, add `bearer_token_env_var = "PLUMBLINE_TOKEN"` under `[mcp_servers.plumbline]` in `~/.codex/config.toml`, and set that variable.

### Gemini CLI

```text
gemini mcp add --scope user --transport http plumbline https://YOUR-SERVER/mcp/ORGANIZATION
```

Then write `/mcp auth plumbline` in it. With an access token, add `--header "Authorization: Bearer YOUR_TOKEN"` instead.

### Visual Studio Code

Put this in `.vscode/mcp.json`, and start the server from there. It opens the page where you decide.

```json
{ "servers": { "plumbline": { "type": "http", "url": "https://YOUR-SERVER/mcp/ORGANIZATION" } } }
```

### Any other

Programs that read `mcpServers` from a file, such as Cursor, take the address as `url`:

```json
{ "mcpServers": { "plumbline": { "url": "https://YOUR-SERVER/mcp/ORGANIZATION" } } }
```

A program of your own can use the official libraries for MCP. They find the sign-in by themselves.

## Which tools a client gets

There is a tool for everything here, and all of them at once are more than a model can hold beside its work. So a client begins with about 40 for everyday work: finding and taking tickets, reading and changing code, pull requests, evidence, questions, and messages. Two more lead to the rest:

- `find_tools` finds a tool by what it does, such as "revert a merged change", and says what it takes.
- `use_tool` calls what was found. The same rules hold as for any other.

A client can also load whole areas. Name them in the address, or `all` for every tool there is:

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
