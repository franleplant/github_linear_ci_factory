<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: workflows

Everything that can be done with workflows. [The guide](../guide/workflows.md) explains how it fits together.

## Accept workflow

Accepts a change to a workflow that waits, and until then the earlier version runs. Where nothing waits, it accepts the version in force as it stands: the agents and people who made it no longer limit it, and what you may do at this moment does.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `workflows_accept` |
| Command line | `plumbline workflows accept` |
| API | `POST /api/v1/ORGANIZATION/workflows.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number | Exactly the version you looked at. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows accept $PUBLISH $VERSION   # refused, so do it on its page
```

## Allow publishing

Lets one workflow put what it reads in a restricted place where people can see it who cannot read that place, or stops letting it. For whoever manages the restricted place.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `workflows_allow_publishing` |
| Command line | `plumbline workflows allow-publishing` |
| API | `POST /api/v1/ORGANIZATION/workflows.allow_publishing` |

It takes:

| Field | Value | |
|---|---|---|
| `from` | text | The restricted place it reads, such as `repo:web` or `team:core`. |
| `workflow` | text |  |
| `to` | text | The place it may publish to. Write `outside` for services outside Plumbline. |
| `allowed` | yes or no | Optional. Leave it out to allow it, and give false to stop allowing it. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {workflow, workflow_name, to, to_name, by, at} | The workflows that may publish what they read here, and where. |

```sh
plumbline workflows allow-publishing team:core $FLOW outside --allowed=false
plumbline workflows allow-publishing team:core $FLOW outside
```

## Check a workflow

Finds the mistakes in a workflow's text without saving it, and says in words what it could do.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_check` |
| Command line | `plumbline workflows check` |
| API | `POST /api/v1/ORGANIZATION/workflows.check` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `text` | text | The workflow in TOML. |

It answers:

| Field | Value | |
|---|---|---|
| `problems` | list of {line, step, field, message} |  |
| `definition` | {name, about, help, on, when, inputs, subject, limits, may, environments, steps, outputs} | Optional. The same workflow as data, if the text could be read. |
| `abilities` | list of text | What it could do if it were turned on. |
| `notes` | list of text | What it does not do, where whoever wrote it could think that it does. Nothing is wrong. |
| `lacks` | list of {step, place, level} | Optional. Where its actions would be refused, because the workflow does not say that it may do that. |

```sh
plumbline workflows check org - < greet.toml
plumbline workflows check team:core - < follow-up.toml
plumbline workflows check team:core - < refund.toml
```

## Convert workflows

Writes what a repository runs on GitHub Actions and CircleCI as workflows, and lists each part that needs a person, with the reason and what to do. Nothing is saved: put the text you want in .forge/workflows with `code.edit`, or save it with `workflows.save`.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_convert` |
| Command line | `plumbline workflows convert` |
| API | `POST /api/v1/ORGANIZATION/workflows.convert` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text | Optional. The version to read. The newest of the default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `commit` | text | Optional. The version they were read from. None while the repository is empty. |
| `files` | list of {path, workflows, problem} |  |

```sh
plumbline workflows convert $APP
plumbline workflows convert $APP --only files.0.workflows.0.text > .forge/workflows/test.toml
```

## Decline change

Turns down a change to a workflow that waits. The version in force stays, and the text of the change can still be read among the versions.

| Through | Call |
|---|---|
| MCP | `workflows_decline` |
| Command line | `plumbline workflows decline` |
| API | `POST /api/v1/ORGANIZATION/workflows.decline` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number | Exactly the version you looked at. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows decline $FLOW 3
```

## Workflow

One workflow: its text, the same as data, what it may do, and what it may do in words.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_get` |
| Command line | `plumbline workflows get` |
| API | `POST /api/v1/ORGANIZATION/workflows.get` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number | Optional. The current one if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `workflow` | {id, place, owner, name, about, status, version, latest, reviewed, waits, path, of_agent, listens, everywhere, uses, shared, held, paused_by, repairs, missed, created_at, created_by} |  |
| `version` | {workflow, number, place, text, definition, by, at} |  |
| `abilities` | list of text |  |
| `notes` | list of text | What it does not do, where whoever wrote it could think that it does. |
| `authors` | {agents, held_back, beyond_you} | Who made it what it is, and what it cannot do because of them. |
| `next_at` | number | Optional. When its next schedule is due, if it has one and is on. |
| `at` | number | Give this back when saving, to not undo what someone else changed meanwhile. |

```sh
plumbline workflows get $FLOW --version 1
```

## What it considered

The events a workflow looked at, newest first, with the run each started or the reason it did not.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_history` |
| Command line | `plumbline workflows history` |
| API | `POST /api/v1/ORGANIZATION/workflows.history` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `missed` | yes or no | Optional. Only events missed while it was paused and not replayed yet, oldest first. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, workflow, place, seq, at, event, outcome, from, replayed} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
MISSED=$(plumbline workflows history $FLOW --missed --only items.0.id)
plumbline workflows history $FLOW
```

## Workflows in code

The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_in_code` |
| Command line | `plumbline workflows in-code` |
| API | `POST /api/v1/ORGANIZATION/workflows.in_code` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text | Optional. Also what this branch says differently. |

