<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: files

Everything that can be done with files. [The guide](../guide/files.md) explains how it fits together.

## Discard upload

Removes a file you uploaded and have not used anywhere.

| Through | Call |
|---|---|
| MCP | `files_discard` |
| Command line | `plumbline files discard` |
| API | `POST /api/v1/ORGANIZATION/files.discard` |

It takes:

| Field | Value | |
|---|---|---|
| `file` | text |  |

```sh
plumbline files discard $FILE
```

## File

What a file is, and its contents if it is small. Larger files have an address to download from.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `files_get` |
| Command line | `plumbline files get` |
| API | `POST /api/v1/ORGANIZATION/files.get` |

It takes:

| Field | Value | |
|---|---|---|
| `file` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `file` | {id, place, name, media, size, hash, by, at} |  |
| `base64` | text | Optional. The contents, in base64, up to 2 MB. Get a larger file from `GET /files/{organization}/{file}`. |

```sh
plumbline files get $FILE
```

## Upload file

Uploads a small file that only you can see, to then use in a message, comment or release. Larger files go to the upload address.

| Through | Call |
|---|---|
| MCP | `files_put` |
| Command line | `plumbline files put` |
| API | `POST /api/v1/ORGANIZATION/files.put` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | Such as `before.png`. |
| `base64` | text | The contents, in base64. At most 2 MB; send a larger file to `POST /files/{organization}?name=…`. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | Whoever can read this place can read the file. Its uploader's own until it is used. |
| `name` | text |  |
| `media` | text | Such as `image/png`. Worked out from the contents, never taken from whoever uploaded it. |
| `size` | number |  |
| `hash` | text | SHA-256 of the contents. |
| `by` | {member, client, run} |  |
| `at` | number |  |

```sh
FILE=$(plumbline files put prices.toml - --only id < prices.toml)
FILE=$(PLUMBLINE_TOKEN=$SECRET plumbline files put tests.xml - --only id < tests.xml)
STEPS=$(printf %s "$FILM" | PLUMBLINE_TOKEN=$SECRET plumbline files put film.json - --only id)
```
