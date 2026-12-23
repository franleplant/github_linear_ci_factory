<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: tests

Everything that can be done with tests. [The guide](../guide/tests.md) explains how it fits together.

## Assign test

Says who looks after an unreliable test, and which ticket is about it.

| Through | Call |
|---|---|
| MCP | `tests_assign` |
| Command line | `plumbline tests assign` |
| API | `POST /api/v1/ORGANIZATION/tests.assign` |

It takes:

| Field | Value | |
|---|---|---|
| `owner` | text | Optional. A member's identifier. |
| `step` | text |  |
| `test` | text |  |
| `ticket` | text | Optional. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `aside` | {at, by, reason, until} | Optional. |
| `contents` | {commit, repo} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `owner` | text | Who looks after it. |
| `passed_in` | text |  |
| `place` | text |  |
| `step` | text |  |
| `test` | text |  |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `times` | number | On how many versions it did both. |
| `workflow` | text |  |


## History of a test

How one test did in the latest runs of its step, newest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tests_history` |
| Command line | `plumbline tests history` |
| API | `POST /api/v1/ORGANIZATION/tests.history` |

It takes:

| Field | Value | |
|---|---|---|
| `step` | text |  |
| `test` | text |  |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `results` | list of {attempt, commit, item, message, millis, outcome, run, when} |  |
| `unreliable` | {aside, contents, failed_in, first_at, last_at, owner, passed_in, place, step, test, ticket, times, workflow} | Optional. |


## Test results

What each test of a run did, failures first, and what changed since an earlier version.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tests_results` |
| Command line | `plumbline tests results` |
| API | `POST /api/v1/ORGANIZATION/tests.results` |

It takes:

| Field | Value | |
|---|---|---|
| `at` | number | Optional. The step's position, from `runs.get`. All steps if left out. |
| `base` | text | Optional. The commit to compare with, such as where the branch began. The run of the same step before this one, if left out or if that commit has no results. |
| `limit` | number | Optional. At most this many. 200 if left out. |
| `run` | text |  |
| `search` | text | Optional. Only tests with this in their name. |
| `slowest` | yes or no | Optional. The slowest first, instead of the failures. |

It answers:

| Field | Value | |
|---|---|---|
| `compared_with` | text | Optional. The run it was compared with. |
| `failed` | number |  |
| `gone` | list of text | Tests that the base had and this run does not. |
| `matching` | number | How many match, of which `tests` shows the first. |
| `millis` | number |  |
| `passed` | number |  |
| `skipped` | number |  |
| `tests` | list of {at, change, file, item, message, millis, outcome, seed, set_aside_until, step, test, unreliable} |  |


## Set test aside

Lets a step pass although this unreliable test fails, until a date and for a reason. It is shown as a weakened check.

| Through | Call |
|---|---|
| MCP | `tests_set_aside` |
| Command line | `plumbline tests set-aside` |
| API | `POST /api/v1/ORGANIZATION/tests.set_aside` |

It takes:

| Field | Value | |
|---|---|---|
| `reason` | text |  |
| `step` | text |  |
| `test` | text |  |
| `until` | number | Milliseconds since 1970, at most 90 days from now. |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `aside` | {at, by, reason, until} | Optional. |
| `contents` | {commit, repo} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `owner` | text | Who looks after it. |
| `passed_in` | text |  |
| `place` | text |  |
| `step` | text |  |
| `test` | text |  |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `times` | number | On how many versions it did both. |
| `workflow` | text |  |


## Count test again

Ends the time in which a test's failures do not count.

| Through | Call |
|---|---|
| MCP | `tests_take_back` |
| Command line | `plumbline tests take-back` |
| API | `POST /api/v1/ORGANIZATION/tests.take_back` |

It takes:

| Field | Value | |
|---|---|---|
| `step` | text |  |
| `test` | text |  |
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `aside` | {at, by, reason, until} | Optional. |
| `contents` | {commit, repo} | The latest of them, with a run in which it failed and one in which it passed. |
| `failed_in` | text |  |
| `first_at` | number |  |
| `last_at` | number |  |
| `owner` | text | Who looks after it. |
| `passed_in` | text |  |
| `place` | text |  |
| `step` | text |  |
| `test` | text |  |
| `ticket` | text | Optional. The ticket about it, once there is one. |
| `times` | number | On how many versions it did both. |
| `workflow` | text |  |


## Unreliable tests

Tests that passed and failed on the same contents, with who looks after each and whether it is set aside.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `tests_unreliable` |
| Command line | `plumbline tests unreliable` |
| API | `POST /api/v1/ORGANIZATION/tests.unreliable` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |
| `place` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {aside, contents, failed_in, first_at, last_at, owner, passed_in, place, step, test, ticket, times, workflow} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |
