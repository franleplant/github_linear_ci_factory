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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls accept-content $TARTS $ASIDE   # refused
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls accept-rules $TARTS $ASIDE   # refused
```

## Apply suggestion

Changes the lines as suggested, in one commit on the pull request's branch, and settles those comments.

| Through | Call |
|---|---|
| MCP | `pulls_apply_suggestions` |
| Command line | `plumbline pulls apply-suggestions` |
| API | `POST /api/v1/ORGANIZATION/pulls.apply_suggestions` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `head` | text | The last commit you looked at. |
| `threads` | list of text | The comments whose suggestions to take, all in one commit. |

It answers:

| Field | Value | |
|---|---|---|
| `head` | text | The last commit of the pull request now. |

```sh
plumbline pulls apply-suggestions $PULL $HEAD $THREAD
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
| `text` | text | Optional. It can be left out when you approve, or when `comments` say it all. |
| `comments` | list of {on, text, suggestion} | Optional. Comments on lines that go with it. The author hears of all of it at once. |
| `with_kept` | yes or no | Optional. Also sends what you kept with `pulls.keep_comment`. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline pulls approve $PULL $HEAD --text "Ten is fair."
plumbline pulls approve $PULL $HEAD   # refused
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls ask-review $PULL "[{\"member\": \"$LIN\"}]"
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
| `on` | yes or no | `false` to take it back. It then waits for a person, whatever a policy says. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls auto-merge $TARTS --on=false
```

## What became of branches

Which pull request each branch of a repository was last proposed with, and which branches are done: all that is on them has merged, and nothing open builds on them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_branches` |
| Command line | `plumbline pulls branches` |
| API | `POST /api/v1/ORGANIZATION/pulls.branches` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {name, commit, pull, title, state, moved_on, done} | By name. A branch that you see no pull request of is not here. |

```sh
plumbline pulls branches shop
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
plumbline pulls catch-up $PULL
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
| `files` | list of {path, moved_from, before, after, id_before, id_after, lines_added, lines_removed, kind, critical} | Most worth reading first: critical code, then by what a file is for. |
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls close $TARTS
```

## Comment

Comments on a pull request, or on some of its lines, perhaps with what they should be instead. To reply, use chat.post with thread: and the comment's identifier.

| Through | Call |
|---|---|
| MCP | `pulls_comment` |
| Command line | `plumbline pulls comment` |
| API | `POST /api/v1/ORGANIZATION/pulls.comment` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `text` | text | Optional. Markdown. |
| `on` | {path, side, from, to, head} | Optional. The lines it is about. The whole pull request, if left out. |
| `suggestion` | text | Optional. What those lines should be instead. It can be applied with one action. |
| `topic` | text | Optional. For programs and agents: what you report on, such as `coverage`. Reporting on it again changes your earlier comment and does not add another. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | text | The identifier of the message that began it. |
| `by` | {member, client, run} |  |
| `by_person` | yes or no | Written by a person on screen, and not by an agent or a program. |
| `at` | number | Milliseconds since 1970. |
| `on` | {path, side, from, to, head} | Optional. |
| `base` | text | Optional. Where the file was at that time, for lines as they were before the change. |
| `suggestion` | text | Optional. What those lines should be instead. |
| `origin` | {hash, untrusted} |  |
| `applied` | text | Optional. The commit that took the suggestion. |
| `topic` | text | Optional. What a program reports about here. It has one comment for each, and changes it. |
| `updates` | number | How often it was changed since. |
| `promoted` | {member, client, run} | Optional. The person who thought it worth everyone's attention. |
| `resolved` | {by, at} | Optional. |

```sh
THREAD=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls comment $PULL --text "Ten is what others ask." --on "{\"path\": \"prices.toml\", \"side\": \"after\", \"from\": 4, \"to\": 4, \"head\": \"$HEAD\"}" --suggestion "cake = 10" --only id)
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
ONTO=$(plumbline pulls conflicts $PULL --only onto)
plumbline pulls conflicts $PULL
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
| `closes` | list of text | Optional. Tickets that are done when this merges. Saying "Closes #k3f9" in the description does the same. |
| `after` | list of number | Optional. Pull requests that have to merge first. |
| `draft` | yes or no | Optional. Not ready for review yet. |
| `unsure` | {tried, assumed, least_sure} | Optional. What you tried and gave up, assumed, and are least sure of. An agent has to say this before its pull request can be reviewed. Give empty lists if there is nothing to say. |
| `template` | text | Optional. Which of the repository's templates the description follows, if it has several. See pulls.templates. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls create shop scones "Sell scones" --description - < scones.md
plumbline pulls create shop scones "Sell scones" --description "They are nice."   # refused
TARTS=$(plumbline pulls create shop tarts "Sell tarts" --into cakes --description "They sell well elsewhere." --only pull.id)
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
plumbline pulls diff $PULL prices.toml
```

