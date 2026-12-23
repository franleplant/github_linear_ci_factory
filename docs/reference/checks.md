<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: checks

Everything that can be done with checks. [The guide](../guide/checks.md) explains how it fits together.

## Checks

Every check on one exact version of a repository, with all of its results.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `checks_list` |
| Command line | `plumbline checks list` |
| API | `POST /api/v1/ORGANIZATION/checks.list` |

It takes:

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `checks` | list of {contents, name, reported_by, results, run, state, workflow} |  |

```sh
plumbline checks list $REPO 1111111111111111111111111111111111111111
```
