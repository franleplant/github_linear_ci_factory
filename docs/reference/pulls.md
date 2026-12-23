<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: pulls

Everything that can be done with pulls. [The guide](../guide/pulls.md) explains how it fits together.

## Accept commits from outside

Says that you read these exact commits and that they can be relied on. Checks and agents may then use them with the repository's secrets.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_accept_content` |
| Command line | `plumbline pulls accept-content` |
| API | `POST /api/v1/ORGANIZATION/pulls.accept_content` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. Only exactly this is accepted. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls accept-content $PULL $HEAD   # refused, as only a person can do this
```

## Accept change to rules

Accepts what these exact commits do to code owners, critical paths, or the definitions of checks. For those who manage the repository.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_accept_rules` |
| Command line | `plumbline pulls accept-rules` |
| API | `POST /api/v1/ORGANIZATION/pulls.accept_rules` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. Only exactly this is accepted. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls accept-rules $PULL $HEAD   # refused, as only a person can do this
```

## Approve

Says that a version of a pull request should merge. It counts if you have write access and did not work on it yourself, unless the branch's rules say otherwise.

| Through | Call |
|---|---|
| MCP | `pulls_approve` |
| Command line | `plumbline pulls approve` |
| API | `POST /api/v1/ORGANIZATION/pulls.approve` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. What you say is about that version, whatever was pushed since. |
| `text` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls approve $PULL $HEAD --text "Good now."   # refused, as this is your own
```

## Ask for review

Asks members or teams to review a pull request, or to look again after changes. Can also take a request back.

| Through | Call |
|---|---|
| MCP | `pulls_ask_review` |
| Command line | `plumbline pulls ask-review` |
| API | `POST /api/v1/ORGANIZATION/pulls.ask_review` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `who` | list of {member}\|{team} |  |
| `take_back` | yes or no | Optional. Take the request back instead. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls ask-review $PULL --who '[{"team": "core"}]'
```

## Merge when ready

Merges a pull request, or adds it to the merge queue, as soon as nothing is missing any more. New commits do not stop it.

| Through | Call |
|---|---|
| MCP | `pulls_auto_merge` |
| Command line | `plumbline pulls auto-merge` |
| API | `POST /api/v1/ORGANIZATION/pulls.auto_merge` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `on` | yes or no | `false` to take it back. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls auto-merge $PULL false
plumbline pulls auto-merge $PULL true
```

## Bring up to date

Takes what is new on the target branch into the branch of a pull request, with a commit that joins the two.

| Through | Call |
|---|---|
| MCP | `pulls_catch_up` |
| Command line | `plumbline pulls catch-up` |
| API | `POST /api/v1/ORGANIZATION/pulls.catch_up` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `head` | text | The last commit of the pull request now. |

```sh
plumbline pulls catch-up $SUNDAYS
```

## Changed files

The files a pull request changes, most worth reading first, or only what changed since one of its versions.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_changes` |
| Command line | `plumbline pulls changes` |
| API | `POST /api/v1/ORGANIZATION/pulls.changes` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `since` | number | Optional. Only what changed after this version, such as the one that a review was about. |

It answers:

| Field | Value | |
|---|---|---|
| `head` | text | The last commit of the pull request. |
| `from` | text | Optional. The commit on the target branch that the files are compared with. With `since`, the last commit of that version. |
| `files` | list of {path, moved_from, before, after, id_before, id_after, lines_added, lines_removed, kind} | Most worth reading first. |
| `total` | number | How many files changed in all, if not all are listed. |
| `moved` | list of {from, from_line, to, to_line, lines} |  |
| `mixed` | list of text | With `since`: what came from the target branch meanwhile could not be told apart in these files, so some of it may be shown too. |

```sh
FILE=$(plumbline pulls changes $PULL --only files.0.id_after)
plumbline pulls changes $PULL
```

## Checks

How each check settled on exactly what this pull request would leave on its target branch, and which ones are required.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_checks` |
| Command line | `plumbline pulls checks` |
| API | `POST /api/v1/ORGANIZATION/pulls.checks` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `tree` | text | Optional. All the files as they would be on the target branch, or as they were when it merged. Absent while the two sides do not go together. |
| `onto` | text | Optional. Where the target branch was for that. |
| `checks` | list of {check, state, required, run, at} |  |

```sh
plumbline pulls checks $PULL
```

## Close

Closes a pull request without merging it. It can be reopened while its branch exists.

| Through | Call |
|---|---|
| MCP | `pulls_close` |
| Command line | `plumbline pulls close` |
| API | `POST /api/v1/ORGANIZATION/pulls.close` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls close $SUNDAYS
```

## Commits

The commits of a pull request that its target branch does not have, oldest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_commits` |
| Command line | `plumbline pulls commits` |
| API | `POST /api/v1/ORGANIZATION/pulls.commits` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `commits` | list of {id, title, message, author, pushed_by, at} | Oldest first, 500 at most. |

