<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: events

What Plumbline records as having happened. Workflows can start from any of these, clients can follow them, and web requests can carry them.

## access.given

A member or team was given a new access level to a place, higher or lower.

| Field | Value | |
|---|---|---|
| `to` | {member}\|{team} |  |
| `level` | none\|read\|write\|manage |  |


## access_review.answered

Someone confirmed access in a review, or ended it.

| Field | Value | |
|---|---|---|
| `review` | text |  |
| `thing` | text |  |
| `kept` | yes or no |  |


## access_review.over

A review of access is over.

| Field | Value | |
|---|---|---|
| `review` | text |  |
| `unanswered` | number |  |
| `lapsed` | number |  |


## access_review.started

A review of who and what has access started.

| Field | Value | |
|---|---|---|
| `review` | text |  |


## account.created

Someone signed up.


## account.deleted

Someone deleted their account.


## account.recovered

Someone got their account back, and every other way into it was closed.


## account.recovery_started

Someone who has only the email address asked for an account back.

| Field | Value | |
|---|---|---|
| `ready` | number |  |


## account.recovery_stopped

The person whose account it is stopped a recovery.


## account.signed_in

Someone signed in on a device, or confirmed that it is them.

| Field | Value | |
|---|---|---|
| `device` | text |  |


## account.signed_out

A device was signed out.

| Field | Value | |
|---|---|---|
| `device` | text |  |


## account.way_in_added

A passkey, password or email address was added to an account.

| Field | Value | |
|---|---|---|
| `what` | text |  |


## account.way_in_removed

A passkey, password or email address was removed from an account.

| Field | Value | |
|---|---|---|
| `what` | text |  |


## agent.abilities_changed

Someone changed what an agent is said to be able to do, which decides which tickets it gets.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## agent.access_answered

An agent has the access that it asked for, or a person refused it.

| Field | Value | |
|---|---|---|
| `ask` | text |  |
| `agent` | text |  |
| `given` | yes or no |  |


## agent.access_asked

An agent asked for access that its task needs.

| Field | Value | |
|---|---|---|
| `ask` | text |  |
| `agent` | text |  |
| `run` | text | Optional. |


## agent.at_limit

An agent used up what one task may cost or how long it may take, and waits for someone who gives it more or ends it.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `agent` | text |  |


## agent.begins_like

An agent was added that is like another one, and has the same skills.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `like` | text |  |


## agent.changed_by_agent

An agent added another one, or changed what it is. Whoever answers for it is told.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `by` | text |  |
| `new` | yes or no |  |


## agent.compared

Two versions of an agent or a workflow began to do the same past tasks, to compare them.

| Field | Value | |
|---|---|---|
| `comparison` | text |  |
| `agent` | text |  |
| `workflow` | text | Optional. |


## agent.draft_moved

A workflow or an agent that is being written from a description got further.

| Field | Value | |
|---|---|---|
| `draft` | text |  |


## agent.freedom_asked

An agent changed, so a person has to agree again that a policy holds for it.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `policy` | text |  |


## agent.freedom_given

A person let a policy hold for an agent again.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `policy` | text |  |


## agent.freedom_lost

A policy that lets work go on without a person stopped holding for an agent.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `policy` | text |  |


## agent.given_more

Someone gave an agent more for one task.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `agent` | text |  |


## agent.in_circles

An agent gets nowhere in a task, also after it was told, and whoever answers for it is asked what it should do. It does the same steps again and again, or no part of its plan gets done.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `agent` | text |  |


## agent.judged

A person said which version did a task better.

| Field | Value | |
|---|---|---|
| `comparison` | text |  |
| `agent` | text |  |
| `workflow` | text | Optional. |


## agent.let_go

A cause for which an agent was paused ended. It works again if that was the last one.

| Field | Value | |
|---|---|---|
| `agent` | text |  |


## agent.memory_changed

Something that an agent remembers was added, changed or removed.

| Field | Value | |
|---|---|---|
| `agent` | text |  |


## agent.out_of_circles

An agent that got nowhere goes on now, was told what to do, or ended.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `agent` | text |  |


## agent.paused

Someone paused an agent, or another cause for which it is paused was added.

| Field | Value | |
|---|---|---|
| `agent` | text |  |


## agent.saved

An agent was described, or its description was changed.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number |  |


## agent.sponsor_changed

Someone else became accountable for an agent.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `sponsor` | {member}\|{team} |  |
| `with_all_of` | text | Optional. |


## agent.steered

Someone told a working agent something, or changed what it may spend.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |


## agent.taken_over

A person took over an agent that an agent had added or changed.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `by` | text |  |


## agent.worked

An agent went a step further in a run.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |
| `entry` | number |  |


## agent_program.changed

Someone chose an agent program, another version of one, or removed one.

| Field | Value | |
|---|---|---|
| `program` | text |  |
| `version` | number |  |


## agents.handed_over

All agents of someone went to another person or a team, who answers for them now.

| Field | Value | |
|---|---|---|
| `from` | text |  |
| `to` | {member}\|{team} |  |
| `agents` | number |  |


## approval.agent_set

A person changed what one agent has to ask for before it does it.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `version` | number |  |


## approval.answered

A person approved or refused one action, or the request lapsed.

| Field | Value | |
|---|---|---|
| `approval` | text |  |
| `state` | refused\|waiting\|approved\|used\|lapsed |  |


## approval.asked

Something needs a person's approval before it is done.

| Field | Value | |
|---|---|---|
| `approval` | text |  |
| `operation` | text |  |
| `run` | text | Optional. |


## approval.new_agents_set

A person changed what a new agent has to ask for before it does it.

| Field | Value | |
|---|---|---|
| `version` | number |  |


## approval.policy_set

A person changed which actions need an approval.

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `version` | number |  |


## approval.used

An approved action was done. The approval does not count again.

| Field | Value | |
|---|---|---|
| `approval` | text |  |


## assistant.changed

Something changed about someone's own agent: it began or ended, handed on work, or was given a standing request.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## assistant.policy_changed

Someone changed whether people may have an agent of their own, or what one may spend.

| Field | Value | |
|---|---|---|
| `allowed` | yes or no |  |


## branch.deleted

A branch was deleted.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `from` | text |  |


## branch.moved

Commits were pushed or merged to a branch, or a branch was created.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `from` | text | Optional. Absent when the branch is new. |
| `to` | text |  |
| `rewritten` | yes or no | Commits that were on the branch no longer are. |
| `id` | text | The branch itself. Another one of the same name later has another id. |


## branch_rule.changed

A rule for branches was added, changed or removed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `rule` | text |  |
| `version` | number |  |
| `checks_removed` | list of text | Checks that were required before and are not any more. |


## branch_rule.would_refuse

A rule that only reports would have refused a change to a branch.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `rule` | text |  |
| `missing` | list of queue\|evidence\|{checks}\|{approvals}\|permission_to_push\|{no_merge_commit}\|{signature}\|history\|permission_to_delete\|{accepted_rules} |  |


## budget.low

Most of a budget is spent, or something did not fit in it any more.

| Field | Value | |
|---|---|---|
| `budget` | text |  |
| `used` | little\|most\|up |  |


