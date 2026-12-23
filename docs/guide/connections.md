# Connections

A connection lets agents work with another service, such as the one that reports your errors, and lets that service start [workflows](workflows.md).

## Connect a service

See which services there are, and what each needs:

```sh
plumbline connections services
```

Give the key that lets agents in there. It is sealed, and nobody can read it back.

```sh
plumbline connections connect --service sentry --key KEY-FROM-SENTRY
plumbline connections list
plumbline connections get sentry
```

Everyone in the organization can use it, unless you connect it with `--private` and then [give access](access.md) to `connection:sentry`.

`--inside` says that only those who can use the connection can read what is in the service. Without it, an agent that has read something private here can tell that service nothing.

## Decide what agents can do there

At first, agents can use the tools that only read. Name all that they should have:

```sh
plumbline connections allow sentry get_issue resolve_issue
```

In the description of an [agent](agents.md), the tools are called `@sentry.get_issue` and so on.

## Connect any MCP server

A server that speaks MCP says itself which tools it has. Ask it again when it has new ones. Each has to be allowed before agents can use it.

```sh
plumbline connections connect --service mcp --id weather --name Weather --address https://weather.example.com/mcp
plumbline connections find-tools weather
```

## Let it start workflows

Give a secret that the service signs with, and give the service the address `/connections/ORGANIZATION/gitlab` on your server.

```sh
plumbline connections connect --service gitlab --key KEY-FROM-GITLAB --secret a-long-random-secret-of-yours
```

From then on, a workflow can begin with `on = [{ event = "connection.received", place = "connection:gitlab" }]`. You can try it without the service:

```sh
plumbline connections receive gitlab '{"x-gitlab-token": "a-long-random-secret-of-yours", "x-gitlab-event": "Issue Hook"}' '{"object_kind": "issue"}'
```

## Disconnect

The key is removed at once. Agents can no longer use its tools, and it starts nothing any more.

```sh
plumbline connections disconnect sentry
```
