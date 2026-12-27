<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: evidence

Everything that can be done with evidence. [The guide](../guide/evidence.md) explains how it fits together.

## Evidence behind something

What a run produced as evidence, how the acceptance criteria of a ticket stand on the pull requests that address it, or what shows the claims of the pull requests in a deployment, preview or release.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_about` |
| Command line | `plumbline evidence about` |
| API | `POST /api/v1/ORGANIZATION/evidence.about` |

It takes:

| Field | Value | |
|---|---|---|
| `of` | text | `run:ID`, `ticket:ID`, `deployment:ID`, `preview:ID` or `release:REPOSITORY/ID`. |

It answers:

| Field | Value | |
|---|---|---|
| `reports` | list of {id, repo, commit, tree, tool, version, source, inputs, report, files, results, failed, undecided, by, at, seq, origin, kept_for} | What the tools of a run said, in order. |
| `changes` | list of {on, repo, summary, claims, claims_not_shown} | The pull requests behind it, each with what shows its claims. For a ticket, those that address it. |
| `changes_not_shown` | number | How many more pull requests are in it. Open them for their evidence. |

```sh
plumbline evidence about ticket:$TICKET
```

## Confirm that it fits

Says, after comparing the two, that what a check states is what the claim means. Not for whoever made the change or proposed the link. Changing either asks for it again.

| Through | Call |
|---|---|
| MCP | `evidence_accept_match` |
| Command line | `plumbline evidence accept-match` |
| API | `POST /api/v1/ORGANIZATION/evidence.accept_match` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | What you are looking at: a pull request such as `pull:12`, or `repo:NAME` for the main branch. |
| `claim` | text |  |
| `check` | text |  |
| `statement` | text | Optional. The statement you read, if you want to be sure that it has not changed since. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text | The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. |
| `reading` | text | What the check states, in plain language. |
| `model` | yes or no | It is about a model, and not about the code itself. |
| `tied_by` | list of text | Optional. Checks that run the code against the model. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |
| `accepted` | {by, at, on, of} | Optional. |

```sh
plumbline evidence accept-match pull:$PULL $CLAIM "$CHECK"
```

## Accept report against claim

Takes a failing result that was sent in as true. The claim is then shown as failing, whatever else supports it.

| Through | Call |
|---|---|
| MCP | `evidence_accept_report` |
| Command line | `plumbline evidence accept-report` |
| API | `POST /api/v1/ORGANIZATION/evidence.accept_report` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `evidence` | text | The evidence, as `batch.number` or the batch. |

```sh
plumbline evidence accept-report shop $CLAIM $REPORT.2
```

## Accept weakened check

Accepts that a change weakens one check, with a reason. A person who did not make the change has to do this. It covers exactly the old and new text shown.

| Through | Call |
|---|---|
| MCP | `evidence_accept_warning` |
| Command line | `plumbline evidence accept-warning` |
| API | `POST /api/v1/ORGANIZATION/evidence.accept_warning` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | The pull request, such as `pull:12`. |
| `warning` | text | The warning, by its identifier. |
| `why` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `warning` | text | Identifies the warning with its old and new text. |
| `said` | {by, at, why, origin} |  |

```sh
plumbline evidence accept-warning pull:$PULL k3f9a "The test moved to another file."   # refused
```

## Add claim

Says something that should hold, for a pull request or always in a repository, so that evidence can be linked to it. If a ticket that the pull request finishes asks for the same in the same words, you get that claim, and there is still only one.

| Through | Call |
|---|---|
| MCP | `evidence_add_claim` |
| Command line | `plumbline evidence add-claim` |
| API | `POST /api/v1/ORGANIZATION/evidence.add_claim` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Optional. The pull request it is about, such as `pull:12`. Leave it out for a claim that the repository says always holds. |
| `repo` | text | Optional. The repository, for a claim that always holds. |
| `text` | text | One sentence that can be true or false, such as "A refund never exceeds what was paid". |
| `paths` | list of text | Optional. For a repository's claim: look at it for changes to these paths only. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Stays the same across pull requests, and when the words change. |
| `repo` | text |  |
| `text` | text |  |
| `from` | {ticket}\|{repository}\|{author}\|{reviewer} |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
CLAIM=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence add-claim --on pull:$PULL --text "Two teas cost 22" --only id)
ALWAYS=$(plumbline evidence add-claim --repo shop --text "No price is below zero" --paths prices.toml --only id)
```

