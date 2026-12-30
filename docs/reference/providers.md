<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: providers

Everything that can be done with providers. [The guide](../guide/providers.md) explains how it fits together.

## Connect model provider

Connects a service whose models agents think with, using your organization's own key, or changes one. The key is sealed and nobody can read it back. The provider receives only what the parts of Plumbline send that you turn on.

| Through | Call |
|---|---|
| MCP | `providers_connect` |
| Command line | `plumbline providers connect` |
| API | `POST /api/v1/ORGANIZATION/providers.connect` |

It takes:

| Field | Value | |
|---|---|---|
| `provider` | text | Optional. To change one that is connected. A new one if left out. |
| `kind` | anthropic\|compatible | `anthropic` for the Claude API, or `compatible` for a service that speaks the chat completions protocol, such as a model of your own. |
| `name` | text | Optional. |
| `address` | text | Optional. Where it is reached, such as `https://models.example.com/v1`. The Claude API's own if left out. |
| `key` | text | Optional. For the Claude API, an API key from the Claude Console. Leave out to keep the one there is, or if your service asks for none. If a new one is refused, the one before is used again. |
| `key_ends` | number | Optional. When the key ends, so that those who manage the organization hear of it before. 0 if it does not. |
| `models` | list of {name, title, context, output, costs, long, sees} | Optional. The models agents can use. Known already for the Claude API. |
| `uses` | list of agents\|drafts\|answers\|suggestions\|retellings\|descriptions | Optional. Which parts of Plumbline may send content to a model from now on. `providers.uses` says what each sends. If left out this stays as it is, and with a first provider only agents may. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | anthropic\|compatible |  |
| `address` | text | Where it is reached. |
| `models` | list of {name, title, context, output, costs, long, sees} |  |
| `has_key` | yes or no |  |
| `connected_by` | {member, client, run} |  |
| `since` | number | The position in the log at which it was connected. Earlier ones are preferred. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it answers again. |
| `tried` | {state, model, by, at, cost, aside} | Optional. How it went when someone last tried it with `providers.try`, since its settings changed. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline providers connect anthropic --provider $CLAUDE --key another-api-key --key-ends 4102444800000
plumbline providers connect compatible --provider $OWN --name "House models"
OWN=$(plumbline providers connect compatible --name "Our own" --address https://models.example.com/v1 --models '[{"name": "house-model", "title": "House model", "context": 128000, "output": 8000}]' --only id)
```

## Disconnect model provider

Removes a provider and its key. Agents that use its models go on with their fallback, or stop and say what is missing.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `providers_disconnect` |
| Command line | `plumbline providers disconnect` |
| API | `POST /api/v1/ORGANIZATION/providers.disconnect` |

It takes:

| Field | Value | |
|---|---|---|
| `provider` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | anthropic\|compatible |  |
| `address` | text | Where it is reached. |
| `models` | list of {name, title, context, output, costs, long, sees} |  |
| `has_key` | yes or no |  |
| `connected_by` | {member, client, run} |  |
| `since` | number | The position in the log at which it was connected. Earlier ones are preferred. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it answers again. |
| `tried` | {state, model, by, at, cost, aside} | Optional. How it went when someone last tried it with `providers.try`, since its settings changed. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline providers disconnect $OWN
```

## Model providers

The services whose models agents think with: which models each has, what they cost, and whether it answers. What each receives is in providers.uses. Never their keys.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `providers_list` |
| Command line | `plumbline providers list` |
| API | `POST /api/v1/ORGANIZATION/providers.list` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, kind, address, models, has_key, connected_by, since, trouble, tried, about_key} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline providers list
```

## Choose what uses models

Lets one part of Plumbline send content to your model providers, or stops that. After it is turned off nothing more is sent for it, also not for work that has begun. See what each part sends with providers.uses.

| Through | Call |
|---|---|
| MCP | `providers_set_use` |
| Command line | `plumbline providers set-use` |
| API | `POST /api/v1/ORGANIZATION/providers.set_use` |

It takes:

| Field | Value | |
|---|---|---|
| `use` | agents\|drafts\|answers\|suggestions\|retellings\|descriptions |  |
| `on` | yes or no |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {what, title, sends, on, to} |  |

```sh
plumbline providers set-use answers --on=false
plumbline providers set-use answers --on
plumbline providers set-use drafts --on
```

## Try model provider

Asks a connected model one short question, to find out whether its key, address and name are right and whether it can use tools, as agents have to. It costs a small part of a cent at most providers. Read how it went with providers.list, in `tried` and `trouble`.

| Through | Call |
|---|---|
| MCP | `providers_try` |
| Command line | `plumbline providers try` |
| API | `POST /api/v1/ORGANIZATION/providers.try` |

It takes:

| Field | Value | |
|---|---|---|
| `provider` | text |  |
| `model` | text | Optional. Which of its models to ask. The first if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | anthropic\|compatible |  |
| `address` | text | Where it is reached. |
| `models` | list of {name, title, context, output, costs, long, sees} |  |
| `has_key` | yes or no |  |
| `connected_by` | {member, client, run} |  |
| `since` | number | The position in the log at which it was connected. Earlier ones are preferred. |
| `trouble` | text | Optional. The last thing that went wrong with it, in words, until it answers again. |
| `tried` | {state, model, by, at, cost, aside} | Optional. How it went when someone last tried it with `providers.try`, since its settings changed. |
| `about_key` | {since, ends, untried, refused} | Optional. When its key was entered and when it ends, as far as anyone knows. |

```sh
plumbline providers try $OWN
```

## Agents that need a provider

The agents whose next task would think with a model of this provider, as they are now. Only for those who manage the organization.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `providers_used_by` |
| Command line | `plumbline providers used-by` |
| API | `POST /api/v1/ORGANIZATION/providers.used_by` |

It takes:

| Field | Value | |
|---|---|---|
| `provider` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of text |  |

```sh
plumbline providers used-by $CLAUDE
```

## What uses models

Which parts of Plumbline may send content to a model provider, what each sends, and to which provider. What is not on sends nothing. Plumbline itself trains no model with your content.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `providers_uses` |
| Command line | `plumbline providers uses` |
| API | `POST /api/v1/ORGANIZATION/providers.uses` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {what, title, sends, on, to} |  |

```sh
plumbline providers uses
```