## budget.set

Someone changed how much may be spent.

| Field | Value | |
|---|---|---|
| `budget` | text |  |


## budget.shared

Someone let work go on that waited for money, and may have said which goes first.

| Field | Value | |
|---|---|---|
| `budget` | text |  |


## channel.archived

A channel was archived, or opened again.

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `archived` | yes or no |  |


## channel.changed

A channel's name, topic, purpose or settings changed.

| Field | Value | |
|---|---|---|
| `channel` | text |  |


## channel.connected

A channel of another organization was connected, or something about it changed.

| Field | Value | |
|---|---|---|
| `share` | text |  |


## channel.created

A channel or direct conversation was created.

| Field | Value | |
|---|---|---|
| `channel` | text |  |


## channel.joined

Someone joined a channel or was added to it.

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `member` | text |  |


## channel.left

Someone left a channel or was removed from it.

| Field | Value | |
|---|---|---|
| `channel` | text |  |
| `member` | text |  |


## channel.shared

A channel was offered to another organization, or how it is shared changed.

| Field | Value | |
|---|---|---|
| `share` | text |  |
| `channel` | text |  |


## chat.draft

A draft or scheduled message of yours changed. Only you see this.

| Field | Value | |
|---|---|---|
| `conversation` | text |  |


## chat.order

You changed how your channels are arranged. Only you see this.


## chat.read

You read a conversation, or changed whether you follow it. Only you see this.

| Field | Value | |
|---|---|---|
| `conversation` | text |  |


## chat.retention

How long messages are kept changed.

| Field | Value | |
|---|---|---|
| `channel` | text | Optional. |


## check.finished

A check gave a result about an exact version.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text |  |
| `name` | text |  |
| `passed` | yes or no |  |
| `run` | text | Optional. |


## check.received

Another service reported how its check goes on an exact version. It does not say that a check that ran here passed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `commit` | text |  |
| `name` | text |  |
| `by` | text |  |
| `passed` | yes or no | Optional. |


## check.reported

A check passed or failed on an exact version of the code.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `check` | text |  |
| `tree` | text |  |
| `passed` | yes or no |  |


## claim.added

A claim was added to a repository or a pull request.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `on` | text | Optional. |


## claim.disputed

The author of a change disputes a claim, or no longer does.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `disputed` | yes or no |  |


## claim.edited

The words of a claim, or where it applies, changed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |


## claim.evidence_settled

Stronger evidence that someone asked for is there, or is not asked for any more.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `on` | text | Optional. |
| `supplied` | yes or no |  |


## claim.evidence_wanted

Someone asked for stronger evidence for a claim.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `at_least` | asserted\|reviewed\|demonstrated\|tested\|checked_within_limits\|proved |  |
| `assignee` | text | Optional. |
| `on` | text | Optional. |


## claim.match_accepted

A reviewer accepted that a check matches a claim.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |


## claim.match_proposed

Someone says that a check is evidence for a claim.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |


## claim.match_removed

A check is no longer linked to a claim.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |


## claim.match_taken_back

Someone took back that a check matches a claim.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |


## claim.not_shown

Someone who worked on a change said that nothing shows a claim there, or took that back. Without a claim, it is about the recording from before and after.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `claim` | text | Optional. |
| `taken_back` | yes or no |  |


## claim.report_accepted

Someone took a report against a claim as true.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `batch` | text |  |


## claim.reviewed

Someone examined whether a claim holds.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `holds` | yes or no |  |


## claim.standing_changed

How well a claim is supported on the main branch changed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `before` | {failing, strength, supported, matched} | Optional. |
| `after` | {failing, strength, supported, matched} |  |
| `weaker` | yes or no | It was supported and no longer is, or by something less strong. |


## claim.withdrawn

A claim no longer counts, or counts again.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `claim` | text |  |
| `withdrawn` | yes or no |  |


## conformance.not_allowed

Plumbline did something that one of its own models does not allow. That is a mistake in Plumbline.

| Field | Value | |
|---|---|---|
| `model` | text |  |
| `subject` | text |  |
| `step` | text | The name of the step in the model. |
| `seq` | number | The position in the log. |


## connection.changed

An outside service was connected, or its connection was changed.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## connection.key_refused

A connected service refused its new key, so agents go on with the one before.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## connection.received

A connected service said that something happened there.

| Field | Value | |
|---|---|---|
| `connection` | text |  |
| `kind` | text | What the service calls what happened, such as `issue.created`. |
| `body` | JSON | What it said, as it said it. |


## connection.removed

An outside service was disconnected.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## connection.stops_nothing

No work waits for a connected service any more: it is right again, or the agents go on without it.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## connection.stops_work

A connected service does not let agents in, or has not answered for a while, and their work waits for it.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## connection.used

An agent used a tool of a connected service.

| Field | Value | |
|---|---|---|
| `connection` | text |  |
| `tool` | text |  |
| `run` | text |  |
| `member` | text |  |


## correction.changed

A correction of an agent was proposed, kept, changed or retired.

| Field | Value | |
|---|---|---|
| `correction` | text |  |


## correction.heard

An agent was told a correction that a person agreed to for its team.

| Field | Value | |
|---|---|---|
| `correction` | text |  |


## customer.asked

Something that a customer asks for was recorded or edited.

| Field | Value | |
|---|---|---|
| `customer` | text |  |
| `request` | text |  |


## customer.news_drafted

What a customer asked for is done, and a message to them waits to be sent.

| Field | Value | |
|---|---|---|
| `customer` | text |  |
| `news` | text |  |
| `contact` | text |  |


## customer.news_ended

A message to a customer was sent, or will not be.

| Field | Value | |
|---|---|---|
| `customer` | text |  |
| `news` | text |  |
| `state` | sent\|draft\|dropped |  |


## customer.removed

A customer was removed, with everything they asked for.

| Field | Value | |
|---|---|---|
| `customer` | text |  |


## customer.request_removed

A request of a customer was removed.

| Field | Value | |
|---|---|---|
| `customer` | text |  |
| `request` | text |  |


## customer.saved

A customer was added or edited.

| Field | Value | |
|---|---|---|
| `customer` | text |  |


## customer.sender_changed

A person said whether a workflow may send messages to customers.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `allowed` | yes or no |  |


## cycle.ended

A cycle of a team ended, and its unfinished tickets went on to the next.

| Field | Value | |
|---|---|---|
| `cycle` | text |  |
| `rolled_over` | number |  |


## cycle.planned

The coming cycles of a team were laid out, or changed.

| Field | Value | |
|---|---|---|
| `team` | text |  |


## cycle.started

A cycle of a team began.

| Field | Value | |
|---|---|---|
| `cycle` | text |  |


## dashboard.removed

A page of numbers was removed.

| Field | Value | |
|---|---|---|
| `dashboard` | text |  |


## dashboard.saved

A page of numbers was made or changed.

| Field | Value | |
|---|---|---|
| `dashboard` | text |  |


## decision.answered

A decision was made by choosing an option.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `about` | list of text |  |
| `option` | number |  |
| `run` | text | Optional. |
| `step` | text | Optional. |
| `standing` | text | Optional. |