```sh
plumbline pulls commits $PULL
```

## Conflicts

What a pull request and its target branch both changed in ways that do not go together, and which merged pull requests that comes from.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_conflicts` |
| Command line | `plumbline pulls conflicts` |
| API | `POST /api/v1/ORGANIZATION/pulls.conflicts` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `head` | text | The last commit of each side that this is about. Give both back when settling it. |
| `onto` | text | Optional. |
| `conflicts` | list of {path, why, parts, causes, simple} |  |

```sh
THERE=$(plumbline pulls conflicts $EARLY --only onto)
HERE=$(plumbline pulls conflicts $EARLY --only head)
plumbline pulls conflicts $EARLY
```

## New pull request

Proposes the commits of a branch for another branch. Say what was asked and what changes, or link the ticket.

| Through | Call |
|---|---|
| MCP | `pulls_create` |
| Command line | `plumbline pulls create` |
| API | `POST /api/v1/ORGANIZATION/pulls.create` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository the change goes into, by name or identifier. |
| `branch` | text | The branch with the change. |
| `from_repo` | text | Optional. The repository that branch is in, if it is a fork. |
| `into` | text | Optional. The branch it goes into. The default branch if left out. |
| `title` | text |  |
| `description` | text | Optional. |
| `closes` | list of text | Optional. Tickets that are done when this merges. |
| `after` | list of number | Optional. Pull requests that have to merge first. |
| `draft` | yes or no | Optional. Not ready for review yet. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
EARLY=$(plumbline pulls create web early "Open at seven" --description "The bakery opens at seven." --only pull.id)
SUNDAYS=$(plumbline pulls create web later "Open on Sundays" --description "The shop also opens on Sundays." --draft --only pull.id)
PULL=$(plumbline pulls create web hours "Open at eight" --description "The shop opens at eight from May." --closes $TICKET --only pull.id)
```

## Changed lines

The lines of one file that a pull request changes, or only what changed since one of its versions.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_diff` |
| Command line | `plumbline pulls diff` |
| API | `POST /api/v1/ORGANIZATION/pulls.diff` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `since` | number | Optional. Only what changed after this version. |
| `path` | text | Where the file is now, or was if it is gone. |
| `around` | number | Optional. How many lines to show around each change. 3 if left out. |
| `ignore_space` | yes or no | Optional. Do not show lines where only spaces changed. |

It answers:

| Field | Value | |
|---|---|---|
| `path` | text |  |
| `moved_from` | text | Optional. |
| `parts` | list of list of {before, after, text} | Optional. Groups of lines that changed, each with some around it. Absent if the file is not text or too large. |
| `cut` | yes or no | Not all changed lines are here. |

```sh
plumbline pulls diff $PULL hours.toml
```

## Edit pull request

Changes what a pull request says, the branch it goes into, the tickets it closes, or what it waits for. Leave out what stays. Sending the description again confirms that it fits the latest commits.

| Through | Call |
|---|---|
| MCP | `pulls_edit` |
| Command line | `plumbline pulls edit` |
| API | `POST /api/v1/ORGANIZATION/pulls.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `title` | text | Optional. |
| `description` | text | Optional. |
| `into` | text | Optional. |
| `closes` | list of text | Optional. |
| `after` | list of number | Optional. Pull requests that have to merge first. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls edit $PULL --title "Open at eight from May"
```

## Pull request

One pull request: what it is for, its reviews, and everything it still needs before it can merge.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_get` |
| Command line | `plumbline pulls get` |
| API | `POST /api/v1/ORGANIZATION/pulls.get` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
REVIEW=$(plumbline pulls get $PULL --only reviews.1.id)
HEAD=$(plumbline pulls get $PULL --only pull.head)
plumbline pulls get $PULL
```

## Ask an agent

Asks an agent to settle what a reviewer asked for, a failed check, missing evidence, or conflicts. What it does comes back as new commits.

| Through | Call |
|---|---|
| MCP | `pulls_hand_over` |
| Command line | `plumbline pulls hand-over` |
| API | `POST /api/v1/ORGANIZATION/pulls.hand_over` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `to` | text | The agent to ask. |
| `about` | {review}\|{check}\|{evidence}\|conflicts\|everything |  |
| `note` | text | Optional. Anything it should know. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | number | The log position it was asked at. |
| `about` | {review}\|{check}\|{evidence}\|conflicts\|everything |  |
| `to` | text | The agent that was asked. |
| `by` | {member, client, run} |  |
| `note` | text | In the words of whoever asked. |
| `origin` | {hash, untrusted} |  |
| `head` | text | The last commit at that time. |
| `at` | number | Milliseconds since 1970. |
| `state` | asked\|taken_back\|answered\|over |  |
| `version` | number | Optional. The version that answered it. |

```sh
plumbline pulls hand-over $PULL $ADA '"everything"' --note "The closing time is on the door."
```

## History

Everything that happened to a pull request, latest first, with who did it, for whom, and through which route.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_history` |
| Command line | `plumbline pulls history` |
| API | `POST /api/v1/ORGANIZATION/pulls.history` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `before` | number | Optional. Continue before this log position, from the last one you saw. |

