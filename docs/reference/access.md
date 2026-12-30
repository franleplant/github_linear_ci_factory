<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: access

Everything that can be done with access. [The guide](../guide/access.md) explains how it fits together.

## Add member

Creates an agent that someone answers for, or adds a person who will sign in later. To invite a person, use access.invite.

| Through | Call |
|---|---|
| MCP | `access_add_member` |
| Command line | `plumbline access add-member` |
| API | `POST /api/v1/ORGANIZATION/access.add_member` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider | Optional. `member` if left out. Only an owner can appoint owners and administrators. |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. You, if left out. |
| `about` | text | Optional. What the agent is for. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
GRACE=$(plumbline access add-member "Grace" person --only id)
ADA=$(plumbline access add-member "Ada" agent --about "Fixes what users report" --only id)
SCOUT=$(plumbline access add-member Scout agent --about "Looks for bugs" --only id)
```

## Add to team

Puts a member in a team, with everything the team can reach.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_add_to_team` |
| Command line | `plumbline access add-to-team` |
| API | `POST /api/v1/ORGANIZATION/access.add_to_team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `member` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `member` | text |  |

```sh
plumbline access add-to-team payments $GRACE
```

## Create access token

Creates a token for signing in from a program, limited to what you choose. It never does more than the member can, and what it does is shown as done by it.

| Through | Call |
|---|---|
| MCP | `access_add_token` |
| Command line | `plumbline access add-token` |
| API | `POST /api/v1/ORGANIZATION/access.add_token` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `hash` | text | SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes. Whoever makes the token keeps the secret. Plumbline never sees it. |
| `member` | text | Optional. The member it signs in as: you, or an agent you answer for. You, if left out. |
| `caps` | {elsewhere, places, operations} | Optional. What it is limited to. Everything the member can do, if left out. |
| `expires` | number | Optional. Milliseconds since 1970. |

It answers:

| Field | Value | |
|---|---|---|
| `client` | text | Names the token, here and beside everything done with it. |
| `name` | text |  |
| `member` | text | Whom it signs in as. |
| `caps` | list of {elsewhere, places, operations} |  |
| `expires` | number | Optional. Milliseconds since 1970, as are the others. |
| `created` | number |  |
| `last_used` | number | Optional. To within five minutes. |
| `runs_out` | yes or no | Optional. It runs out soon, or did so in the last week, and can still work longer. |

```sh
TOKEN=$(plumbline access add-token "Ada's laptop" $HASH --member $ADA --only client)
plumbline access add-token "Ada's work" $HASH --member $ADA
plumbline access add-token "Scout's token" $HASH --member $SCOUT
```

## Answer access review

Confirms that someone or something keeps its access, or ends it at once. Nobody confirms their own access, unless there is no one else.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `access_answer_review` |
| Command line | `plumbline access answer-review` |
| API | `POST /api/v1/ORGANIZATION/access.answer_review` |

It takes:

| Field | Value | |
|---|---|---|
| `review` | text |  |
| `things` | list of text | The `thing.id` of each entry, 100 at most. |
| `keep` | yes or no | Whether they keep their access. If not, it ends at once. |
| `why` | text | Optional. Why. It is kept with the answer, and shown to whoever loses access. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections |  |
| `started` | number | Milliseconds since 1970, as are the others. |
| `due` | number |  |
| `over` | number | Optional. Absent while it is open. |
| `by` | {member, client, run} | Who started it. No member if it started by itself. |
| `ends` | yes or no | What nobody confirms in time ends. |
| `total` | number |  |
| `kept` | number |  |
| `ended` | number | What someone chose to end. |
| `unanswered` | number | What nobody answered for, when the time was over. |
| `lapsed` | number | How much of that ended by itself. |

```sh
plumbline access answer-review $REVIEW "[\"member:$ADA\"]" --keep --why "Fixes bugs every week"   # refused
```

## Audit log

Who changed access, policy, secrets and members, when and through which route, newest first. For administrators. Follow `next` to export all of it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_audit` |
| Command line | `plumbline access audit` |
| API | `POST /api/v1/ORGANIZATION/access.audit` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text | Optional. A person or agent who did it, or for whom it was done. |
| `object` | text | Optional. What it was done to, such as `team:core` or `member:k3f9`. |
| `event` | text | Optional. The start of the event's name, such as `access.` or `token.revoked`. |
| `since` | number | Optional. Milliseconds since 1970. From this time on. |
| `until` | number | Optional. Milliseconds since 1970. Before this time. |
| `everything` | yes or no | Optional. Include ordinary work as well, where you can see it. |
| `before` | number | Optional. The `next` value of the page before. |
| `limit` | number | Optional. 100 if left out, 1,000 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `entries` | list of {seq, at, operation, by, route, events, hidden, hash, previous} | Newest first. |
| `next` | number | Optional. Pass as `before` to continue. There can be more even when this page has few or none. |
| `intact` | yes or no | Every record read for this page is unaltered and follows the one before it. |