## decision.asked

A decision was asked for.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `about` | list of text |  |
| `ask` | list of text |  |
| `run` | text | Optional. |


## decision.expired

Nobody answered a decision in time, and what was announced for that case applies.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `about` | list of text |  |
| `option` | number | Optional. |
| `stop` | yes or no |  |
| `run` | text | Optional. |
| `step` | text | Optional. |


## decision.handed

A decision was handed to someone else to answer, or moved on to them because nobody took it.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `from` | text | Optional. |
| `to` | text |  |


## decision.heard

Whoever asked was told how a decision ended.

| Field | Value | |
|---|---|---|
| `decision` | text |  |


## decision.stand_in

Someone chose who answers what they are asked for a while, or ended that.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `to` | text | Optional. |


## decision.taken

Someone said that they will answer a decision, or gave it back.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `by` | text | Optional. |


## decision.withdrawn

A decision is no longer needed.

| Field | Value | |
|---|---|---|
| `decision` | text |  |
| `about` | list of text |  |
| `run` | text | Optional. |
| `step` | text | Optional. |


## deployment.moved

A deployment changed state, such as awaiting approval, live, or rolled back.

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `target` | text |  |
| `repo` | text |  |
| `commit` | text |  |
| `state` | in_progress\|paused\|live\|rolling_back\|rolled_back\|failed\|waiting\|approval\|replaced\|rejected\|withdrawn |  |


## deployment.went_on

Something about a deployment changed, but not its state, such as how much of it is out.

| Field | Value | |
|---|---|---|
| `deployment` | text |  |
| `target` | text |  |
| `parts` | number |  |


## direction.agreed

A person agreed to a change of direction, for what they may change.

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `project` | text |  |
| `rest` | yes or no |  |


## direction.altered

What a change of direction would do was edited.

| Field | Value | |
|---|---|---|
| `direction` | text |  |


## direction.carried_out

A change of direction reached a ticket, and those who work on it are told.

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `ticket` | text |  |
| `fate` | cancel\|keep\|rewrite\|aside\|back |  |
| `work` | go_on\|stop\|start_over |  |
| `holder` | text | Optional. |


## direction.dropped

A change of direction was dropped.

| Field | Value | |
|---|---|---|
| `direction` | text |  |


## direction.heard

An agent got to know what a change of direction means for the ticket it held.

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `ticket` | text |  |


## direction.proposed

Someone wants to change a goal, stop work on it, or take it up again. Nothing happens until a person agrees.

| Field | Value | |
|---|---|---|
| `direction` | text |  |
| `project` | text |  |


## document.archived

A document was put away, or brought back.

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `archived` | yes or no |  |


## document.changed

The text of a document changed. While someone types, this comes several times a minute.

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number |  |


## document.checked

A person said that a document is right as it is, or took that back.

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number |  |
| `right` | yes or no |  |


## document.comment_resolved

A comment on a document was settled, or opened again.

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `comment` | text |  |
| `resolved` | yes or no |  |


## document.commented

Someone commented on a document or replied to a comment.

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `comment` | text |  |


## document.created

A document was created.

| Field | Value | |
|---|---|---|
| `document` | text |  |


## document.renamed

A document has a new title.

| Field | Value | |
|---|---|---|
| `document` | text |  |


## emergency.lifted

An emergency stop was lifted. Runs it paused can be continued.

| Field | Value | |
|---|---|---|
| `place` | text |  |


## emergency.stopped

All agent activity in a place was stopped at once.

| Field | Value | |
|---|---|---|
| `place` | text |  |


## emoji.changed

One of the organization's own emoji was added or removed.

| Field | Value | |
|---|---|---|
| `emoji` | text |  |


## evidence.arrived

A tool's results came in for a version of the code.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `batch` | text |  |
| `commit` | text |  |
| `tool` | text |  |
| `reported` | yes or no |  |
| `failed` | number |  |


## evidence.critical_code_picked

A reader changed which code is shown as critical in a change.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `shown` | yes or no |  |


## evidence.policy_changed

What a repository asks of evidence changed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `version` | number |  |


## evidence.removed

Evidence that justified no merge was removed after the time set for it.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `batch` | text |  |


## evidence.tried_without

The tests of a pull request are tried on the code as it was before it, or that ended.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `state` | going\|done\|stopped |  |


## evidence.warning_accepted

Someone accepted that a change weakens a check.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `on` | text |  |
| `warning` | text |  |


## exchange.retold

Retelling what agents told each other began or ended.

| Field | Value | |
|---|---|---|
| `exchange` | text |  |


## export.announced

An export with private conversations was announced to everyone in the organization. It begins a day later.

| Field | Value | |
|---|---|---|
| `export` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no |  |


## export.began

An export began.

| Field | Value | |
|---|---|---|
| `export` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no |  |


## export.finished

An export is ready to be downloaded, or could not be made.

| Field | Value | |
|---|---|---|
| `export` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no |  |


## export.stopped

An export was stopped, or deleted before its time.

| Field | Value | |
|---|---|---|
| `export` | text |  |
| `of` | organization\|mine |  |
| `private` | yes or no |  |


## flag.changed

A person decided about a flag, or accepted a version after a problem.

| Field | Value | |
|---|---|---|
| `flag` | text |  |


## flag.raised

Something that agents did was flagged for a person to look at.

| Field | Value | |
|---|---|---|
| `flag` | text |  |
| `about` | insisted\|reached\|claimed\|weakened |  |


## flag.watching

A person changed what is flagged, or what a flag holds up.


## group.changed

A group that can be mentioned was changed or deleted.

| Field | Value | |
|---|---|---|
| `group` | text |  |


## hold.asked

It is time to say whether a legal hold is still needed. Only owners see this.

| Field | Value | |
|---|---|---|
| `hold` | text |  |


## hold.began

An owner began a legal hold. Only owners see this.

| Field | Value | |
|---|---|---|
| `hold` | text |  |


## hold.confirmed

An owner said that a legal hold is still needed. Only owners see this.

| Field | Value | |
|---|---|---|
| `hold` | text |  |


## hold.ended

An owner ended a legal hold. Only owners see this.

| Field | Value | |
|---|---|---|
| `hold` | text |  |


## import.moved

An import was started, is ready to look at, began to write, stopped, finished or failed.

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |


## inbox.changed

Something arrived in an inbox, came back, or was cleared.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## inbox.devices_changed

A browser that alerts someone was added or taken off.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `device` | text |  |


## inbox.follow_changed

Someone chose what they follow.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## inbox.saved_changed

Someone saved something for later, or took it off again.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## inbox.settings_changed

Someone chose what reaches them, and how.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## initiative.changed

A larger goal for projects was edited.

| Field | Value | |
|---|---|---|
| `initiative` | text |  |


## initiative.created

A larger goal for projects was created.

| Field | Value | |
|---|---|---|
| `initiative` | text |  |


## invitation.accepted

Someone accepted an invitation.

| Field | Value | |
|---|---|---|
| `invitation` | text |  |
| `member` | text |  |


## invitation.sent