It answers:

| Field | Value | |
|---|---|---|
| `files` | list of {repo, path, workflow, problem, waits} |  |
| `on_branch` | list of {repo, branch, path, workflow, version, widens, by} |  |

```sh
VERSION=$(plumbline workflows in-code $WEB --only files.0.waits.version)
PUBLISH=$(plumbline workflows in-code $WEB --only files.0.workflow)
plumbline workflows in-code $WEB
```

## How workflows are written

Everything that the text of a workflow can have, with what each part is for, as a JSON schema. The text is TOML.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_language` |
| Command line | `plumbline workflows language` |
| API | `POST /api/v1/ORGANIZATION/workflows.language` |

It answers:

| Field | Value | |
|---|---|---|
| `schema` | JSON |  |

```sh
plumbline workflows language
```

## Workflows

The workflows of a team, a repository or the organization, by name. All that you can see, if you name no place.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_list` |
| Command line | `plumbline workflows list` |
| API | `POST /api/v1/ORGANIZATION/workflows.list` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Optional. |
| `owner` | text | Optional. Only those that this member is accountable for, wherever they are. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, place, owner, name, about, status, version, latest, reviewed, waits, path, of_agent, listens, everywhere, uses, shared, held, paused_by, repairs, missed, created_at, created_by} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows list --place team:core
FLOW=$(plumbline workflows list --only items.0.id)
```

## Past events for a test

What happened lately that a workflow listens for, newest first, to test it with.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_past` |
| Command line | `plumbline workflows past` |
| API | `POST /api/v1/ORGANIZATION/workflows.past` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `text` | text | Optional. A text that is not saved. The version in force if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {position, event} |  |

```sh
plumbline workflows past $FLOW
```

## Pause workflow

Stops a workflow from starting runs. Runs already started go on. Events it misses are kept, and can be replayed.

| Through | Call |
|---|---|
| MCP | `workflows_pause` |
| Command line | `plumbline workflows pause` |
| API | `POST /api/v1/ORGANIZATION/workflows.pause` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows pause $FLOW
```

## What fails now

Steps of workflows that failed when they last ran, each with since when and in how many runs. Whoever is accountable for a workflow is told once when a problem begins, and not again for each run.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_problems` |
| Command line | `plumbline workflows problems` |
| API | `POST /api/v1/ORGANIZATION/workflows.problems` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text | Optional. |
| `place` | text | Optional. Of every place you can see, if you name neither this nor a workflow. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {workflow, step, on, place, first_at, first_run, last_at, last_run, times} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows problems --place team:core
```

## What it can prove

What to enter at another service, such as a cloud, so that it lets a workflow in without a stored key: who vouches for it, and by which exact subject the service recognises it in each case. Let in only the cases that need it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_proofs` |
| Command line | `plumbline workflows proofs` |
| API | `POST /api/v1/ORGANIZATION/workflows.proofs` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `branch` | text | Optional. A branch of its repository to name in the answer. The default branch, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `issuer` | text | Optional. The address of the issuer, called provider by some. The service has to reach it. Absent where this Plumbline cannot vouch for anything. |
| `minutes` | number | For how many minutes each proof can be used. |
| `services` | list of text | The services that the workflow names. Each checks that a proof is for it, as its audience. |
| `cases` | list of {for, name, subject} |  |

```sh
plumbline workflows proofs $PUBLISH
plumbline workflows proofs $PUBLISH --only issuer
```

## Propose checks

