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

## Replace its key

Enter the new key while the old one still works, and nothing stops. The one before stays, sealed, until the service has let someone in with the new one. If the service refuses the new one, agents go on with the one before in the same moment, and whoever manages the connection has a line about it in the inbox. A new key that is accepted but may do less stays: the one before is not used for what the new one may not do.

```sh
plumbline connections connect --connection sentry --key ANOTHER-KEY-FROM-SENTRY
```

GitHub, GitLab, Jira, PagerDuty, Slack and MCP servers are asked right away whether they accept it. The others are asked by the first agent that needs them.

Whoever manages the connection hears some days before a key ends. GitHub and GitLab say when that is. For others, say it yourself, as a time in milliseconds, or 0 if the key does not end:

```sh
plumbline connections connect --connection sentry --key-ends 4102444800000
plumbline connections get sentry
```

The last command also says which agents need it, as `used_by`.

## When it stops letting agents in

If a service no longer accepts its key, or does not answer, the agents that need it wait. Whoever manages the connection has one line in the inbox, however many tasks wait. Enter a new key, and all of them go on by themselves:

```sh
plumbline connections connect --connection sentry --key A-NEW-KEY-FROM-SENTRY
```

A service that is only away is tried again every few minutes. You can also have it tried now, or tell the agents to go on without it and to report what they left undone. Both are refused while no work waits for the service.

```sh
plumbline connections try-again sentry    # refused
plumbline connections go-without sentry   # refused
```

After three days without an answer, the agents go on without it by themselves. An agent that may have changed something there before the service broke off is told so, and nothing is sent twice.

## Disconnect

The key is removed at once. Agents can no longer use its tools, and it starts nothing any more.

```sh
plumbline connections disconnect sentry
```