Someone was invited to the organization.

| Field | Value | |
|---|---|---|
| `invitation` | text |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |


## invitation.withdrawn

An invitation was withdrawn.

| Field | Value | |
|---|---|---|
| `invitation` | text |  |


## labels.changed

The labels that a repository offers for tickets were changed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## machine.added

A machine was attached to run work.

| Field | Value | |
|---|---|---|
| `machine` | text |  |


## machine.removed

A machine was detached and gets no more work.

| Field | Value | |
|---|---|---|
| `machine` | text |  |


## member.added

Someone joined the organization, or an agent was created.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## member.changed

A member's name, description or picture changed.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## member.presence

Someone changed their status, working hours, or do not disturb.

| Field | Value | |
|---|---|---|
| `member` | text |  |


## member.removed

Someone left the organization or was removed from it.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `paused_agents` | number |  |


## member.role_changed

A member was given another role in the organization.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `from` | owner\|admin\|member\|guest\|outsider |  |
| `to` | owner\|admin\|member\|guest\|outsider |  |


## memory.accepted

A person said that a fact from outside can be relied on.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## memory.confirmed

Someone said that a saved fact still holds.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## memory.corrected

A saved fact was corrected.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## memory.restored

A retired fact holds again.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## memory.retired

A saved fact no longer holds.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## memory.saved

A lasting fact was saved.

| Field | Value | |
|---|---|---|
| `fact` | text |  |


## message.became

Something was made from a message, such as a ticket.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `object` | text |  |


## message.deleted

A message was deleted.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `moderated` | yes or no |  |


## message.discussion_shown

The discussion of an object is now followed in a channel.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `object` | text |  |


## message.edited

A message was edited, or a task it reports on moved on.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |


## message.expired

Messages reached the end of the time they are kept, and were removed.

| Field | Value | |
|---|---|---|
| `conversation` | text |  |
| `upto` | number |  |


## message.imported

An import brought a message from another service, or a change to it.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `import` | text |  |


## message.mentioned

A message mentioned members, by name or as part of a team, group or channel.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `members` | list of text |  |
| `by_name` | list of text |  |


## message.pinned

A message was pinned or unpinned.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `pinned` | yes or no |  |


## message.posted

A message, reply or comment was posted.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `n` | number |  |
| `by` | text |  |
| `automatic` | yes or no |  |


## message.reacted

Someone reacted to a message, or took a reaction back.

| Field | Value | |
|---|---|---|
| `message` | text |  |
| `conversation` | text |  |
| `emoji` | text |  |
| `added` | yes or no |  |


## moderation.blocked

Someone may only read at a place, or in the whole organization.

| Field | Value | |
|---|---|---|
| `place` | text |  |


## moderation.hidden

Content was hidden, or is shown again.

| Field | Value | |
|---|---|---|
| `on` | text |  |
| `hidden` | yes or no |  |


## moderation.limited

Only some may take part at a place for a while, or everyone may again.

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `until` | number | Optional. |


## moderation.locked

A conversation was locked, or opened again.

| Field | Value | |
|---|---|---|
| `on` | text |  |
| `locked` | yes or no |  |


## moderation.reported

Someone reported content.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `on` | text |  |


## moderation.settled

Someone looked at a report and closed it.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `acted` | yes or no |  |


## moderation.unblocked

Someone may take part again.

| Field | Value | |
|---|---|---|
| `place` | text |  |


## organization.access_review_changed

When access is reviewed changed, or what follows if nobody confirms it.

| Field | Value | |
|---|---|---|
| `every_days` | number |  |
| `ends` | yes or no |  |


## organization.changed

A setting of the whole organization changed.

| Field | Value | |
|---|---|---|
| `trusts_members` | yes or no |  |


## organization.closed

An owner deleted the organization. It can be restored until a set time.

| Field | Value | |
|---|---|---|
| `until` | number |  |


## organization.provisioning_changed

Whether the identity provider can add and remove members changed.

| Field | Value | |
|---|---|---|
| `on` | yes or no |  |


## organization.restored

An owner restored the organization.


## organization.single_sign_on_changed

How members sign in through the identity provider changed.

| Field | Value | |
|---|---|---|
| `on` | yes or no |  |
| `required` | yes or no |  |


## outgoing.changed

An address that is told what happens was added, changed or removed.

| Field | Value | |
|---|---|---|
| `address` | text |  |
| `removed` | yes or no | It no longer exists. |


## outgoing.stopped

Plumbline stopped sending to an address, because nothing had reached it for days or it asked to be left alone.

| Field | Value | |
|---|---|---|
| `address` | text |  |


## overlap.found

Two pieces of work in progress change the same code or seem to ask for the same thing. Those involved are told what they may know.

| Field | Value | |
|---|---|---|
| `overlap` | text |  |
| `side` | text |  |


## overlap.settled

Someone involved looked at an overlap and said how both go on. `waited` is the side that had to wait before that.

| Field | Value | |
|---|---|---|
| `overlap` | text |  |
| `how` | go_on\|link\|put_off\|one_first |  |
| `waited` | text | Optional. |


## policy.changed

What an organization or one of its places allows at most was changed.

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `version` | number |  |


## preview.changed

A preview of a change, a terminal in a step, or a workbench was started, opened or closed.

| Field | Value | |
|---|---|---|
| `door` | text |  |
| `kind` | preview\|terminal\|workbench |  |
| `about` | text |  |
| `state` | open\|closed\|starting\|stopping |  |


## preview.entered

Someone went into a preview, a terminal or a workbench.

| Field | Value | |
|---|---|---|
| `door` | text |  |


## program.connected

Someone let a program act for them.

| Field | Value | |
|---|---|---|
| `connection` | text |  |


## program.disconnected

A program can no longer act for someone.

| Field | Value | |
|---|---|---|
| `connection` | text |  |
| `why` | removed\|copied\|not_allowed |  |


## program_rules.changed

Which programs people may connect was changed.


## project.changed

A project was edited.

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `fields` | list of text |  |


## project.created

A project was created.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.ended

A project was done or cancelled.

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `state` | active\|paused\|done\|cancelled\|planned |  |


## project.in_time

A project that was going to be late can be done by its target again.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.late

A project cannot be done by its target any more, even if the coming weeks go well.

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `target` | text |  |


## project.look_due

The day has come to look again whether the goal of a project is reached.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.looks_again

Someone chose a day on which to look again whether the goal of a project is reached.

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `on` | text |  |


## project.not_first

A project is no longer put first.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.put_first

A project was put first: agents take its tickets before others.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.target_kept

Someone said that a project keeps its target, though it will be late.

| Field | Value | |
|---|---|---|
| `project` | text |  |


## project.update_posted

Someone said how a project is going.

| Field | Value | |
|---|---|---|
| `project` | text |  |
| `health` | on_track\|at_risk\|off_track |  |


## proof.given

A step of a run was given a proof of who it is, for one service. It is renewed while the step runs.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `workflow` | text |  |
| `step` | text |  |
| `service` | text | The one service that it is for. |


## proposal.asked

Someone asked for a goal to be broken into tickets. A workflow can start an agent on this.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `ticket` | text | Optional. |
| `writer` | text | Optional. |