## Ask for stronger evidence

Asks for a claim to be supported more strongly, and can name a person or agent to supply it. It shows on the claim until the evidence is there.

| Through | Call |
|---|---|
| MCP | `evidence_ask` |
| Command line | `plumbline evidence ask` |
| API | `POST /api/v1/ORGANIZATION/evidence.ask` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `at_least` | asserted\|reviewed\|demonstrated\|tested\|checked_within_limits\|proved |  |
| `why` | text | What is missing, for whoever supplies it. |
| `assignee` | text | Optional. A person or agent who should supply it. |
| `on` | text | Optional. The change it is asked for on. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `disputed` | {by, at, why, origin} | Optional. The author disagrees with it. It still counts. |
| `withdrawn` | {by, at, why, origin} | Optional. It no longer counts. |
| `wanted` | {at_least, by, at, why, origin, assignee, on, run, not_started} | Optional. |

```sh
plumbline evidence ask shop $CLAIM tested "Show it for more than one order." --assignee $ADA --on pull:$PULL
```

## Evidence in short

What the evidence of several changes comes to: how many claims each makes, how many of them are supported or fail, and how many checks it weakens. For lists, before you open one.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_brief` |
| Command line | `plumbline evidence brief` |
| API | `POST /api/v1/ORGANIZATION/evidence.brief` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | list of text | Up to 50 changes, each named as for `evidence.view`, such as `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {on, summary, claims, claims_not_shown, failing, supported, not_reviewed, asserted, disputed, idle, weakened, good} | Those that you can see, in the order in which you asked. |

```sh
plumbline evidence brief pull:$PULL
```

## Claim history

How a claim stood on the main branch over time, and what people and agents did with it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_claim_history` |
| Command line | `plumbline evidence claim-history` |
| API | `POST /api/v1/ORGANIZATION/evidence.claim_history` |

It takes:

| Field | Value | |
|---|---|---|
| `claim` | text |  |
| `repo` | text | Optional. Only needed for a claim that comes from a ticket, which can stand differently in each repository. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | {id, text, from, by} |  |
| `state` | {repo, claim, disputed, withdrawn, wanted} |  |
| `points` | list of {repo, claim, seq, at, commit, standing, pull} | How it stood on the main branch, newest first. |
| `events` | list of {seq, at, actor, event} | What happened to it, newest first. |

```sh
plumbline evidence claim-history $CLAIM --repo shop
```

## Custom view of evidence

The page that a repository itself has for this tool or kind of evidence, in .forge/views on its main branch. It is shown shut off from everything but the evidence.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_custom_view` |
| Command line | `plumbline evidence custom-view` |
| API | `POST /api/v1/ORGANIZATION/evidence.custom_view` |

It takes:

| Field | Value | |
|---|---|---|
| `evidence` | text | `batch.number`, as shown with the evidence. |

It answers:

| Field | Value | |
|---|---|---|
| `view` | {path, html} | Optional. |
| `looked_for` | list of text | The files it could be in, first the one that wins. |

```sh
plumbline evidence custom-view $REPORT.0
```

## Dispute claim

Says that a claim is wrong or does not belong here. Everyone sees it, and the claim still counts until whoever it came from withdraws it.

| Through | Call |
|---|---|
| MCP | `evidence_dispute_claim` |
| Command line | `plumbline evidence dispute-claim` |
| API | `POST /api/v1/ORGANIZATION/evidence.dispute_claim` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `why` | text |  |
| `undo` | yes or no | Optional. Takes it back. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `disputed` | {by, at, why, origin} | Optional. The author disagrees with it. It still counts. |
| `withdrawn` | {by, at, why, origin} | Optional. It no longer counts. |
| `wanted` | {at_least, by, at, why, origin, assignee, on, run, not_started} | Optional. |