Looks at the files of a repository and proposes a workflow that tests it. Nothing is saved: to accept it, save the text with `on` set.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_propose` |
| Command line | `plumbline workflows propose` |
| API | `POST /api/v1/ORGANIZATION/workflows.propose` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `text` | text | Optional. The workflow, ready to be saved. Absent if nothing in the repository says how to test it. |
| `parts` | list of {step, from, image, commands, reach} | What it does, and which file each part comes from. |
| `without` | list of text | Folders that look like they need a check, but that say nothing about how to test them. |
| `commit` | text | Optional. The version it was made for. Absent while the repository is empty. |
| `already` | number | How many workflows the repository already has. |

```sh
plumbline workflows propose $REPO
```

## Allowed publishing

The workflows that may put what they read in a place where people can see it who cannot read that place.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_publishing` |
| Command line | `plumbline workflows publishing` |
| API | `POST /api/v1/ORGANIZATION/workflows.publishing` |

It takes:

| Field | Value | |
|---|---|---|
| `from` | text | The place they read, such as `repo:web` or `team:core`. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {workflow, workflow_name, to, to_name, by, at} | The workflows that may publish what they read here, and where. |

```sh
plumbline workflows publishing team:core
```

## Receive a web request

For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account.

| Through | Call |
|---|---|
| MCP | `workflows_receive` |
| Command line | `plumbline workflows receive` |
| API | `POST /api/v1/ORGANIZATION/workflows.receive` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `name` | text | The name of the request in the workflow. |
| `body` | text | The request's body, exactly as it was signed. At most 64 KB. |
| `signature` | text | HMAC-SHA256 of the body with the shared secret, in hexadecimal, with or without `sha256=`. |

It answers:

| Field | Value | |
|---|---|---|
| `received` | yes or no | Whether a run started, or why not, is for those who can see the workflow. |

```sh
plumbline workflows receive $HOOK deployed '{"version": "1.4"}' $SIGNATURE
```

## Remove workflow

Removes a workflow and stops its runs. The record of its runs is kept.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `workflows_remove` |
| Command line | `plumbline workflows remove` |
| API | `POST /api/v1/ORGANIZATION/workflows.remove` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

```sh
plumbline workflows remove $FLOW
```

## Replay event

Starts a workflow on purpose from an event it considered before, such as one it missed while paused.

| Through | Call |
|---|---|
| MCP | `workflows_replay` |
| Command line | `plumbline workflows replay` |
| API | `POST /api/v1/ORGANIZATION/workflows.replay` |

It takes:

| Field | Value | |
|---|---|---|
| `considered` | text | The identifier from the workflow's history. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline workflows replay $MISSED
```

## Ask for a second person

Decides whether changes to a workflow that is on wait until someone other than their author accepts them. For workflows that are not kept in a repository, where pull requests do this.

| Through | Call |
|---|---|
| MCP | `workflows_review` |
| Command line | `plumbline workflows review` |
| API | `POST /api/v1/ORGANIZATION/workflows.review` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `needed` | yes or no |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows review $FLOW false
plumbline workflows review $FLOW true
```

## Change a workflow as data

Gives the text of a workflow that was changed as data, such as on the canvas. Only what changed is written again, so comments and order stay. Saves nothing.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_rewrite` |
| Command line | `plumbline workflows rewrite` |
| API | `POST /api/v1/ORGANIZATION/workflows.rewrite` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `text` | text | The text as it was. Empty for a new workflow. |
| `definition` | {name, about, help, on, when, inputs, subject, limits, may, environments, steps, outputs} | What the workflow should be. |

It answers:

| Field | Value | |
|---|---|---|
| `text` | text |  |

```sh
plumbline workflows rewrite team:core - --definition '{"name": "Tell everyone", "on": [{"by_hand": true}], "steps": [{"id": "tell", "act": {"op": "tickets.create", "input": {"team": "core", "title": "Look here"}}}]}' < note.toml
```

## Save workflow

Creates a workflow, or saves a new version of one. A new one does nothing until it is turned on.

| Through | Call |
|---|---|
| MCP | `workflows_save` |
| Command line | `plumbline workflows save` |
| API | `POST /api/v1/ORGANIZATION/workflows.save` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text | Optional. Leave out to create one. |
| `place` | text | Optional. Where to create it, such as `team:core`. It cannot be moved later. |
| `text` | text | The workflow in TOML. `workflows.check` says what is wrong with it, if anything. |
| `on` | yes or no | Optional. Also turns a new one on, which takes manage access. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
HOOK=$(plumbline workflows save --place team:core - --only id < deployed.toml)
plumbline workflows save --place org - --only id < greet.toml
plumbline workflows save --workflow $FLOW - < follow-up-2.toml
```

## Start

Starts a workflow by hand with values for its inputs, if the workflow allows that.