## proposal.created

The tickets of a proposal were created.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `tickets` | list of text |  |


## proposal.dropped

A proposal for tickets was dropped.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |


## proposal.written

Tickets were proposed for a goal, or the proposal was edited.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |


## provider.answers

Nothing waits for a model any more, because it answers again, its settings were changed, or the work was stopped.

| Field | Value | |
|---|---|---|
| `provider` | text |  |
| `model` | text |  |


## provider.connected

A model provider was connected, or its settings were changed.

| Field | Value | |
|---|---|---|
| `provider` | text |  |


## provider.disconnected

A model provider was disconnected.

| Field | Value | |
|---|---|---|
| `provider` | text |  |


## provider.key_refused

A model provider refused its new key, so the one before is used again.

| Field | Value | |
|---|---|---|
| `provider` | text |  |


## provider.silent

A model has not answered for a while, and work waits for it.

| Field | Value | |
|---|---|---|
| `provider` | text |  |
| `model` | text |  |


## provider.tried

Someone had a model provider tried, or it is known how that went.

| Field | Value | |
|---|---|---|
| `provider` | text |  |


## provider.uses_changed

What may send content to a model was changed.


## publishing.changed

Someone allowed a workflow to publish what it reads in a place, or stopped that.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `to` | text |  |
| `allowed` | yes or no |  |


## pull.accepted

A person accepted content from outside, or a change to the rules for judging changes.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `head` | text |  |


## pull.assumption_settled

A person confirmed or corrected something that a pull request assumed.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `assumption` | number | Its number on the pull request. |
| `corrected` | yes or no |  |


## pull.auto_merge

Someone asked for a pull request to merge once it is ready, or took that back.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `on` | yes or no |  |


## pull.comment_changed

A program brought its comment on a pull request up to date.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `thread` | text |  |


## pull.comment_promoted

A person showed a program's comment to everyone, or folded it away again.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `thread` | text |  |
| `promoted` | yes or no |  |


## pull.commented

Someone commented on a pull request.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `thread` | text |  |
| `by_person` | yes or no |  |
| `with_review` | yes or no |  |


## pull.created

A pull request was opened, perhaps as a draft.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `into` | text |  |
| `draft` | yes or no |  |


## pull.edited

A pull request's title, description, links or target branch changed.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |


## pull.handed_over

Someone asked an agent to settle something about a pull request.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `request` | number |  |
| `to` | text |  |


## pull.imported

An import brought a pull request from another service, or a change to it.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `import` | text |  |


## pull.merged

A pull request was merged.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `into` | text |  |
| `commit` | text |  |
| `automatic` | yes or no |  |
| `bypassed` | yes or no |  |


## pull.moved

A pull request was marked ready or not ready, queued, taken out of the queue, closed, or reopened.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `from` | draft\|open\|merged\|closed\|queued |  |
| `to` | draft\|open\|merged\|closed\|queued |  |
| `reason` | text | Optional. Why it left the queue, if it did. |


## pull.needs_work

Something a pull request still needs waits on its author, or nothing does any more.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `needs_work` | yes or no |  |


## pull.request_ended

An agent answered what it was asked on a pull request, or does not have to any more.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `request` | number |  |
| `to` | text |  |
| `state` | asked\|taken_back\|answered\|over |  |


## pull.retargeted

What a pull request built on has merged, so it goes into the same branch as that did.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `from` | text |  |
| `to` | text |  |
| `after` | number |  |


## pull.reverted

A merged pull request was taken back by another one.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `by` | number |  |


## pull.review_asked

Someone was asked to review a pull request.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `who` | {member}\|{team} |  |


## pull.review_set_aside

A review no longer counts.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `review` | number |  |


## pull.reviewed

Someone approved a pull request, asked for changes, or commented on it.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `review` | number |  |
| `verdict` | approve\|request_changes\|comment |  |


## pull.thread_settled

A comment on a pull request was resolved, or reopened.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `thread` | text |  |
| `resolved` | yes or no |  |


## pull.tried

The files a pull request would leave on its target branch are ready for checks to run on.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `commit` | text | Has exactly those files. |
| `tree` | text |  |
| `source_branch` | text | Optional. The branch the change comes from, unless that is in another repository. Checks also run as it defines them. It is not called `branch`, because these are not that branch's files: a run on them must not get what only that branch may have. |
| `head` | text | The last commit of the pull request. |
| `onto` | text |  |


## pull.unsure_said

Someone said what they tried, assumed or were least sure of in a pull request.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |


## pull.updated

A pull request has new commits.

| Field | Value | |
|---|---|---|
| `pull` | number |  |
| `repo` | text |  |
| `version` | number |  |
| `head` | text |  |


## question.answered

A reply was marked as the answer to a question, or no longer is.

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `repo` | text |  |
| `message` | text | Optional. |


## question.asked

Someone asked a question about a repository, or started a discussion.

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `repo` | text |  |


## question.changed

A question was renamed, closed, opened again, or became a ticket.

| Field | Value | |
|---|---|---|
| `question` | text |  |
| `repo` | text |  |


## question.place_changed

A repository began or stopped taking questions.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `open` | yes or no |  |


## queue.added

A pull request, or a stack of them, was added to a merge queue.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `entry` | text |  |
| `pulls` | list of number |  |
| `in_line` | number | How many entries are in line now, with this one. |
| `tip` | text | Optional. The last commit of the branch. |


## queue.agents_let_pause

Someone let agents pause a merge queue or freeze its merges again, before a day had passed since one did.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |


## queue.cases_let_go

Someone accepted that tests which failed before for a pull request can no longer be tried again.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `pull` | number |  |
| `count` | number |  |


## queue.changed

Someone changed how a merge queue works.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |


## queue.explained

It was found out which other pull request an entry did not go together with.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `entry` | text |  |
| `with` | list of number |  |


## queue.frozen

Merging through a queue was frozen for a time. Testing goes on.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `until` | number |  |


## queue.merged

An entry of a merge queue reached its branch.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `entry` | text |  |
| `pulls` | list of number |  |
| `commit` | text |  |
| `checks` | list of text |  |


## queue.moved

An entry's priority changed, or it was put ahead of all others.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `entry` | text |  |
| `pulls` | list of number |  |
| `priority` | low\|normal\|high |  |
| `urgent` | yes or no |  |


## queue.paused

A merge queue was paused. It tests and merges nothing until someone resumes it, or until the time given.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `until` | number | Optional. |


## queue.removed

An entry left a merge queue without merging.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `entry` | text |  |
| `pulls` | list of number |  |
| `cause` | check_failed\|timed_out\|branch_gone\|untried\|conflict\|nothing_left\|policy\|changed\|by_hand |  |


## queue.resumed

A paused merge queue goes on.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |


## queue.tested

All checks passed on a combined version, or one failed for good.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `commit` | text |  |
| `test` | text |  |
| `passed` | yes or no |  |
| `onto` | text | The commit before it on the branch. |
| `entries` | list of text | The entries in it, in the order in which they would land. |
| `checks` | list of text | Every check that was required. |


