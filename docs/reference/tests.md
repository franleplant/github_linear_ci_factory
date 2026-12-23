<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: tests

Everything that can be done with tests. [The guide](../guide/tests.md) explains how it fits together.

## Assign test

Says who looks after an unreliable test, and which ticket is about it.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_assign` |
| Command line | `plumbline tests assign` |
| API | `POST /api/v1/ORGANIZATION/tests.assign` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |
| `owner` | text | Optional. A member's identifier. |
| `ticket` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |
| `place` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `times` | number | On how many versions it did both. |
| `contents` | {repo, commit} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `passed_in` | text |  |
| `owner` | text | Who looks after it. |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `aside` | {reason, until, by, at} | Optional. |

```sh
plumbline tests assign $FLOW test "cart > sums prices" --owner $ME --ticket $TICKET
```

## History of a test

How one test did in the latest runs of its step, newest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_history` |
| Command line | `plumbline tests history` |
| API | `POST /api/v1/ORGANIZATION/tests.history` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `results` | list of {run, item, attempt, commit, when, outcome, millis, message} |  |
| `unreliable` | {workflow, step, test, place, first_at, last_at, times, contents, failed_in, passed_in, owner, ticket, aside} | Optional. |

```sh
plumbline tests history $FLOW test "cart > sums prices"
```

## Test results

What each test of a run did, failures first, and what changed since an earlier version.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_results` |
| Command line | `plumbline tests results` |
| API | `POST /api/v1/ORGANIZATION/tests.results` |

It takes:

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number | Optional. The step's position, from `runs.get`. All steps if left out. |
| `base` | text | Optional. The commit to compare with, such as where the branch began. If left out, or if that commit has no results: the latest run before this one for the default branch, or else the one before. |
| `search` | text | Optional. Only tests with this in their name. |
| `slowest` | yes or no | Optional. The slowest first, instead of the failures. |
| `limit` | number | Optional. At most this many. 200 if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `passed` | number |  |
| `failed` | number |  |
| `skipped` | number |  |
| `millis` | number |  |
| `gone` | list of text | Tests that the base had and this run does not. |
| `compared_with` | {run, commit} | Optional. The run it was compared with. |
| `tests` | list of {test, file, outcome, millis, seed, message, step, at, item, change, unreliable, set_aside_until} |  |
| `matching` | number | How many match, of which `tests` shows the first. |

```sh
plumbline tests results $RUN --slowest --limit 5
plumbline tests results $RUN
```

## Set test aside

Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_set_aside` |
| Command line | `plumbline tests set-aside` |
| API | `POST /api/v1/ORGANIZATION/tests.set_aside` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |
| `reason` | text |  |
| `until` | number | Milliseconds since 1970, at most 90 days from now. |

It answers:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |
| `place` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `times` | number | On how many versions it did both. |
| `contents` | {repo, commit} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `passed_in` | text |  |
| `owner` | text | Who looks after it. |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `aside` | {reason, until, by, at} | Optional. |

```sh
plumbline tests set-aside $FLOW test "cart > sums prices" --until $UNTIL --reason "Fails when the clock changes. Being repaired."
```

## Count test again

Ends the time in which a test's failures do not count.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_take_back` |
| Command line | `plumbline tests take-back` |
| API | `POST /api/v1/ORGANIZATION/tests.take_back` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `test` | text |  |
| `place` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `times` | number | On how many versions it did both. |
| `contents` | {repo, commit} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `passed_in` | text |  |
| `owner` | text | Who looks after it. |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `aside` | {reason, until, by, at} | Optional. |

```sh
plumbline tests take-back $FLOW test "cart > sums prices"
```

## Unreliable tests

Tests that passed and failed on the same contents, with who looks after each and whether it is set aside. Of every place you can see, if you name none.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `tests_unreliable` |
| Command line | `plumbline tests unreliable` |
| API | `POST /api/v1/ORGANIZATION/tests.unreliable` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {workflow, step, test, place, first_at, last_at, times, contents, failed_in, passed_in, owner, ticket, aside} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
FLOW=$(plumbline tests unreliable --place repo:$WEB --only items.0.workflow)
plumbline tests unreliable --place repo:$WEB
```