| Through | Call |
|---|---|
| MCP | `workflows_start` |
| Command line | `plumbline workflows start` |
| API | `POST /api/v1/ORGANIZATION/workflows.start` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `inputs` | JSON | Optional. |
| `contents` | {repo, commit} | Optional. The exact version it is about. For the workflow of a repository, the newest of the default branch if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
RUN=$(plumbline workflows start $FLOW --inputs '{"what": "the new checkout"}' --only id)
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$FIRST\"}"
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$SECOND\"}"
```

## Take over

Makes you accountable for a workflow. From then on it can do no more than you can, and runs go on that waited because its owner had left.

| Through | Call |
|---|---|
| MCP | `workflows_take_over` |
| Command line | `plumbline workflows take-over` |
| API | `POST /api/v1/ORGANIZATION/workflows.take_over` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows take-over $FLOW
```

## Take over all

Makes you accountable for every workflow of someone, such as after they left. Those that you may not take over stay as they are, each with the reason.

| Through | Call |
|---|---|
| MCP | `workflows_take_over_all` |
| Command line | `plumbline workflows take-over-all` |
| API | `POST /api/v1/ORGANIZATION/workflows.take_over_all` |

It takes:

| Field | Value | |
|---|---|---|
| `owner` | text | The member who is accountable for them now, or was when they left. |

It answers:

| Field | Value | |
|---|---|---|
| `taken` | list of {id, place, owner, name, about, status, version, latest, reviewed, waits, path, of_agent, listens, everywhere, uses, shared, held, paused_by, repairs, missed, created_at, created_by} |  |
| `left` | list of {workflow, name, why} |  |

```sh
plumbline workflows take-over-all $GRACE
```

## Tests of a workflow

The tests of a workflow, newest first. They are not among its runs.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_tests` |
| Command line | `plumbline workflows tests` |
| API | `POST /api/v1/ORGANIZATION/workflows.tests` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, cases, deploys, behind, trial, workflow, version, place, name, state, note, cause, about, ahead, contents, inputs, output, partly, depth, asked_by, answers, audience, within, under, untrusted, began_untrusted, edited, rehearsal, started, pause, stands, created_at, created_seq, started_at, ended_at, worked, waited, since, limits, draws, cleanup_aside, has_agent, alarm} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows tests $FLOW
```

## Test workflow

Shows what a workflow would do for a past or a made-up event, without doing it. Each step only says what it would do and cost, unless you let it act or give it a result.

| Through | Call |
|---|---|
| MCP | `workflows_try` |
| Command line | `plumbline workflows try` |
| API | `POST /api/v1/ORGANIZATION/workflows.try` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `text` | text | Optional. A text that is not saved. The version in force if left out. |
| `event` | {considered}\|{past}\|{sample} | Optional. Something that happened. Started by hand if left out. |
| `inputs` | JSON | Optional. |
| `contents` | {repo, commit} | Optional. The exact version of a repository it is about, if the event does not say. |
| `steps` | JSON | Optional. Steps that do more than say what they would do, by their `id`. Letting one act needs manage access, and it acts as you. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `cases` | list of {step, test, seed} | Optional. Failures of earlier runs that this one has to try again. |
| `deploys` | {deployment, target, phase, percent, from, at} | Optional. The part of a deployment that it carries out, if it was started for one. |
| `behind` | {door, kind, at} | Optional. For a run that keeps a preview or a terminal open. |
| `trial` | {by, changed, would_not, conditions, steps} | Optional. For a test, which shows what the workflow would do. |
| `workflow` | text |  |
| `version` | number |  |
| `place` | text |  |
| `name` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `note` | text | In words, why it is where it is: what it waits for, or how it ended. |
| `cause` | {by, event, author, run, repeats, replays} |  |
| `about` | text | Runs about the same subject take turns. |
| `ahead` | text | Optional. The earlier run that has to end before this one starts. |
| `contents` | {repo, commit} | Optional. The contents its checks speak about. |
| `inputs` | JSON |  |
| `output` | JSON | Optional. What it gives back to a run that started it. |
| `partly` | yes or no | Optional. It succeeded, but an agent in it said that it did only a part of its work, or could not do it at all and the run went on without. |
| `depth` | number | How many runs led to this one. |
| `asked_by` | text | Optional. Whoever started it by hand. The run can do nothing they could not, unless the workflow lends its access. |
| `answers` | {member}\|{team} | Optional. Who answered for its workflow when it started, or for the agent outside Plumbline that asked for it. It stays so when someone takes over, so a run always leads back to the same (G17). |
| `audience` | text | Optional. Where its result will be read, if it sees only what everyone there may see. |
| `within` | {at, item, helps, caps, when_untrusted} | Optional. It is help for another run, and stays within what that could do. |
| `under` | list of list | Optional. The workflows behind the run that started this one, each with its version. Whatever limits those because of who made them limits this too. |
| `untrusted` | yes or no | It has executed or read untrusted content. |
| `began_untrusted` | yes or no | Optional. It was so from its beginning, by what started it or the version it is about. Doing all of it again begins the same way, and not with what its own steps read later. |
| `edited` | yes or no | Optional. Its version is one that only a branch has, and not the one in force. |
| `rehearsal` | yes or no | Optional. It only shows what would happen: no other workflow starts because of it. |
| `started` | yes or no | Any step was started, so stopping it cleans up. |
| `pause` | {cause, by, at, also, until, still_since, was_cancelling, steering, short, told, machine_until} | Optional. |
| `stands` | {short, since, until} | Optional. It runs, but the program of an agent in it waits on its machine for more of what it used up. |
| `created_at` | number |  |
| `created_seq` | number |  |
| `started_at` | number | Optional. |
| `ended_at` | number | Optional. |
| `worked` | number | Milliseconds spent running, up to `since`. Waiting and pauses do not count. |
| `waited` | number | Optional. Milliseconds that its steps were ready and waited for a machine. |
| `since` | number | Optional. |
| `limits` | {minutes, dollars, at_once, per_hour, overlap, paused_hours} |  |
| `draws` | list of text | The budgets it draws on, its own first. |
| `cleanup_aside` | number | Set aside for cleanup and not used yet, in millionths of a dollar. |
| `has_agent` | yes or no | Has a step run by an agent, so an emergency stop covers it. |
| `alarm` | number | Optional. When it next looks at its own time limits. |