## queue.testing

A combined version is ready for checks to run on: exactly what would be on the branch.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `commit` | text | Has exactly those files. |
| `tree` | text |  |
| `onto` | text | The commit before it on the branch. |
| `test` | text |  |
| `pulls` | list of number |  |
| `entries` | list of text | The entries in it, in the order in which they would land. |
| `asks` | yes or no | It only finds out who is responsible for a failure, and nothing lands because of it. |


## queue.thawed

A freeze was ended early.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |


## queue.try_allowed

Someone allowed one more try for a pull request that failed too often in a merge queue.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `pull` | number |  |


## queue.unreliable_check

A check failed and then passed on exactly the same contents.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `branch` | text |  |
| `commit` | text |  |
| `check` | text |  |
| `run` | text |  |


## release.changed

The notes or files of a release changed, or a draft was saved.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text |  |


## release.deleted

A release was deleted. Its tag stays.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text |  |


## release.published

A version of a repository was released.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `release` | text |  |
| `tag` | text |  |
| `commit` | text |  |


## repository.arrived

A repository from another organization is here, or could not be taken over.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `arrived` | yes or no |  |


## repository.change_accepted

A person accepted a change to a file that decides what automation may do.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `from` | text | Optional. |
| `to` | text | Optional. |


## repository.changed

A repository was renamed, or its settings changed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## repository.created

A repository was created.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## repository.deleted

A repository was deleted. It can be restored for 30 days.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## repository.file_locked

Someone locked a file that cannot be merged.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `lock` | text |  |


## repository.file_unlocked

A locked file can be changed by others again.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `lock` | text |  |
| `of` | text | Who had locked it. |


## repository.forked

Someone made a copy of a repository.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `fork` | text |  |


## repository.mirror_set

A repository is kept in step with another Git host.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to |  |


## repository.mirror_state

A mirror stopped working, or works again.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to |  |
| `works` | yes or no |  |


## repository.mirror_stopped

A repository is no longer kept in step with another Git host.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `direction` | from\|to |  |


## repository.moved

Another organization took a repository over.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `org` | text |  |


## repository.packages_changed

The packages that a repository uses changed, and were compared with what is known about them.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## repository.part_described

What the map of a repository says about one of its parts was written or corrected.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `by_person` | yes or no |  |


## repository.restored

A deleted repository was brought back.

| Field | Value | |
|---|---|---|
| `repo` | text |  |


## repository.secret_allowed

Someone allowed a credential to be in a repository.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `secret` | text |  |


## repository.secret_found

A credential was found in a repository's history.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `secret` | text |  |
| `kind` | text | What kind of credential it is. |


## repository.transfer_offered

A repository can be taken over by another organization, or no longer.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `open` | yes or no |  |


## repository.visibility_changed

More or fewer people can see a repository.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `from` | public\|organization\|private\|sealed |  |
| `to` | public\|organization\|private\|sealed |  |


## repository.vulnerabilities_found

Packages that a repository uses turned out to have known vulnerabilities.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `count` | number | How many that were not known before. |


## repository.vulnerabilities_gone

Known vulnerabilities are not in a repository any more, because its packages changed or an advisory did.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `count` | number |  |


## repository.vulnerability_dismissed

Someone said that a known vulnerability does no harm in a repository.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `vulnerability` | text |  |


## rule.changed

A person set, changed, confirmed or ended a rule.

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `version` | number |  |
| `ended` | yes or no |  |


## rule.proposal_closed

A proposed rule was agreed to, declined or dropped.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `agreed` | yes or no |  |


## rule.proposed

Someone proposed a rule, or changed the text of a proposal. It binds nobody yet.

| Field | Value | |
|---|---|---|
| `proposal` | text |  |
| `version` | number |  |


## rule.questioned

Someone asked about a rule, or was answered.

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `question` | text |  |
| `answered` | yes or no |  |


## rule.stopped

A rule stopped someone from doing something.

| Field | Value | |
|---|---|---|
| `rule` | text |  |
| `about` | text |  |
| `by` | text |  |


## run.changed

A run was queued, started, or is waiting, paused or stopping. When it is made, `line` is the same for all runs of the workflow about the same thing, and `overlap` says how they take turns.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `workflow` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `line` | text | Optional. |
| `overlap` | cancel_older\|skip\|both\|wait | Optional. |


## run.finished

A run succeeded, failed, or was cancelled.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `workflow` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |


## run.pause_changed

Something else keeps a paused run from going on too, or one of several causes is gone. It is still paused.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `workflow` | text |  |


## run.stands

The program of an agent waits on its machine, because it used up what it may or because its model does not answer. If that is not over in time, the run pauses.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `workflow` | text |  |


## sample.changed

The sample project was made, or removed.

| Field | Value | |
|---|---|---|
| `ready` | yes or no |  |


## search.answered

Looking for the answer to a question came further, or ended.

| Field | Value | |
|---|---|---|
| `question` | text |  |


## search.asked

Someone asked a question about what they can read.

| Field | Value | |
|---|---|---|
| `question` | text |  |


## search.suggested

Working out an action from someone's words came further, or ended.

| Field | Value | |
|---|---|---|
| `suggestion` | text |  |


## search.told

Someone said in their own words what they want done.

| Field | Value | |
|---|---|---|
| `suggestion` | text |  |


## secret.entrusted

Someone may have a secret in their workbenches, and read it.

| Field | Value | |
|---|---|---|
| `secret` | text |  |
| `member` | text |  |


## secret.removed

A secret was removed.

| Field | Value | |
|---|---|---|
| `secret` | text |  |


## secret.set

A secret was added, or its value or limits were changed.

| Field | Value | |
|---|---|---|
| `secret` | text |  |


## secret.taken

Someone gets a secret in their workbenches no more.

| Field | Value | |
|---|---|---|
| `secret` | text |  |
| `member` | text |  |


## secret.used

A step of a run was given a secret.

| Field | Value | |
|---|---|---|
| `secret` | text |  |
| `run` | text |  |
| `step` | text |  |


## security.advisory_agreed

The advisory is published in the moment in which the fix merges, or no longer.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `agreed` | yes or no |  |


## security.advisory_drafted

Someone wrote or changed what will be said in public about a vulnerability.

| Field | Value | |
|---|---|---|
| `report` | text |  |


## security.advisory_published

A repository published an advisory about a vulnerability, or corrected one.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `advisory` | text |  |


## security.advisory_withdrawn

A repository took an advisory back.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `advisory` | text |  |


## security.fix_merged

The fix of a reported vulnerability was merged, so everyone who can read the repository sees it.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `branch` | text |  |
| `commit` | text |  |


## security.fix_started

A private copy of the repository was made, in which a reported vulnerability is fixed.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `repo` | text |  |


## security.people_changed

Someone can see a private report now, or no longer.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `member` | text |  |
| `let_in` | yes or no |  |


## security.report_changed

The text, the severity or the thanks of a private report changed.

| Field | Value | |
|---|---|---|
| `report` | text |  |


## security.report_closed

A private report was closed without a fix.

| Field | Value | |
|---|---|---|
| `report` | text |  |