## Drop a kept comment

Takes away a comment that you kept for your review and have not sent, or all of them.

| Through | Call |
|---|---|
| MCP | `pulls_drop_comment` |
| Command line | `plumbline pulls drop-comment` |
| API | `POST /api/v1/ORGANIZATION/pulls.drop_comment` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `comment` | number | Optional. The comment, as `pulls.kept_comments` names it. All of them, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `comments` | list of {id, at, on, text, suggestion} | In the order in which you wrote them. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline pulls drop-comment $PULL --comment $KEPT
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
| `template` | text | Optional. Another of the repository's templates for the description. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls edit $PULL --title "Sell cakes in the shop"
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
ASIDE=$(plumbline pulls get $TARTS --only pull.head)
HEAD=$(plumbline pulls get $PULL --only pull.head)
plumbline pulls get $PULL
```

## Ask an agent

Asks an agent to settle a comment, what a reviewer asked for, a failed check, missing evidence, or conflicts. An agent of Plumbline begins by itself. What it does comes back as new commits.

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
| `about` | {comment}\|{review}\|{check}\|{evidence}\|conflicts\|corrected\|everything |  |
| `note` | text | Optional. Anything it should know. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | number | The log position it was asked at. |
| `about` | {comment}\|{review}\|{check}\|{evidence}\|conflicts\|corrected\|everything |  |
| `to` | text | The agent that was asked. |
| `by` | {member, client, run} |  |
| `note` | text | In the words of whoever asked. |
| `origin` | {hash, untrusted} |  |
| `head` | text | The last commit at that time. |
| `at` | number | Milliseconds since 1970. |
| `state` | asked\|taken_back\|answered\|over |  |
| `version` | number | Optional. The version that answered it. |
| `run` | text | Optional. The run in which an agent of Plumbline works on it. Absent for one that works elsewhere, and until it begins. |
| `begins` | yes or no | Optional. An agent of Plumbline is about to begin on it, and has not read it yet. |
| `before` | text | Optional. The run in which that agent had worked on the pull request last before. |
| `not_started` | text | Optional. Why the agent could not begin. |
| `stopped` | number | Optional. When that run ended without a new version, in milliseconds since 1970. |

```sh
REQUEST=$(plumbline pulls hand-over $PULL $LIN "{\"comment\": \"$THREAD\"}" --note "Please check the price of tea too." --only id)
```

## Ask for what is not shown

Sends a pull request back to its author, because nothing shows that it does what these criteria of its tickets ask for. An agent of Plumbline goes on with it by itself. It cannot merge until something shows them, or you say that they may stay open or approve it with its new commits. Takes a person who can write to the tickets.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `pulls_have_shown` |
| Command line | `plumbline pulls have-shown` |
| API | `POST /api/v1/ORGANIZATION/pulls.have_shown` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `criteria` | list of {ticket, criterion} | Those that no evidence addresses, from `unaddressed` of pulls.get. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls have-shown $PULL "{\"ticket\": \"k3f9\", \"criterion\": \"1\"}"   # refused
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

## Keep for your review

Keeps a comment on lines until you review the pull request. Only you see it until then. Send it with your review by saying `with_kept`.

| Through | Call |
|---|---|
| MCP | `pulls_keep_comment` |
| Command line | `plumbline pulls keep-comment` |
| API | `POST /api/v1/ORGANIZATION/pulls.keep_comment` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `on` | {path, side, from, to, head} | The lines it is about. |
| `text` | text | Optional. Markdown. It can be left out beside a suggestion. |
| `suggestion` | text | Optional. What those lines should be instead. It can be applied with one action. |
| `instead_of` | number | Optional. One that you kept before, which this takes the place of. |

It answers:

| Field | Value | |
|---|---|---|
| `comments` | list of {id, at, on, text, suggestion} | In the order in which you wrote them. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline pulls keep-comment $PULL --on "$LINE" --text "Is this with tax?"
KEPT=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls keep-comment $PULL --on "$LINE" --text "Who asked for this?" --only comments.0.id)
```