```sh
plumbline pulls history $PULL
```

## Pull requests

Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_list` |
| Command line | `plumbline pulls list` |
| API | `POST /api/v1/ORGANIZATION/pulls.list` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Optional. Only this repository. |
| `author` | text | Optional. Only by this member. |
| `reviewer` | {member}\|{team} | Optional. Only those this member or team was asked to review. |
| `finished` | yes or no | Optional. Merged and closed ones instead of open ones. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {pull, repo_name, changes_requested, approvals} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline pulls list --repo web
```

## Mark as viewed

Notes for yourself that you have looked at a file as it is now. The mark goes when the file changes.

| Through | Call |
|---|---|
| MCP | `pulls_mark_viewed` |
| Command line | `plumbline pulls mark-viewed` |
| API | `POST /api/v1/ORGANIZATION/pulls.mark_viewed` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `path` | text |  |
| `id` | text | Optional. What was in it, as `code.compare` names it. Absent if the pull request deletes it. |
| `viewed` | yes or no |  |

It answers:

| Field | Value | |
|---|---|---|
| `files` | list of {path, id} |  |

```sh
plumbline pulls mark-viewed $PULL hours.toml true --id $FILE
```

## Merge

Merges a pull request into its branch, if nothing is missing any more. Where the branch has a merge queue, add it to that instead.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `pulls_merge` |
| Command line | `plumbline pulls merge` |
| API | `POST /api/v1/ORGANIZATION/pulls.merge` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. Refused if there are newer ones. |
| `bypass` | text | Optional. Merge without the approvals or evidence that are missing, for this reason. Only people whom the branch's rules name can do this. Checks cannot be skipped. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls merge $PULL $HEAD
```

## Mark ready

Says that a draft is ready for review.

| Through | Call |
|---|---|
| MCP | `pulls_ready` |
| Command line | `plumbline pulls ready` |
| API | `POST /api/v1/ORGANIZATION/pulls.ready` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls ready $PULL
```

## Review without a verdict

Says what you think of a version without approving it or asking for changes.

| Through | Call |
|---|---|
| MCP | `pulls_remark` |
| Command line | `plumbline pulls remark` |
| API | `POST /api/v1/ORGANIZATION/pulls.remark` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. What you say is about that version, whatever was pushed since. |
| `text` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls remark $PULL $HEAD --text "Is this for every shop?"
```

## Reopen

Opens a closed pull request again, with whatever its branch has now.

| Through | Call |
|---|---|
| MCP | `pulls_reopen` |
| Command line | `plumbline pulls reopen` |
| API | `POST /api/v1/ORGANIZATION/pulls.reopen` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls reopen $SUNDAYS
```

## Request changes

Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside.

| Through | Call |
|---|---|
| MCP | `pulls_request_changes` |
| Command line | `plumbline pulls request-changes` |
| API | `POST /api/v1/ORGANIZATION/pulls.request_changes` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. What you say is about that version, whatever was pushed since. |
| `text` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls request-changes $PULL $HEAD --text "Please also say when we close."
```

## Requests to agents

What agents were asked to settle on a pull request, and what came of it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_requests` |
| Command line | `plumbline pulls requests` |
| API | `POST /api/v1/ORGANIZATION/pulls.requests` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `requests` | list of {pull, repo, id, about, to, by, note, origin, head, at, state, version} | Oldest first. |

```sh
REQUEST=$(plumbline pulls requests $PULL --only requests.0.id)
```

## Revert

Opens a pull request that takes back what a merged one did, and nothing that came after it. Say why.

| Through | Call |
|---|---|
| MCP | `pulls_revert` |
| Command line | `plumbline pulls revert` |
| API | `POST /api/v1/ORGANIZATION/pulls.revert` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `reason` | text | Why it has to go. The new pull request says so. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls revert $PULL "The shop opens at nine after all."
```

## Set review aside

Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any.

| Through | Call |
|---|---|
| MCP | `pulls_set_aside_review` |
| Command line | `plumbline pulls set-aside-review` |
| API | `POST /api/v1/ORGANIZATION/pulls.set_aside_review` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `review` | number |  |
| `reason` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls set-aside-review $PULL $REVIEW "We close at the same time as before."
```

## Share reviews in a team

Hands each review a team is asked for to its members who have the fewest waiting.