```sh
plumbline workflows try $FLOW --inputs '{"what": "the new checkout"}'
```

## Turn on

Lets a workflow start runs. Whoever first turns it on becomes accountable for it.

| Through | Call |
|---|---|
| MCP | `workflows_turn_on` |
| Command line | `plumbline workflows turn-on` |
| API | `POST /api/v1/ORGANIZATION/workflows.turn_on` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team, repository or organization it belongs to. |
| `owner` | text | Accountable for what it does. It can never do more than they can. |
| `name` | text |  |
| `about` | text |  |
| `status` | on\|draft\|paused\|removed |  |
| `version` | number | The version that runs. Versions count from 1. |
| `latest` | number | Optional. The number of the newest version. One that waits to be accepted does not run yet. |
| `reviewed` | yes or no | Optional. A change to it waits until someone else accepts it. |
| `waits` | {version, widens, beyond, outside, accepted, by} | Optional. The version that waits, if it is not kept in a repository. |
| `path` | text | Optional. The file in its repository that says what it is, if it is kept there. |
| `of_agent` | text | Optional. The agent whose own work it is, given to it directly and not by a workflow that someone wrote. Plumbline keeps it in step with the agent, so nobody edits it. |
| `listens` | list of list | The event kinds it listens to, and where. |
| `everywhere` | list of list | Optional. The event kinds it also listens to inside of a place. |
| `uses` | list of text | Optional. The components that it uses, so that whoever changes one knows for whom. |
| `shared` | yes or no | Optional. Other workflows can run it, or use its step. |
| `held` | yes or no | Optional. It is paused because an agent is that added or changed it, and goes on with that agent. |
| `paused_by` | {member, client, run} | Optional. Whoever paused it by hand. Then it waits for someone to turn it on, whatever else held it. |
| `repairs` | yes or no | Optional. Someone can start it with a run that failed, for an agent to look at. |
| `missed` | number | Events that matched while it was paused. |
| `created_at` | number |  |
| `created_by` | {member, client, run} |  |

```sh
plumbline workflows turn-on $HOOK   # refused, so do it on its page
plumbline workflows turn-on $FLOW
plumbline workflows turn-on $GREET
```

## Versions

Every saved version of a workflow, oldest first. To restore one, save its text again.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_versions` |
| Command line | `plumbline workflows versions` |
| API | `POST /api/v1/ORGANIZATION/workflows.versions` |

It takes:

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {number, by, at} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline workflows versions $FLOW
```

## Why it did or did not start

For one event, given by its log position: which workflows considered it, and what stopped each that did not run.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `workflows_why` |
| Command line | `plumbline workflows why` |
| API | `POST /api/v1/ORGANIZATION/workflows.why` |

It takes:

| Field | Value | |
|---|---|---|
| `seq` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `considered` | list of {id, workflow, place, seq, at, event, outcome, from, replayed} |  |

```sh
plumbline workflows why 12
```