```sh
plumbline access audit --object team:payments --event access.
plumbline access audit --limit 10
```

## Before you hand over agents

Says where someone's agents could do less if another person or a team answered for them, because that one has less access. Nothing changes. `access.hand_over` and `access.remove_member` can give the new one the same access there.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `access_before_hand_over` |
| Command line | `plumbline access before-hand-over` |
| API | `POST /api/v1/ORGANIZATION/access.before_hand_over` |

It takes:

| Field | Value | |
|---|---|---|
| `from` | text | Whoever answers for the agents now, or did when they left. |
| `to` | {member}\|{team} | Who would answer for them. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | number |  |
| `less` | list of {place, name, now, then, agents, can_give} | Where some of them could do less, as far as you can see the place. |

```sh
plumbline access before-hand-over $GRACE "{\"member\": \"$ME\"}"
```

## Change organization

Changes the organization's name, or whether content by any member is trusted, which only a person can.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_change_organization` |
| Command line | `plumbline access change-organization` |
| API | `POST /api/v1/ORGANIZATION/access.change_organization` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | Optional. |
| `trusts_members` | yes or no | Optional. Trust what any member writes, even where they cannot write to the repository or team. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Optional. No other organization ever has it, also not one that takes over the address later. Empty for one from before there were ids, until something needs it. |
| `name` | text |  |
| `trusts_members` | yes or no | Optional. Content by any member counts as trusted, and not only by those who can write where it is. |

```sh
plumbline access change-organization --trusts-members=false
```

## Change team

Renames a team or changes who can read it without being invited.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_change_team` |
| Command line | `plumbline access change-team` |
| API | `POST /api/v1/ORGANIZATION/access.change_team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `name` | text | Optional. |
| `visibility` | public\|organization\|private\|sealed | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `scope` | text |  |
| `name` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |

```sh
plumbline access change-team payments --name "Payments and billing"
plumbline access change-team payments --name "Payments and billing" --preview
```

## New team

Creates a team, with you in it and managing it. Everyone in a team can write to it.

| Through | Call |
|---|---|
| MCP | `access_create_team` |
| Command line | `plumbline access create-team` |
| API | `POST /api/v1/ORGANIZATION/access.create_team` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `handle` | text | Short lower-case name used in addresses, such as `core`. Cannot be changed. |
| `visibility` | public\|organization\|private\|sealed | Optional. Who can read it without being invited. `organization` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `scope` | text |  |
| `name` | text |  |
| `visibility` | public\|organization\|private\|sealed |  |

```sh
plumbline access create-team "Refunds" refunds
plumbline access create-team "Payments" payments --visibility private
```

## Delete organization

Deletes the organization with everything in it. It stops at once for everyone. An owner can restore it for 30 days with `account.restore_organization`. Then all of it is erased for good. Export what you want to keep first. Only an owner can do this.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `access_delete_organization` |
| Command line | `plumbline access delete-organization` |
| API | `POST /api/v1/ORGANIZATION/access.delete_organization` |

It takes:

| Field | Value | |
|---|---|---|
| `name` | text | The organization's name, written out, so that this is not done by accident. |

It answers:

| Field | Value | |
|---|---|---|
| `restorable_until` | number | Until then an owner can restore it. |

```sh
plumbline access delete-organization "The name of your organization"   # refused
```

## Why can they do this?