## Comments you kept

The comments on a pull request that you keep for your review and have not sent. Nobody else sees them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_kept_comments` |
| Command line | `plumbline pulls kept-comments` |
| API | `POST /api/v1/ORGANIZATION/pulls.kept_comments` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `comments` | list of {id, at, on, text, suggestion} | In the order in which you wrote them. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline pulls kept-comments $PULL
```

## Pull requests

Pull requests you can see, newest first: open ones, or finished ones. Narrow them by repository, author or reviewer, or ask for those that wait for your own review.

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
| `waiting` | yes or no | Optional. Only those that wait for your own review: asked of you, or of a team you are in while nobody in it has answered. Those of agents that you answer for are there too if they wait for a person and nobody was asked. They come all at once, the one that waited longest first. |
| `finished` | yes or no | Optional. Merged and closed ones instead of open ones. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {pull, repo_name, changes_requested, approvals, stands, size, weight, asked_at, merges, doubtful, at_work, beside, left_over, beside_unseen, asked_before} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline pulls list --waiting
plumbline pulls list --repo shop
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
plumbline pulls mark-viewed $PULL --path prices.toml --viewed --id $FILE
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls merge $PULL $HEAD
```

## Show to everyone

Puts a comment by a program or agent among those of people, with your name on it.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_promote_comment` |
| Command line | `plumbline pulls promote-comment` |
| API | `POST /api/v1/ORGANIZATION/pulls.promote_comment` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `thread` | text |  |
| `on` | yes or no | `false` to fold it away again. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | text | The identifier of the message that began it. |
| `by` | {member, client, run} |  |
| `by_person` | yes or no | Written by a person on screen, and not by an agent or a program. |
| `at` | number | Milliseconds since 1970. |
| `on` | {path, side, from, to, head} | Optional. |
| `base` | text | Optional. Where the file was at that time, for lines as they were before the change. |
| `suggestion` | text | Optional. What those lines should be instead. |
| `origin` | {hash, untrusted} |  |
| `applied` | text | Optional. The commit that took the suggestion. |
| `topic` | text | Optional. What a program reports about here. It has one comment for each, and changes it. |
| `updates` | number | How often it was changed since. |
| `promoted` | {member, client, run} | Optional. The person who thought it worth everyone's attention. |
| `resolved` | {by, at} | Optional. |

```sh
plumbline pulls promote-comment $PULL $THREAD --on   # refused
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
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
| `text` | text | Optional. It can be left out when you approve, or when `comments` say it all. |
| `comments` | list of {on, text, suggestion} | Optional. Comments on lines that go with it. The author hears of all of it at once. |
| `with_kept` | yes or no | Optional. Also sends what you kept with `pulls.keep_comment`. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline pulls remark $PULL $HEAD --with-kept
PLUMBLINE_TOKEN=$SECRET plumbline pulls remark $PULL $HEAD --text "Reads well."
```

## Remove policy for merging without a person

