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
SUNDAYS=$(plumbline pulls create web later "Open on Sundays" --description "The shop also opens on Sundays." --draft --only pull.id)
PULL=$(plumbline pulls create web hours "Open at eight" --description "The shop opens at eight from May." --closes $TICKET --only pull.id)
PULL=$(plumbline pulls create web hours "Open at eight" --description "The shop opens at eight from May." --only pull.id)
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