## security.report_published

The advisory for a private report was published.

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `advisory` | text |  |


## security.report_reopened

A closed private report was opened again.

| Field | Value | |
|---|---|---|
| `report` | text |  |


## security.reported

Someone reported a vulnerability in private.

| Field | Value | |
|---|---|---|
| `report` | text |  |


## signing_key.added

A member added a key that their signatures are recognized by.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `key` | text | Its fingerprint. |


## signing_key.removed

A key stopped being recognized.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `key` | text |  |


## spot_check.looked

A person said whether they would have accepted work that nobody had looked at.

| Field | Value | |
|---|---|---|
| `subject` | text |  |


## spot_check.picked

Work that no person had looked at was picked for one to look at.

| Field | Value | |
|---|---|---|
| `subject` | text |  |


## spot_check.policy_changed

Someone changed how much of the work that no person looked at is picked for one.

| Field | Value | |
|---|---|---|
| `subject` | text |  |


## steering.answered

Whoever manages a place agreed to steering the agent work there, or not.

| Field | Value | |
|---|---|---|
| `steering` | text |  |
| `place` | text |  |
| `agreed` | yes or no |  |
| `to` | text |  |


## steering.asked

Someone wants to steer agent work in a place that they do not manage. Someone who does can agree.

| Field | Value | |
|---|---|---|
| `steering` | text |  |
| `place` | text |  |


## steering.begun

All agent work for a goal, project, team, repository or agent was paused, stopped, or given another priority.

| Field | Value | |
|---|---|---|
| `steering` | text |  |
| `kind` | pause\|stop\|priority |  |


## steering.ended

Work of agents that was paused together goes on.

| Field | Value | |
|---|---|---|
| `steering` | text |  |


## steering.told

An agent holds a ticket that this covers, and should write a note on where it stands.

| Field | Value | |
|---|---|---|
| `steering` | text |  |
| `ticket` | text |  |
| `member` | text |  |
| `kind` | pause\|stop\|priority |  |
| `over` | yes or no |  |


## step.agent

A run handed a step to an agent, or handed it back after a pause.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |
| `attempt` | number |  |


## step.asks

A run asked for a decision and waits for it.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |
| `attempt` | number |  |


## step.blocked

A machine blocked a connection to an address that the step may not reach.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |


## step.changed

A step of a run started, ended, or is waiting.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `step` | text |  |
| `item` | number |  |
| `state` | pending\|running\|waiting\|succeeded\|failed\|skipped\|cancelled\|unknown |  |
| `cleanup` | yes or no | Optional. |


## step.errand

A machine did what an agent wanted done on it.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |
| `attempt` | number |  |
| `number` | number |  |


## step.handed_back

A person gave the machine of an agent back to it.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `at` | number |  |
| `item` | number |  |
| `attempt` | number |  |
| `door` | text |  |


## tag.deleted

A tag was deleted.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `tag` | text |  |
| `from` | text |  |


## tag.moved

A tag was created or moved.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `tag` | text |  |
| `from` | text | Optional. |
| `to` | text |  |


## target.removed

A target was removed.

| Field | Value | |
|---|---|---|
| `target` | text |  |


## target.set

Somewhere to deploy to was added, or its policy was changed.

| Field | Value | |
|---|---|---|
| `target` | text |  |


## team.changed

A team's name or visibility changed.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |


## team.created

A team was created.

| Field | Value | |
|---|---|---|
| `team` | text |  |


## team.follows_group

A team began to follow a group of the identity provider, or stopped.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `group` | text | Optional. |


## team.joined

A member was added to a team.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `member` | text |  |


## team.left

A member left a team or was taken out of it.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `member` | text |  |


## team.placed

A team was put inside another, and has what that one was given.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `inside` | text |  |


## team.reviews_changed

A team changed how it shares reviews among its members.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `each` | number |  |


## team.taken_out

A team was taken out of the one it was inside of.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `out_of` | text |  |


## team.workflow_changed

Someone changed how a team works.

| Field | Value | |
|---|---|---|
| `team` | text |  |


## template.removed

A ticket template was removed.

| Field | Value | |
|---|---|---|
| `template` | text |  |


## template.saved

A ticket template was saved.

| Field | Value | |
|---|---|---|
| `template` | text |  |


## template.used

Tickets were created from a template.

| Field | Value | |
|---|---|---|
| `template` | text |  |
| `tickets` | list of text |  |


## test.set_aside

Someone decided that a test's failures do not count for a while.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |


## test.taken_back

A test's failures count again.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |


## test.unreliable

A test passed and failed on the same contents for the first time.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `run` | text |  |


## ticket.accepted

A person said that a ticket's text can be relied on, although it came from outside.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.agent_keeps_on_no_more

An agent no longer takes the next ticket of a team by itself.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `agent` | text |  |
| `why` | time\|stopped\|stuck\|no_access\|enough\|replaced |  |


## ticket.agents_keep_on

A person let agents take the next ticket of a team by themselves until a time.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `agents` | list of text |  |
| `until` | number |  |


## ticket.agreed

A person said that a ticket asks for the right thing, after an agent had changed that.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.assigned

A ticket was assigned to someone, or to no one.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `member` | text | Optional. |


## ticket.at_risk

A ticket is close to missing a target of its team.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `promise` | answer\|resolve\|review |  |
| `due` | number |  |


## ticket.blocker_cancelled

Something a ticket waited on was cancelled and will not be done.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `other` | text |  |


## ticket.cause_named

Someone said which merged pull request brought what a ticket is about, or that it was not that one.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `pull` | number |  |
| `brought` | yes or no |  |


## ticket.changed

Someone edited a ticket.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `fields` | list of text |  |


## ticket.claimed

Someone claimed a ticket and holds it.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `holder` | text |  |
| `epoch` | number |  |


## ticket.closed

A ticket was finished, cancelled, or closed as a duplicate.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |


## ticket.confirmed

A person said that a finished ticket about which there was a doubt is done as it is.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.conflict

An edit made offline could not be combined with what others did.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `conflict` | text |  |
| `field` | text |  |


## ticket.conflict_settled

Someone decided what to do with an edit made offline.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `conflict` | text |  |
| `field` | text |  |
| `taken` | yes or no |  |


## ticket.created

A ticket was created.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.given_to_another

Someone with manage access took a ticket from whoever held it and gave it to an agent.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `from` | text |  |
| `to` | text |  |


## ticket.hold_expired

A hold on a ticket ran out, so others can take it.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `holder` | text |  |


## ticket.imported

An import brought a ticket from another service, or changes to it.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `import` | text |  |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `holder` | text | Optional. |
| `epoch` | number |  |


## ticket.keep_on_ended_for

Someone ended that agents go on by themselves for another person, or lets them go on in their own name instead.

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `agents` | number |  |
| `of` | text |  |
| `replaced` | yes or no |  |


## ticket.labelled

A ticket got a label that it did not have before. The new ones are named by their places in its list of labels, from 0.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `labels` | list of number |  |


## ticket.late

A ticket missed a target of its team.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `promise` | answer\|resolve\|review |  |
| `due` | number |  |


