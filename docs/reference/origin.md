<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: origin

Everything that can be done with origin. [The guide](../guide/origin.md) explains how it fits together.

## Where a file came from

The signed statements about a file, by its SHA-256: the code, the step, the image and the machine that made it. They stay when the file is gone.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `origin_find` |
| Command line | `plumbline origin find` |
| API | `POST /api/v1/ORGANIZATION/origin.find` |

It takes:

| Field | Value | |
|---|---|---|
| `hash` | text | The SHA-256 of the file, in hexadecimal. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {run, at, item, name, made_at, statement, envelope} | Newest first. None if no step here made this file, or if you cannot see where it was made. |

```sh
plumbline origin find $HASH
```

## Keys for build statements

The public keys that statements about files are signed with, to check them without Plumbline.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `origin_keys` |
| Command line | `plumbline origin keys` |
| API | `POST /api/v1/ORGANIZATION/origin.keys` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, pem} | The one in use first. The others signed earlier statements. |

```sh
plumbline origin keys
```
