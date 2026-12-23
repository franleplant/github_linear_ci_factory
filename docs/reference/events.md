<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: events

What Plumbline records as having happened. Workflows can start from any of these, clients can follow them, and web requests can carry them.

## access.given

A member or team was given a new access level to a place, higher or lower.

| Field | Value | |
|---|---|---|
| `level` | none\|read\|write\|manage |  |
| `to` | {member}\|{team} |  |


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


## agent.sponsor_changed

Someone else became accountable for an agent.

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `sponsor` | {member}\|{team} |  |


## branch.deleted

A branch was deleted.

| Field | Value | |
|---|---|---|
| `branch` | text |  |
| `from` | text |  |
| `repo` | text |  |


## branch.moved

Commits were pushed or merged to a branch, or a branch was created.

| Field | Value | |
|---|---|---|
| `branch` | text |  |
| `from` | text | Optional. Absent when the branch is new. |
| `repo` | text |  |
| `rewritten` | yes or no | Commits that were on the branch no longer are. |
| `to` | text |  |


## branch_rule.changed

A rule for branches was added, changed or removed.

| Field | Value | |
|---|---|---|
| `checks_removed` | list of text | Checks that were required before and are not any more. |
| `repo` | text |  |
| `rule` | text |  |
| `version` | number |  |


## branch_rule.would_refuse

A rule that only reports would have refused a change to a branch.

| Field | Value | |
|---|---|---|
| `branch` | text |  |
| `missing` | list of queue\|evidence\|{checks}\|{approvals}\|permission_to_push\|{no_merge_commit}\|history\|permission_to_delete\|{accepted_rules} |  |
| `repo` | text |  |
| `rule` | text |  |


## budget.set

Someone changed how much may be spent.

| Field | Value | |
|---|---|---|
| `budget` | text |  |


## check.finished

A check gave a result about an exact version.

| Field | Value | |
|---|---|---|
| `commit` | text |  |
| `name` | text |  |
| `passed` | yes or no |  |
| `repo` | text |  |
| `run` | text | Optional. |


## check.reported

A check passed or failed on an exact version of the code.

| Field | Value | |
|---|---|---|
| `check` | text |  |
| `passed` | yes or no |  |
| `repo` | text |  |
| `tree` | text |  |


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
| `from` | owner\|admin\|member\|guest\|outsider |  |
| `member` | text |  |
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


## organization.changed

A setting of the whole organization changed.

| Field | Value | |
|---|---|---|
| `trusts_members` | yes or no |  |


## organization.provisioning_changed

Whether the identity provider can add and remove members changed.

| Field | Value | |
|---|---|---|
| `on` | yes or no |  |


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


## project.changed

A project was edited.

| Field | Value | |
|---|---|---|
| `fields` | list of text |  |
| `project` | text |  |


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


## project.update_posted

Someone said how a project is going.

| Field | Value | |
|---|---|---|
| `health` | on_track\|at_risk\|off_track |  |
| `project` | text |  |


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


## run.changed

A run was queued, started, or is waiting, paused or stopping.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `workflow` | text |  |


## run.finished

A run succeeded, failed, or was cancelled.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `state` | running\|paused\|succeeded\|failed\|cancelled\|queued\|waiting\|cancelling |  |
| `workflow` | text |  |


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


## secret.used

A step of a run was given a secret.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `secret` | text |  |
| `step` | text |  |


## step.asks

A run asked for a decision and waits for it.

| Field | Value | |
|---|---|---|
| `at` | number |  |
| `attempt` | number |  |
| `item` | number |  |
| `run` | text |  |


## step.changed

A step of a run started, ended, or is waiting.

| Field | Value | |
|---|---|---|
| `item` | number |  |
| `run` | text |  |
| `state` | pending\|running\|waiting\|succeeded\|failed\|skipped\|cancelled\|unknown |  |
| `step` | text |  |


## tag.deleted

A tag was deleted.

| Field | Value | |
|---|---|---|
| `from` | text |  |
| `repo` | text |  |
| `tag` | text |  |


## tag.moved

A tag was created or moved.

| Field | Value | |
|---|---|---|
| `from` | text | Optional. |
| `repo` | text |  |
| `tag` | text |  |
| `to` | text |  |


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


## team.joined

A member was added to a team.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `team` | text |  |


## team.left

A member left a team or was taken out of it.

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `team` | text |  |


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
| `step` | text |  |
| `workflow` | text |  |


## test.taken_back

A test's failures count again.

| Field | Value | |
|---|---|---|
| `step` | text |  |
| `workflow` | text |  |


## test.unreliable

A test passed and failed on the same contents for the first time.

| Field | Value | |
|---|---|---|
| `run` | text |  |
| `step` | text |  |
| `workflow` | text |  |


## ticket.accepted

A person said that a ticket's text can be relied on, although it came from outside.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.assigned

A ticket was assigned to someone, or to no one.

| Field | Value | |
|---|---|---|
| `member` | text | Optional. |
| `ticket` | text |  |


## ticket.blocker_cancelled