```sh
plumbline evidence dispute-claim shop $CLAIM "They do." --undo
plumbline evidence dispute-claim shop $CLAIM "Nobody orders two teas."
```

## Edit claim

Changes the words of a claim, or which paths it is about. Matches that were accepted for the old words have to be accepted again.

| Through | Call |
|---|---|
| MCP | `evidence_edit_claim` |
| Command line | `plumbline evidence edit-claim` |
| API | `POST /api/v1/ORGANIZATION/evidence.edit_claim` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `text` | text | Optional. |
| `paths` | list of text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Stays the same across pull requests, and when the words change. |
| `repo` | text |  |
| `text` | text |  |
| `from` | {ticket}\|{repository}\|{author}\|{reviewer} |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |

```sh
plumbline evidence edit-claim shop $ALWAYS --text "Every price is above zero"
```

## Tests that stop it

The tests that failed on this version of a change. For each: what added it, who wrote it, the claim it supports, and which person accepted that. Question one with evidence.question_test.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_failing_tests` |
| Command line | `plumbline evidence failing-tests` |
| API | `POST /api/v1/ORGANIZATION/evidence.failing_tests` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Such as `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `tests` | list of {check, why, path, line, wrote, claims, behind} |  |
| `more` | number | How many more failed. |

```sh
plumbline evidence failing-tests pull:$PULL
```

## Piece of evidence

Everything about one result: what was checked, how it ended, its limits and assumptions, and how to make it again.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_get` |
| Command line | `plumbline evidence get` |
| API | `POST /api/v1/ORGANIZATION/evidence.get` |

It takes:

| Field | Value | |
|---|---|---|
| `evidence` | text | `batch.number`, as shown with the evidence. |

It answers:

| Field | Value | |
|---|---|---|
| `result` | {id, check, tool, version, name, kind, ended, why, statement, limits, cases, states, partial, generated, seed, assumes, counterexample, measured, findings, all_findings, recording, place, claims, strength, says, source, by, at, commit, current, same_inputs, together, carried, after_retry, inconsistent, repeats, kept_for} |  |
| `repo` | text |  |
| `files` | list of {id, place, name, media, size, hash, by, at} | The output it was read from and what came with it. |
| `claims` | list of {claim, link} | The claims it is linked to in this repository. |
| `kept_for` | text | Optional. |

```sh
plumbline evidence get $REPORT.0
```

## Link check to claim

Says that a check is evidence for a claim, with what it states in plain language. Someone who did not work on the change then confirms that it fits.

| Through | Call |
|---|---|
| MCP | `evidence_link` |
| Command line | `plumbline evidence link` |
| API | `POST /api/v1/ORGANIZATION/evidence.link` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text | The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`, as evidence shows it. |
| `reading` | text | What the check states, in plain language, for whoever reviews it. |
| `model` | yes or no | Optional. It is about a model, and not about the code itself. |
| `tied_by` | list of text | Optional. Checks that run the code against the model. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text | The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. |
| `reading` | text | What the check states, in plain language. |
| `model` | yes or no | It is about a model, and not about the code itself. |
| `tied_by` | list of text | Optional. Checks that run the code against the model. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |
| `accepted` | {by, at, on, of} | Optional. |

```sh
plumbline evidence link shop $CLAIM "JUnit/cups are counted" "There are 40 cups after two teas."
PLUMBLINE_TOKEN=$SECRET plumbline evidence link shop $CLAIM "$CHECK" "One order of two teas costs 22."
```

## Evidence of a repository

What tools said about a repository's versions, newest first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_list` |
| Command line | `plumbline evidence list` |
| API | `POST /api/v1/ORGANIZATION/evidence.list` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | Optional. Only for this commit, branch or tag. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `batches` | list of {id, repo, commit, tree, tool, version, source, inputs, report, files, results, failed, undecided, by, at, seq, origin, kept_for} |  |
| `next` | text | Optional. Pass as `after` for the next page. |

```sh
plumbline evidence list shop --commit $NEXT
```

## Say what is not shown

Says that nothing shows a claim on a change you worked on, and why. Reviewers see it on the claim, which stays unsupported until there is evidence.