Ends a policy. What waits to merge because of it waits for a person again. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_remove_unattended` |
| Command line | `plumbline pulls remove-unattended` |
| API | `POST /api/v1/ORGANIZATION/pulls.remove_unattended` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text |  |
| `reason` | text | Why it is not needed any more. |

```sh
plumbline pulls remove-unattended shop $POLICY "Not needed"   # refused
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls reopen $TARTS
```

## Reopen

Says that a comment is not settled after all.

| Through | Call |
|---|---|
| MCP | `pulls_reopen_thread` |
| Command line | `plumbline pulls reopen-thread` |
| API | `POST /api/v1/ORGANIZATION/pulls.reopen_thread` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `thread` | text | The identifier of the message that began it. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | text | The identifier of the message that began it. |
| `by` | {member, client, run} |  |
| `by_person` | yes or no | Written by a person on screen, and not by an agent or a program. |
| `at` | number | Milliseconds since 1970. |
| `on` | {path, side, from, to, head} | Optional. |
| `base` | text | Optional. Where the file was at that time, for lines as they were before the change. |
| `suggestion` | text | Optional. What those lines should be instead. |
| `origin` | {hash, untrusted} |  |
| `applied` | text | Optional. The commit that took the suggestion. |
| `topic` | text | Optional. What a program reports about here. It has one comment for each, and changes it. |
| `updates` | number | How often it was changed since. |
| `promoted` | {member, client, run} | Optional. The person who thought it worth everyone's attention. |
| `resolved` | {by, at} | Optional. |

```sh
plumbline pulls reopen-thread $PULL $THREAD
```

## Request changes

Says what has to change first. If you have write access, this holds up the merge until you approve or someone who manages the repository sets it aside. An agent of Plumbline that made it then goes on with it by itself.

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
| `text` | text | Optional. It can be left out when you approve, or when `comments` say it all. |
| `comments` | list of {on, text, suggestion} | Optional. Comments on lines that go with it. The author hears of all of it at once. |
| `with_kept` | yes or no | Optional. Also sends what you kept with `pulls.keep_comment`. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
REVIEW=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls request-changes $TARTS $ASIDE --text "Which tarts?" --only reviews.0.id)
PLUMBLINE_TOKEN=$SECRET plumbline pulls request-changes $PULL $HEAD --text "Fifteen is too much for a cake."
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
| `requests` | list of {pull, repo, id, about, to, by, note, origin, head, at, state, version, run, begins, before, not_started, stopped} | Oldest first. |

```sh
plumbline pulls requests $PULL
```

## Resolve

Says that a comment and its replies are settled.

| Through | Call |
|---|---|
| MCP | `pulls_resolve_thread` |
| Command line | `plumbline pulls resolve-thread` |
| API | `POST /api/v1/ORGANIZATION/pulls.resolve_thread` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `thread` | text | The identifier of the message that began it. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `id` | text | The identifier of the message that began it. |
| `by` | {member, client, run} |  |
| `by_person` | yes or no | Written by a person on screen, and not by an agent or a program. |
| `at` | number | Milliseconds since 1970. |
| `on` | {path, side, from, to, head} | Optional. |
| `base` | text | Optional. Where the file was at that time, for lines as they were before the change. |
| `suggestion` | text | Optional. What those lines should be instead. |
| `origin` | {hash, untrusted} |  |
| `applied` | text | Optional. The commit that took the suggestion. |
| `topic` | text | Optional. What a program reports about here. It has one comment for each, and changes it. |
| `updates` | number | How often it was changed since. |
| `promoted` | {member, client, run} | Optional. The person who thought it worth everyone's attention. |
| `resolved` | {by, at} | Optional. |

```sh
plumbline pulls resolve-thread $PULL $THREAD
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
| `closes` | list of text | Optional. Tickets that taking it back finishes, such as the one that says what is wrong. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls revert $PULL "Nobody bought any cake."
```

## Say what you were unsure of

Adds what you tried and gave up, what you assumed because nobody had said, and what you are least sure of. People see your assumptions first, and confirm or correct them.

| Through | Call |
|---|---|
| MCP | `pulls_say_unsure` |
| Command line | `plumbline pulls say-unsure` |
| API | `POST /api/v1/ORGANIZATION/pulls.say_unsure` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `tried` | list of text | Optional. What was tried and given up, and why. |
| `assumed` | list of text | Optional. What was assumed about what people want, where nobody had said. |
| `least_sure` | list of text | Optional. What is most likely to be wrong, or was hardest to check. |
| `remove` | list of number | Optional. Numbers of those you take back. Only your own, and only while nobody has answered them. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls say-unsure $PULL --assumed "Cakes are sold whole" --least-sure "How the price is rounded" --tried "A file for each cake, which nobody would keep in order"
```

## Set review aside

Makes a review stop counting, with a reason. Reviewers can do this with their own, and those who manage the repository with any. If an agent asked for changes, anyone whose approval would count can too.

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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls set-aside-review $TARTS $REVIEW "The menu says which."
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
plumbline pulls set-team-reviews core 1 --skip $LIN
```

## Set policy for merging without a person

Lets changes merge with no person involved, within limits on what they touch, how large and risky they are, their evidence, and who made them. It takes away nothing that the branch asks for. Try it first: a preview says what it means. Only a person can set it. Anyone else can propose it with `rules.propose`.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_set_unattended` |
| Command line | `plumbline pulls set-unattended` |
| API | `POST /api/v1/ORGANIZATION/pulls.set_unattended` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `id` | text | Optional. The policy to change. A new one, if left out. |
| `policy` | {pattern, mode, paths, except, files, lines, risk, authors, evidence, record, allow_untrusted} |  |
| `reason` | text | Why, for whoever wonders how a change got in. |

It answers:

