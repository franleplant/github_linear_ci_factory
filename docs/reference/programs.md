<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: programs

Everything that can be done with programs. [The guide](../guide/programs.md) explains how it fits together.

## Approve program

Lets a program act for you, with the access you choose. It never can do more than you, and what it does is shown as done by it. You can end it at any time.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `programs_approve` |
| Command line | `plumbline programs approve` |
| API | `POST /api/v1/ORGANIZATION/programs.approve` |

It takes:

| Field | Value | |
|---|---|---|
| `client_id` | text |  |
| `redirect_uri` | text |  |
| `code_challenge` | text |  |
| `code_challenge_method` | text | Always `S256`. |
| `scope` | text | Optional. `read`, `write` or `manage`. Several are written with spaces between them, and the strongest counts. `read write` if left out. |
| `code_hash` | text | SHA-256, in lower-case hexadecimal, of a random code of at least 32 bytes that is sent back to the program with your answer. Plumbline never sees the code itself. |
| `caps` | {elsewhere, places, operations} | Optional. What it is limited to. The access it asks for, everywhere, if left out. |
| `expires` | number | Optional. When it ends by itself, in milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `until` | number | The program has to collect its answer before this, in milliseconds since 1970. |

```sh
plumbline programs approve plumbline http://127.0.0.1:4000/ E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM S256 $HASH --caps '{"elsewhere": "read", "places": {}}'
```

## Connected programs

The programs that act for you, what each may do, and when it was last used. Administrators can see those of everyone.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `programs_list` |
| Command line | `plumbline programs list` |
| API | `POST /api/v1/ORGANIZATION/programs.list` |

It takes:

| Field | Value | |
|---|---|---|
| `everyone` | yes or no | Optional. Those of everyone, for administrators. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, host, member, caps, created, last_used, ends} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline programs list --everyone
plumbline programs list
```

## Look up a program

Reads the page on which a program describes itself, before you decide whether to connect it. `programs.review` then shows what it says.

| Through | Call |
|---|---|
| MCP | `programs_look_up` |
| Command line | `plumbline programs look-up` |
| API | `POST /api/v1/ORGANIZATION/programs.look_up` |

It takes:

| Field | Value | |
|---|---|---|
| `program` | text | Its `client_id`, which is the web address of a page that describes it. |

It answers:

| Field | Value | |
|---|---|---|
| `looking` | yes or no | False if it was looked up lately. |

```sh
plumbline programs look-up https://agent.example.com/about.json
```

## Disconnect program

Stops a program from acting for its member, at once. Administrators can disconnect anyone's.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `programs_remove` |
| Command line | `plumbline programs remove` |
| API | `POST /api/v1/ORGANIZATION/programs.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `connection` | text |  |

```sh
plumbline programs remove 7f3k2m9q0wxz   # refused, as there is none with this identifier
```

## A program that asks for access

Says which program is asking to act for you, what it asks for, and whether it may be connected. Its web page sends you here with these values.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `programs_review` |
| Command line | `plumbline programs review` |
| API | `POST /api/v1/ORGANIZATION/programs.review` |

It takes:

| Field | Value | |
|---|---|---|
| `client_id` | text |  |
| `redirect_uri` | text |  |
| `code_challenge` | text |  |
| `code_challenge_method` | text | Always `S256`. |
| `scope` | text | Optional. `read`, `write` or `manage`. Several are written with spaces between them, and the strongest counts. `read write` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `program` | {name, website, host} | Optional. Absent if Plumbline does not know it yet. `programs.look_up` finds out. |
| `looking` | yes or no | Being looked up right now. Ask again in a moment. |
| `access` | none\|read\|write\|manage | The access it asks for. You can give less. |
| `problem` | text | Optional. Why it cannot be connected, if it cannot. |

```sh
plumbline programs review plumbline http://127.0.0.1:4000/ E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM S256 --scope read
```

## Allowed programs

Which programs people in this organization may connect.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `programs_rules` |
| Command line | `plumbline programs rules` |
| API | `POST /api/v1/ORGANIZATION/programs.rules` |

It answers:

| Field | Value | |
|---|---|---|
| `hosts` | list of text | Optional. Only programs that belong to these hosts, such as `example.com`, which stands for everything under it too. Any, if absent. |
| `local` | yes or no | Programs on a person's own machine. Nobody can check what those say about themselves. |

```sh
plumbline programs rules
```

## Set allowed programs

Decides which programs people in this organization may connect. Programs that are connected and no longer allowed are disconnected at once.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `programs_set_rules` |
| Command line | `plumbline programs set-rules` |
| API | `POST /api/v1/ORGANIZATION/programs.set_rules` |

It takes:

| Field | Value | |
|---|---|---|
| `hosts` | list of text | Optional. Only programs that belong to these hosts, such as `example.com`, which stands for everything under it too. Any, if absent. |
| `local` | yes or no | Programs on a person's own machine. Nobody can check what those say about themselves. |

It answers:

| Field | Value | |
|---|---|---|
| `disconnected` | number | How many programs this disconnected. |

```sh
plumbline programs set-rules true --hosts claude.ai --hosts example.com
```