| Through | Call |
|---|---|
| MCP | `evidence_not_shown` |
| Command line | `plumbline evidence not-shown` |
| API | `POST /api/v1/ORGANIZATION/evidence.not_shown` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | Such as `pull:12`. |
| `claim` | text | Optional. The claim that nothing shows. Leave it out to say why there is no recording from before and after. |
| `why` | text | Optional. What was tried, and what it would take. |
| `undo` | yes or no | Optional. Takes it back. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline evidence not-shown pull:$PULL --claim $CLAIM --undo
PLUMBLINE_TOKEN=$SECRET plumbline evidence not-shown pull:$PULL --claim $CLAIM --why "The tests do not reach the till yet."
```

## Open ticket for failing case

Opens a ticket with the steps that lead to the failure and how to repeat it.

| Through | Call |
|---|---|
| MCP | `evidence_open_ticket` |
| Command line | `plumbline evidence open-ticket` |
| API | `POST /api/v1/ORGANIZATION/evidence.open_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `evidence` | text |  |
| `team` | text | The team that should look at it. |

It answers:

| Field | Value | |
|---|---|---|
| `ticket` | text |  |

```sh
plumbline evidence open-ticket $REPORT.2 core
```

## Evidence overview

For each repository you can read, by name: how many of the things it says always hold are supported, which of them fail, became weaker or are no longer checked, which open pull requests have failing claims or weaken a check, and how many changes merged lately without claiming anything.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_overview` |
| Command line | `plumbline evidence overview` |
| API | `POST /api/v1/ORGANIZATION/evidence.overview` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {repo, name, properties, supported, failing, weaker, stopped, to_look_at, look_at, pulls_to_look_at, pulls, merged, silent} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline evidence overview
```

## Add or remove critical code

Adds a piece of a change to the code most worth reading, or takes one away. Everyone sees who did it and why.

| Through | Call |
|---|---|
| MCP | `evidence_pick_code` |
| Command line | `plumbline evidence pick-code` |
| API | `POST /api/v1/ORGANIZATION/evidence.pick_code` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text |  |
| `path` | text |  |
| `name` | text | Optional. |
| `shown` | yes or no | False takes it away from the critical code. |
| `why` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `path` | text |  |
| `name` | text | Optional. The function or type. Without one, the file's changes outside of any. |
| `shown` | yes or no |  |
| `said` | {by, at, why, origin} |  |

```sh
plumbline evidence pick-code pull:$PULL prices.toml --shown --why "The one number that changes."
```

## Pictures of a recording

What happens in a recording, step by step, with a still picture of each. For whoever cannot play a video. A screenshot is shown as it is.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_pictures` |
| Command line | `plumbline evidence pictures` |
| API | `POST /api/v1/ORGANIZATION/evidence.pictures` |

It takes:

| Field | Value | |
|---|---|---|
| `evidence` | text | The recording or screenshot, such as `k3f9a.0`. |
| `from` | number | Optional. The step to begin with, counted from 0. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `account` | text | All of it in words. |
| `steps` | list of {at, text, chapter, picture} |  |
| `next` | number | Optional. The step to go on with. |
| `missing` | text | Optional. Why there are no pictures, if there are none. |

```sh
plumbline evidence pictures $SEEN.0
```

## Evidence settings

Whose reports a repository accepts, whether matches and weakened checks have to be accepted, and how long evidence is kept.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_policy` |
| Command line | `plumbline evidence policy` |
| API | `POST /api/v1/ORGANIZATION/evidence.policy` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `now` | {repo, version, trusted, retries_count, matches_accepted, warnings_accepted, tries_without, keep_days, set_by, set_at} |  |
| `before` | list of {repo, version, trusted, retries_count, matches_accepted, warnings_accepted, tries_without, keep_days, set_by, set_at} | Earlier versions, newest first. |

```sh
plumbline evidence policy shop
```

## Property catalog