Says whether a member can do something to an object, and which rule decides it. For yourself, or for anyone where you have manage access.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_explain` |
| Command line | `plumbline access explain` |
| API | `POST /api/v1/ORGANIZATION/access.explain` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `object` | text | A place such as `repo:web`, or an object in one such as `ticket:k3f9`. |
| `action` | view\|comment\|view_transcript\|edit\|approve\|start_workflow\|answer_decision\|accept_untrusted\|change_workflow\|manage_secrets\|allow_secret\|control_runs\|change_access\|change_rules\|close_flag\|accept_rule_change | Optional. What they would do there. `view` if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `allowed` | yes or no |  |
| `because` | text | The answer in one sentence, with the rule that decided it. |
| `place` | text |  |
| `level` | none\|read\|write\|manage |  |
| `taken` | {scope, from, had, out_of_team, by, at, why, origin} | Optional. Who took it away and why, if someone did and it was not given back. |
| `steps` | list of {reason, level, through} | What gives them access, and then everything that limits it. |

```sh
plumbline access explain $ADA team:payments --action edit
```

## Follow a group

Makes the people in a team those in a group of the identity provider, now and whenever the group changes, or stops that. Agents in the team stay. The answer says who joins, who leaves, and who gains and loses access to what. Ask for a preview to see that first.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_follow_group` |
| Command line | `plumbline access follow-group` |
| API | `POST /api/v1/ORGANIZATION/access.follow_group` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | The handle of the team, such as `payments`. |
| `group` | text | Optional. The `id` of the group. Leave it out to decide here again who is in the team. Those who are in it then stay. |
| `why` | text | Optional. Why. Those who leave the team are shown it. An agent has to say, if anyone does. |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `group` | text | Optional. |
| `joins` | list of text | People who come into the team. |
| `leaves` | list of text | People who leave it, because they are not in the group. |
| `changes` | list of {place, gain, lose} | Where people's and agents' access changes. The first 200 changes. |
| `more` | yes or no | Whether there are more changes than those. |
| `unseen` | number | At how many more places access changes that you cannot see. |

```sh
plumbline access follow-group payments
```

## Give access

Sets what a member or team can do in a team, repository or channel.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_give` |
| Command line | `plumbline access give` |
| API | `POST /api/v1/ORGANIZATION/access.give` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text |  |
| `to` | {member}\|{team} |  |
| `level` | none\|read\|write\|manage | `none` takes access away. |
| `why` | text | Optional. Why, if they get less than they had. They are shown it. An agent has to say. |

It answers:

| Field | Value | |
|---|---|---|
| `scope` | text |  |
| `subject` | {member}\|{team} |  |
| `level` | none\|read\|write\|manage |  |

```sh
plumbline access give team:payments "{\"member\": \"$ADA\"}" write
plumbline access give team:payments "{\"member\": \"$ADA\"}" write --preview
plumbline access give customers '{"team":"core"}' write
```

## Groups of the identity provider

The groups that the organization's identity provider has told about, for choosing which one a team follows. For those who manage the team.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_groups` |
| Command line | `plumbline access groups` |
| API | `POST /api/v1/ORGANIZATION/access.groups` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | The handle of the team that would follow one of them, such as `payments`. |

```sh
plumbline access groups --team payments
```

## Hand over agents

Has another person or a team answer for all agents of someone, also after they left. From then on each can do what they can, and no more.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_hand_over` |
| Command line | `plumbline access hand-over` |
| API | `POST /api/v1/ORGANIZATION/access.hand_over` |

It takes:

| Field | Value | |
|---|---|---|
| `from` | text | Whoever answers for the agents now, or did when they left. |
| `to` | {member}\|{team} | Who answers for them from now on. |
| `with_access` | yes or no | Optional. Gives that one the same access where the agents would lose some, as far as you may. |

It answers:

| Field | Value | |
|---|---|---|
| `agents` | list of {id, name, kind, role, sponsor, created_by, changed_by, account, active} |  |

```sh
plumbline access hand-over $GRACE "{\"member\": \"$ME\"}" --with-access
```

## What is held up

What should have followed from something that happened and failed, such as telling another service. Each is tried again every minute. For administrators. If something stays here, its cause is in what the server prints.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_held_up` |
| Command line | `plumbline access held-up` |
| API | `POST /api/v1/ORGANIZATION/access.held_up` |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {part, event, object, at} |  |
| `more` | yes or no | There are more than these. |

