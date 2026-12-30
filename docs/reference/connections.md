<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: connections

Everything that can be done with connections. [The guide](../guide/connections.md) explains how it fits together.

## Choose tools

Says which tools of a connected service agents can use.

| Through | Call |
|---|---|
| MCP | `connections_allow` |
| Command line | `plumbline connections allow` |
| API | `POST /api/v1/ORGANIZATION/connections.allow` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |
| `tools` | list of text | All that agents can use from now on, by name. The others are not allowed. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its short name, as in `@sentry.get_issue` and `connection:sentry`. |
| `service` | text | Which kind of service it is, such as `sentry`. |
| `name` | text |  |
| `address` | text | Optional. Where it is reached. Nothing for email. |
| `tools` | list of {name, about, changes, allowed, differs, input} |  |
| `has_key` | yes or no |  |
| `inside` | yes or no | Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. |
| `connected_by` | {member, client, run} |  |
| `at` | number |  |
| `heard_at` | number | Optional. The last time it sent something, if it ever did. |
| `used_at` | number | Optional. The last time an agent used one of its tools. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it works again. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline connections allow sentry get_issue resolve_issue
```

## Connect a service

Connects an outside service with a key of yours, or changes one that is connected. The key is sealed and nobody can read it back. Agents can use the tools you allow, and workflows can start from what happens there.

| Through | Call |
|---|---|
| MCP | `connections_connect` |
| Command line | `plumbline connections connect` |
| API | `POST /api/v1/ORGANIZATION/connections.connect` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text | Optional. To change one that is connected, its short name. A new one if left out. |
| `service` | text | Optional. Which service, such as `github`, from `connections.services`. `mcp` for any MCP server. |
| `id` | text | Optional. For a new one: its short name in tools and workflows, such as `sentry`. The service's if left out. Cannot be changed. |
| `name` | text | Optional. |
| `address` | text | Optional. Where it is reached, if not where everyone reaches it. |
| `key` | text | Optional. What lets agents in there. Leave out to keep the one there is. If the service refuses a new one, agents go on with the one before. |
| `key_ends` | number | Optional. When the key ends, so that whoever manages the connection hears of it before. 0 if it does not. GitHub and GitLab say it themselves. |
| `secret` | text | Optional. What the service signs with when it says that something happened. Either the service made it, or you make one, of at least 16 random characters, and give it to the service too. |
| `private` | yes or no | Optional. Only for those you give access. Everyone in the organization can use it if left out. |
| `inside` | yes or no | Optional. Whether only those who can use this connection can read what is in the service. |
| `tools` | list of text | Optional. Which tools agents can use. Those that only read, if left out for a new one. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its short name, as in `@sentry.get_issue` and `connection:sentry`. |
| `service` | text | Which kind of service it is, such as `sentry`. |
| `name` | text |  |
| `address` | text | Optional. Where it is reached. Nothing for email. |
| `tools` | list of {name, about, changes, allowed, differs, input} |  |
| `has_key` | yes or no |  |
| `inside` | yes or no | Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. |
| `connected_by` | {member, client, run} |  |
| `at` | number |  |
| `heard_at` | number | Optional. The last time it sent something, if it ever did. |
| `used_at` | number | Optional. The last time an agent used one of its tools. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it works again. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline connections connect --connection sentry --key A-NEW-KEY-FROM-SENTRY
plumbline connections connect --connection sentry --key-ends 4102444800000
plumbline connections connect --connection sentry --key ANOTHER-KEY-FROM-SENTRY
```

## Disconnect a service