What a repository says always holds, how strongly each is supported on the main branch, and what weakened or is no longer checked.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_properties` |
| Command line | `plumbline evidence properties` |
| API | `POST /api/v1/ORGANIZATION/evidence.properties` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | Optional. |
| `summary` | text |  |
| `properties` | list of {claim, state, standing, support, reviews, not_shown, idle, trying, history, weaker, stopped} |  |
| `withdrawn` | list of {claim, said} |  |

```sh
plumbline evidence properties shop
```

## Question this test

Asks about a test that stops a change. The question goes to the pull request that added the test, where its author and reviewers read it, or to this one if that is not known.

| Through | Call |
|---|---|
| MCP | `evidence_question_test` |
| Command line | `plumbline evidence question-test` |
| API | `POST /api/v1/ORGANIZATION/evidence.question_test` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | The change that it stops, such as `pull:12`. |
| `check` | text | The test, as evidence.failing_tests names it. |
| `text` | text | Why it should not stop this, or what is unclear about it. |

```sh
plumbline evidence question-test pull:$PULL "JUnit/cups are counted" "Do we still count cups?"   # refused
```

## Make evidence again

Runs the step that made this evidence again, on the same contents. If it says something else, both are shown and the evidence counts as inconsistent.

| Through | Call |
|---|---|
| MCP | `evidence_repeat` |
| Command line | `plumbline evidence repeat` |
| API | `POST /api/v1/ORGANIZATION/evidence.repeat` |

It takes:

| Field | Value | |
|---|---|---|
| `evidence` | text | `batch.number`, as shown with the evidence. |

It answers:

| Field | Value | |
|---|---|---|
| `run` | text |  |

```sh
plumbline evidence repeat $REPORT.2   # refused
```

## Results of one report

Each result in what a tool said, the failed ones first.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_results` |
| Command line | `plumbline evidence results` |
| API | `POST /api/v1/ORGANIZATION/evidence.results` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text | As in the list of a repository's evidence. |
| `from` | number | Optional. How many results to pass over. |

It answers:

| Field | Value | |
|---|---|---|
| `report` | {id, repo, commit, tree, tool, version, source, inputs, report, files, results, failed, undecided, by, at, seq, origin, kept_for} |  |
| `results` | list of {id, check, kind, ended, strength, current, reported} | Failed ones first. |
| `next` | number | Optional. |

```sh
plumbline evidence results $REPORT
```

## Review claim

Says that you examined this version and whether the claim holds. It counts as reviewed evidence, and not as more than that.

| Through | Call |
|---|---|
| MCP | `evidence_review_claim` |
| Command line | `plumbline evidence review-claim` |
| API | `POST /api/v1/ORGANIZATION/evidence.review_claim` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text |  |
| `claim` | text |  |
| `holds` | yes or no | False if you found that it does not hold. |
| `why` | text | What you looked at, and how. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `id` | text |  |
| `tree` | text |  |
| `commit` | text |  |
| `holds` | yes or no | False when they found that it does not hold. |
| `said` | {by, at, why, origin} |  |
| `of` | text | The claim's words they looked at, as a hash. |

```sh
plumbline evidence review-claim pull:$PULL $CLAIM --holds --why "I ordered two teas and paid 22."
```

## Change evidence settings

Sets whose reports count, what has to be accepted by a reviewer, and how long evidence is kept. Every version stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.

| Through | Call |
|---|---|
| MCP | `evidence_set_policy` |
| Command line | `plumbline evidence set-policy` |
| API | `POST /api/v1/ORGANIZATION/evidence.set_policy` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `settings` | {trusted, retries_count, matches_accepted, warnings_accepted, tries_without, keep_days} |  |
| `reason` | text | Why, for whoever it stops. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `version` | number | 0 when nobody has set anything. |
| `trusted` | list of {member, tool} | Optional. Reports from these count, and stay labelled as reported. |
| `retries_count` | yes or no | Optional. A pass within the retry limit counts. |
| `matches_accepted` | yes or no | Optional. Evidence that a branch requires only counts once its match to the claim is accepted. |
| `warnings_accepted` | yes or no | Optional. Someone who did not make the change has to accept each weakened check before it merges. |
| `tries_without` | yes or no | Optional. The tests that an agent's claims rest on are tried without its change by themselves, once for each version on which nothing happens for two minutes. |
| `keep_days` | number | Optional. How long evidence that justified no merge is kept. For good, if left out. |
| `set_by` | {member, client, run} |  |
| `set_at` | number |  |