```sh
plumbline access held-up
```

## Invitations

Open invitations you can withdraw.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_invitations` |
| Command line | `plumbline access invitations` |
| API | `POST /api/v1/ORGANIZATION/access.invitations` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, email, hash, role, place, level, by, expires} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access invitations
```

## Invite

Invites a person to the organization by email, by a link, or both. Whoever manages a place can invite guests to it.

| Through | Call |
|---|---|
| MCP | `access_invite` |
| Command line | `plumbline access invite` |
| API | `POST /api/v1/ORGANIZATION/access.invite` |

It takes:

| Field | Value | |
|---|---|---|
| `email` | text | Optional. Only someone who has shown that this address is theirs can accept. |
| `hash` | text | Optional. To make a link that works for whoever has it: the SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that goes in the link. |
| `role` | owner\|admin\|member\|guest\|outsider | Optional. `member` if left out. A guest sees only what they are invited to. |
| `place` | text | Optional. A team, repository or channel they can use once they join. |
| `level` | none\|read\|write\|manage | Optional. What they can do there. `read` if left out. |
| `days` | number | Optional. How long it stays open. 7 if left out, 30 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `email` | text | Optional. |
| `hash` | text | Optional. SHA-256 of the secret in its link. |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `place` | text | Optional. What they can also do once they join. |
| `level` | none\|read\|write\|manage |  |
| `by` | {member, client, run} |  |
| `expires` | number | Milliseconds since 1970. |

```sh
INVITED=$(plumbline access invite --email kim@example.com --role guest --place team:payments --days 3 --only id)
plumbline access invite --email ada@example.com --place team:payments --level write
plumbline access invite --email sam@example.com
```

## Let access tokens work longer

Lets access tokens of yours, or of agents you answer for or decide about for someone who is away, work longer with the same secret, so nothing changes in the programs that use them. That also works for a week after they ran out. They can do no more than before.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `access_keep_tokens` |
| Command line | `plumbline access keep-tokens` |
| API | `POST /api/v1/ORGANIZATION/access.keep_tokens` |

It takes:

| Field | Value | |
|---|---|---|
| `clients` | list of text | Which ones, as `client` in the list of access tokens names them. |
| `days` | number | For how many days from now, up to 365. |

```sh
plumbline access keep-tokens $TOKEN --days 90   # refused
```

## Let access tokens run out

Says that access tokens of yours, or of agents you answer for or decide about for someone who is away, may run out when their time is over. The inbox no longer asks about them. Until then they go on working.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `access_let_tokens_end` |
| Command line | `plumbline access let-tokens-end` |
| API | `POST /api/v1/ORGANIZATION/access.let_tokens_end` |

It takes:

| Field | Value | |
|---|---|---|
| `clients` | list of text | Which ones, as `client` in the list of access tokens names them. |

```sh
plumbline access let-tokens-end $TOKEN   # refused
```

## Who am I

The member you are signed in as.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_me` |
| Command line | `plumbline access me` |
| API | `POST /api/v1/ORGANIZATION/access.me` |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
ME=$(plumbline access me --only id)
PLUMBLINE_TOKEN=$SECRET plumbline access me   # refused
plumbline access me
```

## Member