Something a ticket waited on was cancelled and will not be done.

| Field | Value | |
|---|---|---|
| `other` | text |  |
| `ticket` | text |  |


## ticket.changed

Someone edited a ticket.

| Field | Value | |
|---|---|---|
| `fields` | list of text |  |
| `ticket` | text |  |


## ticket.claimed

Someone claimed a ticket and holds it.

| Field | Value | |
|---|---|---|
| `epoch` | number |  |
| `holder` | text |  |
| `ticket` | text |  |


## ticket.closed

A ticket was finished, cancelled, or closed as a duplicate.

| Field | Value | |
|---|---|---|
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `ticket` | text |  |


## ticket.conflict

An edit made offline could not be combined with what others did.

| Field | Value | |
|---|---|---|
| `conflict` | text |  |
| `field` | text |  |
| `ticket` | text |  |


## ticket.conflict_settled

Someone decided what to do with an edit made offline.

| Field | Value | |
|---|---|---|
| `conflict` | text |  |
| `field` | text |  |
| `taken` | yes or no |  |
| `ticket` | text |  |


## ticket.created

A ticket was created.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.hold_expired

A hold on a ticket ran out, so others can take it.

| Field | Value | |
|---|---|---|
| `holder` | text |  |
| `ticket` | text |  |


## ticket.linked

A ticket was linked to another, or to something it waits on.

| Field | Value | |
|---|---|---|
| `kind` | text |  |
| `other` | text |  |
| `ticket` | text |  |


## ticket.moved

A ticket changed status.

| Field | Value | |
|---|---|---|
| `cause` | planned\|claimed\|hold_ended\|taken_over\|review_started\|review_ended\|completed\|finished\|cancelled\|marked_duplicate\|reopened\|by_hand |  |
| `from` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text |  |
| `ticket` | text |  |
| `to` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |


## ticket.moved_team

A ticket moved from one team to another.

| Field | Value | |
|---|---|---|
| `from` | text |  |
| `ticket` | text |  |
| `to` | text |  |


## ticket.must_wait

A ticket that someone holds waits on something again.

| Field | Value | |
|---|---|---|
| `holder` | text |  |
| `ticket` | text |  |


## ticket.noted

The holder wrote down where the work stands.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.ready

What a ticket waited on has finished, so it can be started.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.released

The holder gave a ticket back.

| Field | Value | |
|---|---|---|
| `holder` | text |  |
| `ticket` | text |  |


## ticket.reopened

A closed ticket was opened again.

| Field | Value | |
|---|---|---|
| `ticket` | text |  |


## ticket.step_removed

A temporary ticket was removed, leaving a line on its parent.

| Field | Value | |
|---|---|---|
| `step` | text |  |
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
| `accepted` | yes or no |  |
| `criterion` | text |  |
| `supported` | yes or no |  |
| `ticket` | text |  |


## ticket.taken_over

Someone with manage access took a ticket over from its holder.

| Field | Value | |
|---|---|---|
| `epoch` | number |  |
| `from` | text |  |
| `holder` | text |  |
| `ticket` | text |  |


## ticket.unlinked

A link of a ticket was removed.

| Field | Value | |
|---|---|---|
| `kind` | text |  |
| `other` | text |  |
| `ticket` | text |  |


## token.added

A member created an access token.

| Field | Value | |
|---|---|---|
| `client` | text |  |


## token.revoked

An access token was revoked.

| Field | Value | |
|---|---|---|
| `client` | text |  |


## view.pinned

Someone pinned or unpinned a view.

| Field | Value | |
|---|---|---|
| `pinned` | yes or no |  |
| `view` | text |  |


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


## work.ended

Something that takes a while finished, failed or was cancelled.

| Field | Value | |
|---|---|---|
| `state` | going\|finished\|cancelled\|failed |  |
| `work` | text |  |


## work.started

Something that takes a while was started.

| Field | Value | |
|---|---|---|
| `work` | text |  |


## workflow.accepted

Someone accepted that a workflow can do more than before.

| Field | Value | |
|---|---|---|
| `version` | number |  |
| `workflow` | text |  |


## workflow.paused

A workflow was paused. It starts nothing until it is resumed.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |


## workflow.removed

A workflow was removed. Its runs are kept.

| Field | Value | |
|---|---|---|
| `workflow` | text |  |


## workflow.saved

A workflow was created, or a new version of it was saved.

| Field | Value | |
|---|---|---|
| `version` | number |  |
| `workflow` | text |  |


## workflow.taken_over

Someone else became accountable for a workflow.

| Field | Value | |
|---|---|---|
| `owner` | text |  |
| `workflow` | text |  |


## workflow.turned_on

A workflow was turned on, or resumed after a pause.

| Field | Value | |
|---|---|---|
| `version` | number |  |
| `workflow` | text |  |


## workflow.waiting

A workflow in a repository was changed to do more than before. Someone who manages the repository has to accept it.

| Field | Value | |
|---|---|---|
| `version` | number |  |
| `workflow` | text |  |
