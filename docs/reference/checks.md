<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: checks

Everything that can be done with checks. [The guide](../guide/checks.md) explains how it fits together.

## Who gives a check

Whether a workflow gives the checks that a branch's rules ask for, by name. If none does, nothing that needs the check can merge. Checks that another service reports are not looked at, because it says so only when it does.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `checks_given` |
| Command line | `plumbline checks given` |
| API | `POST /api/v1/ORGANIZATION/checks.given` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `checks` | list of text | The names, at most 100. |

It answers:

| Field | Value | |
|---|---|---|
| `checks` | list of {check, gives} |  |

```sh
plumbline checks given $REPO test
```

## Checks

Every check on one exact version of a repository, with all of its results.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `checks_list` |
| Command line | `plumbline checks list` |
| API | `POST /api/v1/ORGANIZATION/checks.list` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `checks` | list of {contents, name, state, results, workflow, run, reported_by, link} |  |

```sh
plumbline checks list $REPO 1111111111111111111111111111111111111111
```

## Report a check

For another service: says how its check went on one exact version. It is always shown as reported, and is required for a branch only if the branch's rules name it and you.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `checks_report` |
| Command line | `plumbline checks report` |
| API | `POST /api/v1/ORGANIZATION/checks.report` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | The whole identifier of the commit that was checked. |
| `name` | text | What the check is called, such as `licenses`. |
| `state` | running\|passed\|failed |  |
| `link` | text | Optional. Where to read more. |

It answers:

| Field | Value | |
|---|---|---|
| `contents` | {repo, commit} |  |
| `name` | text |  |
| `state` | running\|passed\|failed\|none |  |
| `results` | list of {run, attempt, passed, at} | In order. |
| `workflow` | list | Optional. The workflow and version that defines it, or absent for a reported one. |
| `run` | text | Optional. |
| `reported_by` | text | Optional. The outside service that reported it. Shown as reported, always. |
| `link` | text | Optional. Where that service says more. |

```sh
plumbline checks report $REPO $COMMIT licenses passed
```