One member: their profile, teams, access, and the agents they answer for.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_member` |
| Command line | `plumbline access member` |
| API | `POST /api/v1/ORGANIZATION/access.member` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `member` | {id, name, kind, role, sponsor, created_by, changed_by, account, active} |  |
| `about` | text |  |
| `paused` | yes or no | The agent can do nothing until someone becomes its sponsor. |
| `teams` | list of text | The teams they are in that you can see. |
| `access` | list of {scope, subject, level} | What they were given, where you can see it. |
| `given` | list of {place, by, at} | Optional. Who gave them that, where it is still found among the latest changes of the place. |
| `taken` | {scope, from, had, out_of_team, by, at, why, origin} | Optional. Who took away what their role gave them, and why, for themselves and those who manage members. |
| `sponsors` | list of {id, name, kind, role, sponsor, created_by, changed_by, account, active} | The agents they answer for. |
| `handed_on` | list of {id, from, to, by, at, agents, less} | Optional. The agents that went from them to someone else together, the latest first. |
| `can` | {edit, change_role, remove, sponsor} | What you can do here. |

```sh
plumbline access member $GRACE
```

## Members

Everyone in the organization, people and agents. A guest sees those they share a place with.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_members` |
| Command line | `plumbline access members` |
| API | `POST /api/v1/ORGANIZATION/access.members` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |
| `left` | yes or no | Optional. Those who left as well. |
| `limit` | number | Optional. How many to look through for one page. 200 if left out, 10,000 at most. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, name, kind, role, sponsor, created_by, changed_by, account, active} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access members
MEMBER=$(plumbline access members --only items.0.id)
```

## Organization

The organization's name and settings.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_organization` |
| Command line | `plumbline access organization` |
| API | `POST /api/v1/ORGANIZATION/access.organization` |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text | Optional. No other organization ever has it, also not one that takes over the address later. Empty for one from before there were ids, until something needs it. |
| `name` | text |  |
| `trusts_members` | yes or no | Optional. Content by any member counts as trusted, and not only by those who can write where it is. |

```sh
plumbline access organization
```

## Picture

A member's picture.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_picture` |
| Command line | `plumbline access picture` |
| API | `POST /api/v1/ORGANIZATION/access.picture` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `picture` | text | Optional. A `data:` address, if they have a picture. |

```sh
plumbline access picture $GRACE
```

## Pictures

Which members have a picture. Get one with access.picture.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_pictures` |
| Command line | `plumbline access pictures` |
| API | `POST /api/v1/ORGANIZATION/access.pictures` |

It answers:

| Field | Value | |
|---|---|---|
| `pictures` | JSON | For each member who has one, by identifier, something that changes when the picture does. |

```sh
plumbline access pictures
```

## Who has access

Who was given access to a team, repository or channel, and who can read it without that. Owners and administrators manage every place except private channels.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_place` |
| Command line | `plumbline access place` |
| API | `POST /api/v1/ORGANIZATION/access.place` |

It takes:

| Field | Value | |
|---|---|---|
| `place` | text | Such as `team:core` or `repo:web`. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | {scope, name, visibility} |  |
| `given` | list of {scope, subject, level} |  |
| `taken` | list of {scope, from, had, out_of_team, by, at, why, origin} | Access that was taken away and not given back, for those who can give it. |
| `can_manage` | yes or no |  |

```sh
plumbline access place team:payments
```

## Put team inside another

Puts a team inside another one, so that everyone in it also has what the other was given, or takes it out again. The answer says who gains and who loses access to what. Ask for a preview to see that first.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_place_team` |
| Command line | `plumbline access place-team` |
| API | `POST /api/v1/ORGANIZATION/access.place_team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | The handle of the team to place, such as `payments`. |
| `inside` | text | Optional. The handle of the team it goes inside of. Leave it out to take the team out of the one it is inside of now. |
| `why` | text | Optional. Why, if it leaves a team. Those who lose access are shown it. An agent has to say. |

It answers:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `inside` | text | Optional. |
| `changes` | list of {place, gain, lose} | Where people's and agents' access changes. The first 200 changes. |
| `more` | yes or no | Whether there are more changes than those. |
| `unseen` | number | At how many more places access changes that you cannot see. |

```sh
plumbline access place-team refunds --why 'They work on their own now'
plumbline access place-team payments --inside refunds   # refused
plumbline access place-team refunds --inside payments
```

## Remove from team

Takes a member out of a team, or lets you leave it. What they were given directly stays.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_remove_from_team` |
| Command line | `plumbline access remove-from-team` |
| API | `POST /api/v1/ORGANIZATION/access.remove_from_team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text |  |
| `member` | text |  |
| `why` | text | Optional. Why. They are shown it. An agent has to say, unless it leaves itself. |

```sh
plumbline access remove-from-team payments $GRACE
```

## Remove from organization