| Field | Value | |
|---|---|---|
| `policy` | {id, repo, version, pattern, mode, paths, except, files, lines, risk, authors, evidence, record, allow_untrusted, set_by, set_at, removed} |  |
| `tried` | {consequences, past, would, reverted} |  |

```sh
plumbline pulls set-unattended shop --id $POLICY --policy '{"pattern": "main", "mode": "on"}' --reason "It works"   # refused
```

## Settle assumption

Says whether something the author assumed is right. The ticket then says so too, and a correction becomes one of its acceptance criteria and sends the pull request back to its author. Takes a person who can write to the ticket.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `pulls_settle_assumption` |
| Command line | `plumbline pulls settle-assumption` |
| API | `POST /api/v1/ORGANIZATION/pulls.settle_assumption` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `n` | number | Optional. The number of the assumption. |
| `about` | {ticket, criterion} | Optional. Instead of a number: a criterion that no evidence addresses. Confirming says that it may stay open. |
| `said` | text | Optional. Instead of a number: what its agent took for granted, word for word as in `at_end`. Everyone who can read the pull request sees it from then on. |
| `correction` | text | Optional. What holds instead. Leave it out if the assumption is right. |
| `ticket` | text | Optional. The ticket that is to say so. Needed only if the pull request finishes several. |

It answers:

| Field | Value | |
|---|---|---|
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls settle-assumption $PULL --said "Cakes are never cut"   # refused
plumbline pulls settle-assumption $PULL --n 1 --correction "Cakes are sold by the slice"   # refused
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
plumbline pulls settle-conflicts $PULL $HEAD $ONTO '[{"path": "prices.toml", "choice": {"text": "coffee = 12\ntea = 11\ncake = 10\n"}}]'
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
plumbline pulls stack $TARTS
```

## Suggest reviewers

People who own or know the files a pull request changes and are not too busy with other reviews, with the reasons.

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
| `reviewers` | list of {member, knows, files, owns, waiting} | Best first, 5 at most. |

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
| `about` | {comment}\|{review}\|{check}\|{evidence}\|conflicts\|corrected\|everything |  |
| `to` | text | The agent that was asked. |
| `by` | {member, client, run} |  |
| `note` | text | In the words of whoever asked. |
| `origin` | {hash, untrusted} |  |
| `head` | text | The last commit at that time. |
| `at` | number | Milliseconds since 1970. |
| `state` | asked\|taken_back\|answered\|over |  |
| `version` | number | Optional. The version that answered it. |
| `run` | text | Optional. The run in which an agent of Plumbline works on it. Absent for one that works elsewhere, and until it begins. |
| `begins` | yes or no | Optional. An agent of Plumbline is about to begin on it, and has not read it yet. |
| `before` | text | Optional. The run in which that agent had worked on the pull request last before. |
| `not_started` | text | Optional. Why the agent could not begin. |
| `stopped` | number | Optional. When that run ended without a new version, in milliseconds since 1970. |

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

## Pull request templates

What a repository wants to be told in a pull request: the headings of its description, which of them have to be filled in, and what belongs there. Read this before you open one. They are files in .forge/pull-requests.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_templates` |
| Command line | `plumbline pulls templates` |
| API | `POST /api/v1/ORGANIZATION/pulls.templates` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `into` | text | Optional. The branch that the change goes into. The default branch if left out. |

```sh
plumbline pulls templates shop
```

## Comments

What is known about each comment on a pull request: its lines, its suggestion, and whether it is settled. The words are in chat.read, with pull: and the number.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_threads` |
| Command line | `plumbline pulls threads` |
| API | `POST /api/v1/ORGANIZATION/pulls.threads` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `threads` | list of {pull, repo, id, by, by_person, at, on, base, suggestion, origin, applied, topic, updates, promoted, resolved, now} | Oldest first. |

```sh
plumbline pulls threads $PULL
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
| `version` | number | Pass as `expect` when changing it, to be refused if it changed in between. |

```sh
plumbline pulls try-merge $PULL
```

## Try a policy