```sh
plumbline evidence set-policy shop "{\"trusted\": [{\"member\": \"$ADA\"}], \"retries_count\": true, \"matches_accepted\": true, \"warnings_accepted\": true}" "So that nobody has to read a passing test"   # refused
```

## Stop asking for stronger evidence

Takes back that stronger evidence is asked for. For whoever asked, or someone who manages the repository. An agent that works on it already goes on until its run is stopped.

| Through | Call |
|---|---|
| MCP | `evidence_stop_asking` |
| Command line | `plumbline evidence stop-asking` |
| API | `POST /api/v1/ORGANIZATION/evidence.stop_asking` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `disputed` | {by, at, why, origin} | Optional. The author disagrees with it. It still counts. |
| `withdrawn` | {by, at, why, origin} | Optional. It no longer counts. |
| `wanted` | {at_least, by, at, why, origin, assignee, on, run, not_started} | Optional. |

```sh
plumbline evidence stop-asking shop $CLAIM
```

## Send evidence

Sends in what a tool printed about one version of the code. It is shown as reported, and only counts if the repository accepts reports from you.

| Through | Call |
|---|---|
| MCP | `evidence_submit` |
| Command line | `plumbline evidence submit` |
| API | `POST /api/v1/ORGANIZATION/evidence.submit` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | The commit it was made from, as a full identifier, a branch or a tag. |
| `format` | lcov\|cobertura\|lean\|tlc\|kani\|junit\|cargo_test\|go_test\|go_cover\|mutation\|sarif\|go_bench\|pytest_benchmark\|hyperfine\|axe\|evidence |  |
| `files` | list of text | Files you uploaded: the output first, then what goes with it, such as recordings. |
| `from` | text | Optional. Where it was made, such as the name of a service. |
| `link` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text |  |
| `commit` | text |  |
| `tree` | text | The exact contents of all files in that commit. |
| `tool` | text |  |
| `version` | text | Optional. |
| `source` | {run}\|{reported} |  |
| `inputs` | {paths, hash} | Optional. |
| `report` | text | The hash of the report in the file store. |
| `files` | list of text | Files that belong to it: the output itself first, then recordings and pictures. |
| `results` | number |  |
| `failed` | number |  |
| `undecided` | number | Neither passed nor failed. |
| `by` | {member, client, run} | The member it was made or sent in by. For a run, whoever it ran for. |
| `at` | number |  |
| `seq` | number | Orders results of one check on the same contents. |
| `origin` | {hash, untrusted} |  |
| `kept_for` | text | Optional. It justified a merge, and so is kept as long as the repository exists. |

```sh
SEEN=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence submit shop $NEXT evidence $STEPS --only id)
REPORT=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence submit shop $NEXT junit $FILE --from "Ada's machine" --only id)
```

## Take back that it fits

Takes back that a check matches a claim, whoever accepted it. The check stays linked, and someone can compare the two again.

| Through | Call |
|---|---|
| MCP | `evidence_take_back_match` |
| Command line | `plumbline evidence take-back-match` |
| API | `POST /api/v1/ORGANIZATION/evidence.take_back_match` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text | The tool and what it calls the check, such as `Kani/proofs::a_cap_holds`. |
| `reading` | text | What the check states, in plain language. |
| `model` | yes or no | It is about a model, and not about the code itself. |
| `tied_by` | list of text | Optional. Checks that run the code against the model. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `origin` | {hash, untrusted} |  |
| `accepted` | {by, at, on, of} | Optional. |

```sh
plumbline evidence take-back-match shop $CLAIM "$CHECK"
```

## Try the tests without the change

Runs the tests that a pull request brings along, and those that its claims rest on, once more, on the code as it was before. A test that passes there too does not show that the change did anything. The answer comes with `evidence.view`, as `without` beside each check.

