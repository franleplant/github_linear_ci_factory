<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: docs

Everything that can be done with docs. [The guide](../guide/docs.md) explains how it fits together.

## Documentation

Every page of the documentation: a guide and a reference for each area, and guides to getting connected.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `docs_list` |
| Command line | `plumbline docs list` |
| API | `POST /api/v1/ORGANIZATION/docs.list` |

It answers:

| Field | Value | |
|---|---|---|
| `pages` | list of {page, title, about} |  |

```sh
plumbline docs list
```

## Read documentation

One page of the documentation, as Markdown. The names are in the list of pages.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `docs_read` |
| Command line | `plumbline docs read` |
| API | `POST /api/v1/ORGANIZATION/docs.read` |

It takes:

| Field | Value | |
|---|---|---|
| `page` | text | Such as `guide/tickets` or `reference/tickets`. |

It answers:

| Field | Value | |
|---|---|---|
| `page` | text |  |
| `title` | text |  |
| `text` | text | In Markdown. |

```sh
plumbline docs read guide/tickets --only text
```

## Search documentation

Finds the sections of the documentation that contain all the given words.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `docs_search` |
| Command line | `plumbline docs search` |
| API | `POST /api/v1/ORGANIZATION/docs.search` |

It takes:

| Field | Value | |
|---|---|---|
| `words` | text | One or more words. A section has to contain all of them. |

It answers:

| Field | Value | |
|---|---|---|
| `hits` | list of {page, title, section, line} | 30 at most, guides first. |
| `more` | number | How many more there are. Use more words to see fewer. |

```sh
plumbline docs search "waits circle"
```