What a policy for merging without a person would have done with the latest pull requests that merged, and what it means to turn it on. It changes nothing.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_try_unattended` |
| Command line | `plumbline pulls try-unattended` |
| API | `POST /api/v1/ORGANIZATION/pulls.try_unattended` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `policy` | {pattern, mode, paths, except, files, lines, risk, authors, evidence, record, allow_untrusted} |  |

It answers:

| Field | Value | |
|---|---|---|
| `consequences` | list of text | What this means, in plain words, the most serious first. |
| `past` | list of {pull, would, why_not, reverted} | The latest pull requests that merged into these branches, latest first. |
| `would` | number | How many of those would have merged by themselves. |
| `reverted` | number | How many of those that would have were taken back later. |

```sh
plumbline pulls try-unattended shop --policy '{"pattern": "main", "paths": ["*.toml"], "files": 1, "lines": 5}'
```

## Merging without a person

The policies of a repository that let changes merge with no person involved. There are none to begin with.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_unattended` |
| Command line | `plumbline pulls unattended` |
| API | `POST /api/v1/ORGANIZATION/pulls.unattended` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, repo, version, pattern, mode, paths, except, files, lines, risk, authors, evidence, record, allow_untrusted, set_by, set_at, removed} |  |
| `can_manage` | yes or no |  |

```sh
POLICY=$(plumbline pulls unattended shop --only items.0.id)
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
| `pull` | {id, repo, title, description, origin, author, asked_by, state, from, into, head, versions, content, contributors, described, said_unsure, template, closes, links_count, after, reviewers, owners_asked, maker_asked, auto, by_hand, needs_work, waits_for, rules_accepted, left_queue, trial, created_at, updated_at, closed_at, landed, reverts, hidden} |  |
| `hidden_links` | number | How many tickets and pull requests it is linked to that you cannot see. |
| `needed` | list of {what, text, waits, who, about, rule, critical, resolve} | What is still needed before it can merge. Empty when nothing is, or when it is finished. |
| `failing` | list of text | Checks that failed on exactly what would land, although no rule asks for them. `pulls.checks` has their runs. |
| `behind` | list of {rule, title, reason, agreed_by, can_change} | Why the rules are there that ask for some of it, and who can change them. |
| `verdict` | text | Whether it can merge, and how its evidence stands, in one line. That nothing is needed means only that the rules are met. |
| `stands` | {summary, good} | Optional. How its evidence stands. `evidence.view` has all of it. |
| `needs_queue` | yes or no | It merges through the queue. |
| `method` | merge\|squash\|rebase | How its commits will be put on the branch. |
| `approvals` | list of {review, by, not, asked_for_it} | Approvals, and whether they count. |
| `reviews` | list of {pull, repo, id, by, in_person, verdict, text, comments, origin, version, head, evidence, at, answered, set_aside} | Reviews, oldest first. |
| `asked_before` | {review, text, version, at, times, unchanged, untouched} | Optional. You asked for changes, and what came of that. |
| `left_over` | {what, certain, into} | Optional. Nobody may want it any more, such as because its ticket was cancelled. Look at that before you go on with it. |
| `reworded` | {tickets, unseen} | Optional. An agent or a program changed what a person had asked for in its ticket, and no person agreed. |
| `evidence` | list of text | The evidence on it now, by identifier. |
| `may_set_aside` | list of number | Which of the reviews you may set aside. |
| `description_is_old` | yes or no | The description was written for an earlier version. |
| `unsure` | list of {pull, repo, n, kind, text, origin, by, at, about, settled} | What its author tried, assumed and is least sure of, and what people said about it. |
| `unaddressed` | list of {ticket, criterion, text, claim} | Criteria of its tickets that no evidence addresses, and that the author did not mention. |
| `at_end` | {left, assumed, settled, untrusted, hidden} | Optional. What the agent that made it said when its work was over, and did not say here. |
| `untrusted` | yes or no | The commits come from outside and nobody has accepted them. |
| `access` | none\|read\|write\|manage | What you may do here: `read`, `write` or `manage`. |
| `reverted_by` | list of number | Pull requests that take this one back, or will once they merge. Not those that were closed. |
| `taken_back` | yes or no | One of those merged, so it was taken back. |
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
| `versions` | list of {pull, repo, number, head, base, by, why, at, size, weight} | Oldest first. |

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

## Whether it merges by itself

What each policy for merging without a person says about a pull request, and why it does not cover it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `pulls_why_unattended` |
| Command line | `plumbline pulls why-unattended` |
| API | `POST /api/v1/ORGANIZATION/pulls.why_unattended` |

It takes:

| Field | Value | |
|---|---|---|
| `pull` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `by_hand` | yes or no | Someone wants a person to merge it, so no policy does. |
| `policies` | list of {policy, version, mode, why_not} |  |

```sh
plumbline pulls why-unattended $TARTS
```