| Through | Call |
|---|---|
| MCP | `evidence_try_without` |
| Command line | `plumbline evidence try-without` |
| API | `POST /api/v1/ORGANIZATION/evidence.try_without` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | The pull request, such as `pull:12`. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text | The change, such as `pull:12`. |
| `tree` | text | The contents of the version whose tests were tried. |
| `run` | text |  |
| `step` | text |  |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `state` | going\|done\|stopped |  |
| `mixed` | yes or no | Some of its tests are in the same files as the code, and so were not there to try. |
| `reports` | list of text | What the step said, in the file store. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline evidence try-without pull:$PULL   # refused
```

## Unlink check from claim

Says that a check is not evidence for a claim after all. The check and its results stay.

| Through | Call |
|---|---|
| MCP | `evidence_unlink` |
| Command line | `plumbline evidence unlink` |
| API | `POST /api/v1/ORGANIZATION/evidence.unlink` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `check` | text |  |

```sh
plumbline evidence unlink shop $CLAIM "$CHECK"
```

## Evidence

What a change claims and what shows that it holds: warnings, claims with their evidence, before and after, the code most worth reading, and what else it may affect.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `evidence_view` |
| Command line | `plumbline evidence view` |
| API | `POST /api/v1/ORGANIZATION/evidence.view` |

It takes:

| Field | Value | |
|---|---|---|
| `on` | text | A pull request such as `pull:12`, `repo:NAME` for what is on its main branch, or `compare:REPOSITORY:BASE...HEAD` for any two versions. |

It answers:

| Field | Value | |
|---|---|---|
| `change` | {subject, repo, base, head, target, together, stage, producers, open} |  |
| `summary` | text | One sentence about all of it, worked out from the evidence. |
| `position` | {summary, claims, claims_not_shown, failing, supported, not_reviewed, asserted, disputed, idle, weakened, good} | The same in numbers, and in fewer words. |
| `warnings` | list of {id, kind, path, line, about, before, after, accepted} |  |
| `claims` | list of {claim, state, standing, support, reviews, not_shown, idle, trying} |  |
| `claims_not_shown` | number | Claims of tickets that you cannot see. They count all the same. |
| `scenes` | list of {name, kind, before, after} |  |
| `no_scenes` | {by, at, why, origin} | Optional. Why there is no recording from before and after, if someone who worked on it said so. |
| `measurements` | list of {evidence, check, name, unit, more_is_better, before, after, difference, percent, samples, base} |  |
| `critical` | {shown, lines_not_shown, files_not_shown, others, hidden} |  |
| `impact` | {effects, obstacles, revert, affected} |  |
| `asked` | list of {rule, paths, kinds, at_least, before_and_after, met, missing, only_match} | What the branch's rules ask of the evidence. |
| `tests` | list of {evidence, check, name, path, line, ended, new, without, claims} | Optional. Tests that the change adds or alters, and that ran on this version, whether or not anyone linked them to a claim. Those that failed come first, and at most 100. |
| `trying` | yes or no | Optional. Tests of this version are being tried on the code from before the change. |
| `other` | list of {id, check, kind, ended, strength, current, reported} | Failed ones first, and at most 300. |
| `other_count` | number |  |
| `files` | number |  |
| `added` | number |  |
| `removed` | number |  |

```sh
plumbline evidence view pull:$PULL
```

## Withdraw claim

Stops counting a claim, with a reason that stays on record. For whoever it came from, or someone who manages the repository.

| Through | Call |
|---|---|
| MCP | `evidence_withdraw_claim` |
| Command line | `plumbline evidence withdraw-claim` |
| API | `POST /api/v1/ORGANIZATION/evidence.withdraw_claim` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `why` | text |  |
| `undo` | yes or no | Optional. Takes it back. |

It answers:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `disputed` | {by, at, why, origin} | Optional. The author disagrees with it. It still counts. |
| `withdrawn` | {by, at, why, origin} | Optional. It no longer counts. |
| `wanted` | {at_least, by, at, why, origin, assignee, on, run, not_started} | Optional. |

```sh
PLUMBLINE_TOKEN=$SECRET plumbline evidence withdraw-claim shop $CLAIM "It is clear from the number."
```