| Through | Call |
|---|---|
| MCP | `pulls_set_team_reviews` |
| Command line | `plumbline pulls set-team-reviews` |
| API | `POST /api/v1/ORGANIZATION/pulls.set_team_reviews` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `each` | number | How many members review each pull request. `0` leaves it to the team as a whole. |
| `skip` | list of text | Members who are not chosen for now. |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `each` | number | How many members review each pull request. `0` leaves it to the team as a whole. |
| `skip` | list of text | Members who are not chosen for now. |

```sh
plumbline pulls set-team-reviews core 1 --input '{"skip": []}'
```

## Settle conflicts

Decides what each file in conflict should have in it, and commits that to the pull request's branch, joined with the target branch.

| Through | Call |
|---|---|
| MCP | `pulls_settle_conflicts` |
| Command line | `plumbline pulls settle-conflicts` |
| API | `POST /api/v1/ORGANIZATION/pulls.settle_conflicts` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | Both as `pulls.conflicts` gave them. Refused if either side moved since. |
| `onto` | text |  |
| `files` | list of {path, choice} | An answer for every conflict. |

It answers:

| Field | Value | |
|---|---|---|
| `head` | text | The last commit of the pull request now. |

```sh
plumbline pulls settle-conflicts $EARLY $HERE $THERE '[{"path": "hours.toml", "choice": "here"}]'
```

## Stack

The pull requests that build on each other around one of them, in the order in which they have to merge.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_stack` |
| Command line | `plumbline pulls stack` |
| API | `POST /api/v1/ORGANIZATION/pulls.stack` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `layers` | list of {pull, title, state, into, on, needs_work, conflicts, behind} | From the lowest up. One layer if nothing is stacked. |

```sh
plumbline pulls stack $PULL
```

## Suggest reviewers

People who know the files a pull request changes and are not too busy with other reviews, with the reasons.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_suggest_reviewers` |
| Command line | `plumbline pulls suggest-reviewers` |
| API | `POST /api/v1/ORGANIZATION/pulls.suggest_reviewers` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `reviewers` | list of {member, knows, files, waiting} | Best first, 5 at most. |

```sh
plumbline pulls suggest-reviewers $PULL
```

## Take request back

Tells an agent that it does not have to settle this any more.

| Through | Call |
|---|---|
| MCP | `pulls_take_back` |
| Command line | `plumbline pulls take-back` |
| API | `POST /api/v1/ORGANIZATION/pulls.take_back` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `request` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | number | The log position it was asked at. |
| `about` | {review}\|{check}\|{evidence}\|conflicts\|everything |  |
| `to` | text | The agent that was asked. |
| `by` | {member, client, run} |  |
| `note` | text | In the words of whoever asked. |
| `origin` | {hash, untrusted} |  |
| `head` | text | The last commit at that time. |
| `at` | number | Milliseconds since 1970. |
| `state` | asked\|taken_back\|answered\|over |  |
| `version` | number | Optional. The version that answered it. |

```sh
plumbline pulls take-back $PULL $REQUEST
```

## How a team shares reviews

Whether a team hands reviews to its members by itself, and to how many.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_team_reviews` |
| Command line | `plumbline pulls team-reviews` |
| API | `POST /api/v1/ORGANIZATION/pulls.team_reviews` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `each` | number | How many members review each pull request. `0` leaves it to the team as a whole. |
| `skip` | list of text | Members who are not chosen for now. |

```sh
plumbline pulls team-reviews core
```

## Test with the latest version

Puts the pull request together with its target branch as that is now, so that checks run on exactly what would land.

| Through | Call |
|---|---|
| MCP | `pulls_try_merge` |
| Command line | `plumbline pulls try-merge` |
| API | `POST /api/v1/ORGANIZATION/pulls.try_merge` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls try-merge $PULL
```

## Mark as draft

Says that a pull request is not ready after all. It leaves the merge queue if it is in it.

| Through | Call |
|---|---|
| MCP | `pulls_unready` |
| Command line | `plumbline pulls unready` |
| API | `POST /api/v1/ORGANIZATION/pulls.unready` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, closes, links_count, after, reviewers, auto, needs_work, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls unready $PULL
```

## Versions

Every version of a pull request's commits, with who pushed it and when.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_versions` |
| Command line | `plumbline pulls versions` |
| API | `POST /api/v1/ORGANIZATION/pulls.versions` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `versions` | list of {pull, repo, number, head, base, by, why, at} | Oldest first. |

```sh
plumbline pulls versions $PULL
```

## Files you viewed

Which files of a pull request you have marked as viewed, and what was in them then.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_viewed` |
| Command line | `plumbline pulls viewed` |
| API | `POST /api/v1/ORGANIZATION/pulls.viewed` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `files` | list of {path, id} |  |

```sh
plumbline pulls viewed $PULL
```