Takes someone out of the organization, or lets you leave it. Their access and tokens end at once, their agents pause unless you name who answers for them from now on, and what they made stays.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_remove_member` |
| Command line | `plumbline access remove-member` |
| API | `POST /api/v1/ORGANIZATION/access.remove_member` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `why` | text | Optional. Why. It stays on their page here. An agent has to say, unless it leaves itself. |
| `agents_to` | {member}\|{team} | Optional. Who answers for their agents from now on, so that those go on without a pause. |
| `with_access` | yes or no | Optional. Gives that one the same access where the agents would lose some, as far as you may. |

It answers:

| Field | Value | |
|---|---|---|
| `paused` | list of {id, name, kind, role, sponsor, created_by, changed_by, account, active} | The agents they answered for, which can do nothing until someone takes them over. |

```sh
plumbline access remove-member $GRACE
plumbline access remove-member $GRACE --preview
```

## Access review

One review: what is reviewed, who added it, when it was last used, what it reaches, and what was answered. What is not used comes first. Follow `next` to export all of it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_review` |
| Command line | `plumbline access review` |
| API | `POST /api/v1/ORGANIZATION/access.review` |

It takes:

| Field | Value | |
|---|---|---|
| `review` | text |  |
| `show` | yours\|open\|all | Optional. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `review` | {id, kinds, started, due, over, by, ends, total, kept, ended, unanswered, lapsed} |  |
| `entries` | list of {review, thing, reviewers, alone, outcome, by, at, why} | What was never used comes first, then what was used longest ago. |
| `next` | text | Optional. |
| `can_manage` | yes or no |  |

```sh
plumbline access review $REVIEW
```

## When access is reviewed

How often access is reviewed, what is reviewed, and what happens to what nobody confirms.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_review_rules` |
| Command line | `plumbline access review-rules` |
| API | `POST /api/v1/ORGANIZATION/access.review_rules` |

It answers:

| Field | Value | |
|---|---|---|
| `every_days` | number | Days from the start of one review to the next. 0 if none starts by itself. |
| `days` | number | Days there are to answer. |
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections |  |
| `ends` | yes or no | What nobody confirms in time ends. Otherwise it is only listed. |
| `reason` | text | Why it was set this way. |
| `by` | {member, client, run} | Optional. |
| `at` | number | Optional. |

```sh
plumbline access review-rules
```

## Access reviews

Reviews of who and what has access, newest first: all of them for administrators, and for others those that wait for them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_reviews` |
| Command line | `plumbline access reviews` |
| API | `POST /api/v1/ORGANIZATION/access.reviews` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {review, yours} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access reviews
```

## Revoke access token

Stops an access token, and any made with it, from working at once. Administrators can revoke anyone's.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_revoke_token` |
| Command line | `plumbline access revoke-token` |
| API | `POST /api/v1/ORGANIZATION/access.revoke_token` |

It takes:

| Field | Value | |
|---|---|---|
| `client` | text |  |

```sh
plumbline access revoke-token $TOKEN
```

## Edit profile

Changes the name, description or picture of you, or of an agent you answer for.