Removes a connection with its key. Agents can no longer use its tools, and it starts no more workflows.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `connections_disconnect` |
| Command line | `plumbline connections disconnect` |
| API | `POST /api/v1/ORGANIZATION/connections.disconnect` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its short name, as in `@sentry.get_issue` and `connection:sentry`. |
| `service` | text | Which kind of service it is, such as `sentry`. |
| `name` | text |  |
| `address` | text | Optional. Where it is reached. Nothing for email. |
| `tools` | list of {name, about, changes, allowed, differs, input} |  |
| `has_key` | yes or no |  |
| `inside` | yes or no | Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. |
| `connected_by` | {member, client, run} |  |
| `at` | number |  |
| `heard_at` | number | Optional. The last time it sent something, if it ever did. |
| `used_at` | number | Optional. The last time an agent used one of its tools. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it works again. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline connections disconnect sentry
```

## Look for tools again

Asks a connected MCP server which tools it has now. New tools, and those it describes differently, have to be allowed before agents can use them.

| Through | Call |
|---|---|
| MCP | `connections_find_tools` |
| Command line | `plumbline connections find-tools` |
| API | `POST /api/v1/ORGANIZATION/connections.find_tools` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Its short name, as in `@sentry.get_issue` and `connection:sentry`. |
| `service` | text | Which kind of service it is, such as `sentry`. |
| `name` | text |  |
| `address` | text | Optional. Where it is reached. Nothing for email. |
| `tools` | list of {name, about, changes, allowed, differs, input} |  |
| `has_key` | yes or no |  |
| `inside` | yes or no | Only those who can read the connection can read what is in the service. Agents may then tell it what all of them can read. If not, a run that read something that is not public can tell it nothing. |
| `connected_by` | {member, client, run} |  |
| `at` | number |  |
| `heard_at` | number | Optional. The last time it sent something, if it ever did. |
| `used_at` | number | Optional. The last time an agent used one of its tools. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it works again. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline connections find-tools weather
```

## Connection

One connected service: its tools, which of them agents can use, and how it starts workflows.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `connections_get` |
| Command line | `plumbline connections get` |
| API | `POST /api/v1/ORGANIZATION/connections.get` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `connection` | {id, service, name, address, tools, has_key, inside, connected_by, at, heard_at, used_at, trouble, about_key} |  |
| `can_manage` | yes or no |  |
| `hook` | text | Optional. The end of the address to which it sends what happens, after your organization's own. |
| `setup` | text | Optional. |
| `gives_secret` | yes or no |  |
| `listens` | yes or no | Whether it has a secret, without which nothing it sends is accepted. |
| `examples` | list of text |  |
| `stops` | {cause, since, agents, tasks, without} | Optional. Work of agents waits for it, because it does not let them in or does not answer. Only for those who manage it. |
| `used_by` | list of text | Optional. The agents that list a tool of it, by what they are made of. Only for those who manage it. |

```sh
plumbline connections get sentry
```

## Go on without it

Tells the agents that wait for a connected service to go on without it, and to say what they left undone. Until it works again, agents that want something there hear at once that it does not.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `connections_go_without` |
| Command line | `plumbline connections go-without` |
| API | `POST /api/v1/ORGANIZATION/connections.go_without` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `tasks` | number | How many tasks waited for it. |

```sh
plumbline connections go-without sentry   # refused
```

## Connections

The outside services that are connected and that you can use, with the tools each gives agents. Never their keys.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `connections_list` |
| Command line | `plumbline connections list` |
| API | `POST /api/v1/ORGANIZATION/connections.list` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, service, name, address, tools, has_key, inside, connected_by, at, heard_at, used_at, trouble, about_key} |  |

```sh
plumbline connections list
```

## Receive from a service

For connected services: says that something happened there, which can start workflows. It is let in by its signature and needs no account.

| Through | Call |
|---|---|
| MCP | `connections_receive` |
| Command line | `plumbline connections receive` |
| API | `POST /api/v1/ORGANIZATION/connections.receive` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |
| `headers` | JSON | The request's headers, with names in lower case. |
| `body` | text | The request's body, exactly as it was signed. |

It answers:

| Field | Value | |
|---|---|---|
| `received` | yes or no |  |
| `challenge` | text | Optional. What Slack wants to have back, to see that the address is ours. |

```sh
plumbline connections receive gitlab '{"x-gitlab-token": "a-long-random-secret-of-yours", "x-gitlab-event": "Issue Hook"}' '{"object_kind": "issue"}'
```

## Services to connect

The outside services that can be connected, what each needs, and which tools agents then have.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `connections_services` |
| Command line | `plumbline connections services` |
| API | `POST /api/v1/ORGANIZATION/connections.services` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, about, address, own_address, key, key_optional, tells_end, tools, setup, gives_secret, examples} |  |

```sh
plumbline connections services
```

## Try it now

Lets one of the tasks that wait for a connected service try it now. If it works, all of them go on.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `connections_try_again` |
| Command line | `plumbline connections try-again` |
| API | `POST /api/v1/ORGANIZATION/connections.try_again` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `tasks` | number | How many tasks waited for it. |

```sh
plumbline connections try-again sentry    # refused
```