## ticket.left_undone

An agent that works elsewhere gave back a ticket that it was given, or was not heard from for hours.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `holder` | text | Optional. |
| `silent` | yes or no | Optional. |


## ticket.linked

A ticket was linked to another, or to something it waits on.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `other` | text |  |
| `kind` | text |  |


## ticket.moved

A ticket changed status.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `from` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `to` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text |  |
| `cause` | planned\|claimed\|hold_ended\|taken_over\|review_started\|review_ended\|completed\|finished\|cancelled\|marked_duplicate\|reopened\|by_hand |  |
| `epoch` | number | Optional. |
| `manages` | yes or no | Optional. |


## ticket.moved_team

A ticket moved from one team to another.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `from` | text |  |
| `to` | text |  |


## ticket.must_wait

A ticket that someone holds waits on something again.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `holder` | text |  |


## ticket.noted

The holder wrote down where the work stands.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.partly_done

An agent finished a ticket, and says that something of it is left.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.promise_kept

What a ticket was flagged for happened, or is not wanted any more.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `promise` | answer\|resolve\|review |  |
| `target` | text |  |


## ticket.ready

What a ticket waited on has finished, so it can be started.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.released

The holder gave a ticket back.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `holder` | text |  |


## ticket.reopened

A closed ticket was opened again.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.repeat_skipped

A ticket was not created on its schedule, and why.

| Field | Value | |
|---|---|---|
| `schedule` | text |  |
| `reason` | still_open\|no_access\|refused |  |


## ticket.repeated

A ticket was created on its schedule.

| Field | Value | |
|---|---|---|
| `schedule` | text |  |
| `ticket` | text |  |


## ticket.review_waits

The pull request of a ticket has waited on others for longer than its team wants.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `pull` | text |  |


## ticket.schedule_removed

A ticket that repeated no longer does.

| Field | Value | |
|---|---|---|
| `schedule` | text |  |


## ticket.schedule_saved

Someone set up a ticket that repeats, or changed it.

| Field | Value | |
|---|---|---|
| `schedule` | text |  |


## ticket.shaken

Something that a finished ticket was built on was opened again.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.step_removed

A temporary ticket was removed, leaving a line on its parent.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `step` | text |  |


## ticket.submitted

Someone outside the organization sent a ticket.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.submitter_told

The team told whoever submitted a ticket something.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.submitter_wrote

Whoever submitted a ticket added something.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.summarized

A closed ticket was summarized, so that it costs less to read.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.support_changed

The evidence for an acceptance criterion changed.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `criterion` | text |  |
| `supported` | yes or no |  |
| `accepted` | yes or no |  |


## ticket.taken_over

Someone with manage access took a ticket over from its holder.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `from` | text |  |
| `holder` | text |  |
| `epoch` | number |  |


## ticket.unlinked

A link of a ticket was removed.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |
| `other` | text |  |
| `kind` | text |  |


## token.added

A member created an access token.

| Field | Value | |
|---|---|---|
| `client` | text |  |


## token.kept

Someone let an access token work longer.

| Field | Value | |
|---|---|---|
| `client` | text |  |
| `until` | number |  |


## token.may_end

Someone decided that an access token may run out.

| Field | Value | |
|---|---|---|
| `client` | text |  |


## token.revoked

An access token was revoked.

| Field | Value | |
|---|---|---|
| `client` | text |  |


## trouble.heard

An agent got what a person said to settle trouble that it was in.

| Field | Value | |
|---|---|---|
| `trouble` | text |  |


## trouble.noticed

Agents get in each other's way, or a person settled it.

| Field | Value | |
|---|---|---|
| `trouble` | text |  |


## unattended_policy.changed

A policy for merging without a person was set, changed or removed.

| Field | Value | |
|---|---|---|
| `repo` | text |  |
| `policy` | text |  |
| `version` | number |  |
| `on` | yes or no |  |


## usage.expected

Someone said that what an agent or workflow costs now is expected, or did something about it.

| Field | Value | |
|---|---|---|
| `of` | text |  |


## usage.jumped

An agent or workflow cost far more in one day than it usually does.

| Field | Value | |
|---|---|---|
| `of` | text |  |


## view.pinned

Someone pinned or unpinned a view.

| Field | Value | |
|---|---|---|
| `view` | text |  |
| `pinned` | yes or no |  |


## view.removed

A view of tickets was removed.

| Field | Value | |
|---|---|---|
| `view` | text |  |


## view.saved

A view of tickets was saved or changed.

| Field | Value | |
|---|---|---|
| `view` | text |  |


## wish.wanted

A person said that they want a piece of work to go on.

| Field | Value | |
|---|---|---|
| `about` | text |  |


## work.ended

Something that takes a while finished, failed or was cancelled.

| Field | Value | |
|---|---|---|
| `work` | text |  |
| `state` | going\|finished\|cancelled\|failed |  |


## work.moved

Work with an agent was sent here from someone's own machine, accepted or declined, or was taken back there.

| Field | Value | |
|---|---|---|
| `here` | yes or no | It arrived here, or it left. |
| `state` | declined\|waits\|accepted | Optional. |
| `run` | text | Optional. |


## work.started

Something that takes a while was started.

| Field | Value | |
|---|---|---|
| `work` | text |  |


## workbench.removed

A workbench was removed, with what was not pushed from it.

| Field | Value | |
|---|---|---|
| `workbench` | text |  |


## workflow.accepted

Someone accepted a change to a workflow that waited.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number |  |


## workflow.broke

A step of a workflow failed that did not fail before. It is said once, and not again for each run until the step has succeeded.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `run` | text |  |
| `owner` | text |  |


## workflow.changed_by_agent

An agent turned on a workflow, or changed one that is on. Whoever answers for the workflow is told.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `agent` | text |  |
| `owner` | text |  |
| `new` | yes or no |  |


## workflow.declined

A change to a workflow that waited was declined. The version before it stays in force.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number |  |


## workflow.held_up

A paused run of a workflow keeps later ones waiting. It is said once for each pause.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `run` | text |  |
| `waiting` | text |  |
| `owner` | text |  |


## workflow.looped

Workflows started each other so many times in a row that the next one was not started.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `run` | text |  |
| `owner` | text |  |


## workflow.paused

A workflow was paused. It starts nothing until it is resumed.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |


## workflow.paused_with_agent

A workflow was paused because an agent that added or changed it is paused or gone. It goes on with the agent, or when a person accepts or takes over the workflow.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `agent` | text |  |


## workflow.removed

A workflow was removed. Its runs are kept.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |


## workflow.review_set

Whether changes to a workflow need a second person was changed.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `reviewed` | yes or no |  |


## workflow.saved

A workflow was created, or a new version of it was saved.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number |  |


## workflow.taken_over

Someone else became accountable for a workflow.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `owner` | text |  |


## workflow.turned_on

A workflow was turned on, or resumed after a pause.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number |  |


## workflow.waiting

A workflow was changed, and the change waits until someone who manages the place accepts it.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `version` | number |  |


## workflow.works_again

A step of a workflow that had failed succeeded.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |
| `step` | text |  |
| `run` | text |  |