| Through | Call |
|---|---|
| MCP | `access_set_profile` |
| Command line | `plumbline access set-profile` |
| API | `POST /api/v1/ORGANIZATION/access.set_profile` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `name` | text | Optional. |
| `about` | text | Optional. |
| `picture` | text | Optional. A PNG, JPEG or WebP image of up to 100 KB as a `data:` address. Empty to remove it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
plumbline access set-profile $GRACE --about "Looks after payments"
```

## Let the provider manage members

Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `access_set_provisioning` |
| Command line | `plumbline access set-provisioning` |
| API | `POST /api/v1/ORGANIZATION/access.set_provisioning` |

It takes:

| Field | Value | |
|---|---|---|
| `hash` | text | Optional. SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that you give to the provider. Whoever makes it keeps it. Stops provisioning, if left out. |

```sh
plumbline access set-provisioning --hash $HASH   # refused
```

## Set when access is reviewed

Decides how often access is reviewed, what is reviewed, and whether what nobody confirms in time ends. The last owner never loses access that way.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `access_set_review_rules` |
| Command line | `plumbline access set-review-rules` |
| API | `POST /api/v1/ORGANIZATION/access.set_review_rules` |

It takes:

| Field | Value | |
|---|---|---|
| `every_days` | number | Days from one review to the next, up to 730. 0 for none that start by themselves. |
| `days` | number | Optional. Days there are to answer, from 1 to 90. 14 if left out. |
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections | Optional. What is reviewed. Everything, if left out. |
| `ends` | yes or no | Optional. Whether what nobody confirms in time ends. If not, administrators see it listed. |
| `reason` | text | Why. It is shown with the rule. |

It answers:

| Field | Value | |
|---|---|---|
| `every_days` | number | Days from the start of one review to the next. 0 if none starts by itself. |
| `days` | number | Days there are to answer. |
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections |  |
| `ends` | yes or no | What nobody confirms in time ends. Otherwise it is only listed. |
| `reason` | text | Why it was set this way. |
| `by` | {member, client, run} | Optional. |
| `at` | number | Optional. |

```sh
plumbline access set-review-rules --every-days 90 --ends --reason "Our auditor asks for it"   # refused
```

## Change role

Changes a member's role in the organization. Only an owner can appoint or change owners and administrators.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_set_role` |
| Command line | `plumbline access set-role` |
| API | `POST /api/v1/ORGANIZATION/access.set_role` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `why` | text | Optional. Why, if they can do less with it. They are shown it. An agent has to say. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
plumbline access set-role $GRACE admin
```

## Set up single sign-on

Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

| Through | Call |
|---|---|
| MCP | `access_set_single_sign_on` |
| Command line | `plumbline access set-single-sign-on` |
| API | `POST /api/v1/ORGANIZATION/access.set_single_sign_on` |

It takes:

| Field | Value | |
|---|---|---|
| `provider` | {oidc}\|{saml} | Optional. Turns single sign-on off, if left out. |
| `required` | yes or no | Optional. Members can get in no other way. Owners still can, so that a broken provider locks nobody out for good. Access tokens go on working. |
| `joins` | yes or no | Optional. Whoever the provider knows becomes a member by signing in. Otherwise they have to be invited, or added by the provider. |

It answers:

| Field | Value | |
|---|---|---|
| `provider` | {oidc}\|{saml} | Optional. None is set up, if left out. |
| `has_secret` | yes or no | Whether the secret the provider gave for Plumbline is set. Only some providers need one. |
| `required` | yes or no |  |
| `joins` | yes or no |  |
| `provisioning` | yes or no | Whether the provider can add and remove members by itself. |

```sh
plumbline access set-single-sign-on --joins --provider '{"oidc": {"issuer": "https://login.example.com", "client": "plumbline"}}'   # refused
```

## Answer for agent

Has you, another person or a team answer for an agent. A paused agent goes on, with whatever they can do.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_set_sponsor` |
| Command line | `plumbline access set-sponsor` |
| API | `POST /api/v1/ORGANIZATION/access.set_sponsor` |

It takes:

| Field | Value | |
|---|---|---|
| `agent` | text |  |
| `sponsor` | {member}\|{team} | Optional. You, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `name` | text |  |
| `kind` | person\|agent |  |
| `role` | owner\|admin\|member\|guest\|outsider |  |
| `sponsor` | {member}\|{team} | Optional. The person or team accountable for an agent. While there is none, or they have left, the agent can do nothing. |
| `created_by` | text | Optional. The agent or person that created this agent. An agent cannot raise one it created. |
| `changed_by` | list of text | Optional. Other agents that changed what this agent is. They stay here when someone changes it again. |
| `account` | text | Optional. The person's account, which is how they sign in. Agents have none. |
| `active` | yes or no | False once they left or were removed. They stay on record, because what they did does. |

```sh
plumbline access set-sponsor $ADA
plumbline access set-sponsor $ADA --sponsor "{\"member\": \"$GRACE\"}"
```

## Single sign-on

How members sign in through the organization's identity provider.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_single_sign_on` |
| Command line | `plumbline access single-sign-on` |
| API | `POST /api/v1/ORGANIZATION/access.single_sign_on` |

It answers:

| Field | Value | |
|---|---|---|
| `provider` | {oidc}\|{saml} | Optional. None is set up, if left out. |
| `has_secret` | yes or no | Whether the secret the provider gave for Plumbline is set. Only some providers need one. |
| `required` | yes or no |  |
| `joins` | yes or no |  |
| `provisioning` | yes or no | Whether the provider can add and remove members by itself. |

```sh
plumbline access single-sign-on
```

## Review access now

Puts everything that gives access to the people who manage it, to keep or to end. For administrators. What happens to what nobody confirms is said by the rules for reviews.

| Through | Call |
|---|---|
| MCP | `access_start_review` |
| Command line | `plumbline access start-review` |
| API | `POST /api/v1/ORGANIZATION/access.start_review` |

It takes:

| Field | Value | |
|---|---|---|
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections | Optional. What is reviewed. What the rules say, if left out. |
| `days` | number | Optional. Days there are to answer, from 1 to 90. What the rules say, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `kinds` | list of people\|guests\|agents\|tokens\|secrets\|connections |  |
| `started` | number | Milliseconds since 1970, as are the others. |
| `due` | number |  |
| `over` | number | Optional. Absent while it is open. |
| `by` | {member, client, run} | Who started it. No member if it started by itself. |
| `ends` | yes or no | What nobody confirms in time ends. |
| `total` | number |  |
| `kept` | number |  |
| `ended` | number | What someone chose to end. |
| `unanswered` | number | What nobody answered for, when the time was over. |
| `lapsed` | number | How much of that ended by itself. |

```sh
REVIEW=$(plumbline access start-review --days 14 --only id)
```

## Team

One team: who is in it and what it can reach.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_team` |
| Command line | `plumbline access team` |
| API | `POST /api/v1/ORGANIZATION/access.team` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Its handle, such as `core`. |

It answers:

| Field | Value | |
|---|---|---|
| `place` | {scope, name, visibility} |  |
| `members` | list of text | Who is in it, by member identifier. Not those of the teams inside it. |
| `inside` | text | Optional. The team it is inside of, whose access it also has. |
| `teams` | list of text | The teams directly inside it, which have its access too. |
| `follows` | {id, name, people} | Optional. The group of the identity provider that says who is in it. Then people are added and taken out there, and only agents here. |
| `access` | list of {scope, subject, level} | What the team was given elsewhere, where you can see it. |
| `can_manage` | yes or no |  |

```sh
plumbline access team payments
```

## Teams

The teams you can see, and what you may do in each.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_teams` |
| Command line | `plumbline access teams` |
| API | `POST /api/v1/ORGANIZATION/access.teams` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {scope, name, visibility, access} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline access teams
```

## Access tokens

Access tokens of you or an agent you answer for: what each is limited to and when it was last used.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_tokens` |
| Command line | `plumbline access tokens` |
| API | `POST /api/v1/ORGANIZATION/access.tokens` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text | Optional. You, if left out, or an agent you answer for. |

```sh
plumbline access tokens --member $ADA
```

## Who did this

The names to show beside something: the member, who answers for it if it is an agent, and the program that acted for them.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `access_who` |
| Command line | `plumbline access who` |
| API | `POST /api/v1/ORGANIZATION/access.who` |

It takes:

| Field | Value | |
|---|---|---|
| `member` | text |  |
| `client` | text | Optional. The program that did it for them. It is then shown as done by that program, and never as written by the person. |
| `run` | text | Optional. The run it came from. |

It answers:

| Field | Value | |
|---|---|---|
| `name` | text |  |
| `kind` | person\|agent |  |
| `active` | yes or no |  |
| `has_picture` | yes or no |  |
| `sponsor` | text | Optional. Who answers for the agent. |
| `client` | text | Optional. The program that acted for them. |

```sh
plumbline access who $ADA
```

## Withdraw invitation

Stops an invitation from being accepted.

Has consequences that are hard to undo. Preview it first.

| Through | Call |
|---|---|
| MCP | `access_withdraw_invitation` |
| Command line | `plumbline access withdraw-invitation` |
| API | `POST /api/v1/ORGANIZATION/access.withdraw_invitation` |

It takes:

| Field | Value | |
|---|---|---|
| `invitation` | text |  |

```sh
plumbline access withdraw-invitation $INVITED
```
