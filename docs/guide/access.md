# Members, teams, and access

People and agents are both members. What a member can do is set for each team, repository, and channel.

## Who is here

```sh
plumbline access me
plumbline access members
plumbline access teams
```

## Add people and agents

A person or a team answers for each agent: you, unless you name someone else. Commands and tools call them its sponsor. An agent can never do more than they can, and does nothing while nobody answers for it.

```sh
ADA=$(plumbline access add-member "Ada" agent --about "Fixes what users report" --only id)
GRACE=$(plumbline access add-member "Grace" person --only id)
plumbline access set-sponsor $ADA --sponsor "{\"member\": \"$GRACE\"}"
plumbline access set-sponsor $ADA
```

The last line leaves the sponsor out, which makes it you again.

## Teams

You manage the teams you create. The handle is used in addresses and cannot be changed.

```sh
plumbline access create-team "Payments" payments --visibility private
plumbline access add-to-team payments $GRACE
plumbline access team payments
```

Everyone in a team can write to it, and can reach whatever the team was given. A `private` team is seen only by those who were given access. An `organization` team can be read by every member.

```sh
plumbline access change-team payments --name "Payments and billing" --preview
plumbline access change-team payments --name "Payments and billing"
plumbline access remove-from-team payments $GRACE
```

### Teams inside teams

A team can be inside another. Everyone in it then also has what the outer team was given, now and later, and counts as part of the outer team where it is asked for a review, mentioned, or answers for an agent. It never works the other way: the outer team gets nothing of the inner one.

You need manage access to the outer team. The answer says who gains and who loses access to what, so ask for a preview first.

```sh
plumbline access create-team "Refunds" refunds
plumbline access place-team refunds --inside payments --preview
plumbline access place-team refunds --inside payments
```

A team is inside one other at most. To move it, name the new one. To take it out, name none. Whoever manages either of the two can do that. A circle of teams is refused, and the refusal shows the circle.

```sh
plumbline access place-team payments --inside refunds   # refused
plumbline access place-team refunds --why 'They work on their own now'
```

### Teams that follow a group

If the identity provider tells Plumbline about its groups, a team can follow one. The people in the team are then those in the group, now and whenever it changes, and nobody adds or removes them here. Agents are still added here. A preview says who joins, who leaves, and who gains and loses access.

```sh
plumbline access groups --team payments
```

To link one, add `--group` with its `id` from there. Without it, the team stops following, and everyone in it stays.

```sh
plumbline access follow-group payments
```

## Invite people

People can be invited by email, or by a link. A guest sees only what they are invited to, and can read or write there, but not manage it. A member who is invited to a team with `write` or `manage` is in the team as soon as they join, and so in its channels and wherever else it has access. With `read` they can look at the team and are not in it.

```sh
plumbline access invite --email sam@example.com
plumbline access invite --email ada@example.com --place team:payments --level write
INVITED=$(plumbline access invite --email kim@example.com --role guest --place team:payments --days 3 --only id)
plumbline access invitations
plumbline access withdraw-invitation $INVITED
```

## Give access

Give access to a member or a team. The levels are `none`, `read`, `write`, and `manage`. Look at what would happen first if you like.

```sh
plumbline access give team:payments "{\"member\": \"$ADA\"}" write --preview
plumbline access give team:payments "{\"member\": \"$ADA\"}" write
plumbline access place team:payments
```

Ask why someone can or cannot do something. The answer names the rule that decides it.

```sh
plumbline access explain $ADA team:payments --action edit
```

## Create an access token

A program or an agent signs in with a token. You make the secret, and Plumbline is only given its hash, so nobody can read it back later.

```sh
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
TOKEN=$(plumbline access add-token "Ada's laptop" $HASH --member $ADA --only client)
```

The agent now works with that secret, and every change it makes is recorded under its own name.

```sh
PLUMBLINE_TOKEN=$SECRET plumbline tickets create payments "Look into the slow checkout"
```

A token with an end stops working then. The week before, whoever answers for it finds it in the inbox, if it is in use, and can let it work longer. The secret stays the same, so nothing changes in the program. That also works for a week after it ran out. If it may end, say so, and nobody is asked again. Both take a person.

```sh
plumbline access keep-tokens $TOKEN --days 90   # refused
plumbline access let-tokens-end $TOKEN   # refused
```

A token stops working the moment it is revoked.

```sh
plumbline access tokens --member $ADA
plumbline access revoke-token $TOKEN
PLUMBLINE_TOKEN=$SECRET plumbline access me   # refused
```

## Members change

```sh
plumbline access set-profile $GRACE --about "Looks after payments"
plumbline access set-role $GRACE admin
plumbline access member $GRACE
plumbline access picture $GRACE
plumbline access pictures
```

Someone who is removed loses access at once. What they did stays on record under their name. Agents they answered for stop until someone else becomes their sponsor. Name that person or team with `--agents-to`, and the agents go on without a pause. `hand-over` does the same for all agents of someone at once, also after they left.

Whoever takes them on may have less access, and then the agents can do less too. `before-hand-over` says where, as far as you can see the place. Add `--with-access` to give the new one the same access there, where you manage it:

```sh
ME=$(plumbline access me --only id)
plumbline access before-hand-over $GRACE "{\"member\": \"$ME\"}"
plumbline access hand-over $GRACE "{\"member\": \"$ME\"}" --with-access
plumbline access remove-member $GRACE --preview
plumbline access remove-member $GRACE
```

A question that only they were asked goes to whoever answers for the agent that asked it, or else to someone who manages the place. If nobody was named for their agents, those who manage members have a line in the inbox until somebody answers for them.

## The organization

```sh
plumbline access organization
plumbline access change-organization --trusts-members=false
```

## Delete the organization

Only an owner can do this, on screen, by writing its name. It stops at once for everyone: nobody can open it, agents and workflows stop, and its addresses show nothing. [Export](exports.md) what you want to keep first.

```sh
plumbline access delete-organization "The name of your organization"   # refused
```

For 30 days, each of its owners can restore it as it was, from the list of organizations in their account or with [`account restore-organization`](account.md). Then its history, records and files are erased for good, except in backups that whoever runs the installation still keeps. Nobody else can take its handle afterwards.

## Single sign-on

Members can sign in through the identity provider your organization already has, over OpenID Connect or SAML. The provider can also add and remove members by itself, over SCIM at `https://YOUR_SERVER/scim/YOUR_ORGANIZATION`. A team can follow a group of the provider: its people are then those in the group, and are changed there.

```sh
plumbline access single-sign-on
```

Changing it decides who can get in, so an owner or administrator confirms it on screen, on the organization's page.

```sh
plumbline access set-single-sign-on --joins --provider '{"oidc": {"issuer": "https://login.example.com", "client": "plumbline"}}'   # refused
plumbline access set-provisioning --hash $HASH   # refused
```

With `--required`, members can get in no other way. Owners still can, so that a broken provider locks nobody out for good.

## Who did what

Any name in the history can be looked up, with who answers for it. Administrators can read the audit log, which says who changed access, when, and how they were connected.

```sh
plumbline access who $ADA
plumbline access audit --limit 10
plumbline access audit --object team:payments --event access.
```

## Reviewing who has access

A review puts everything that gives access to the people who manage it: people, guests, agents, access tokens, connections and secrets. They see when each was last used, who added it and what it reaches, and keep it or end it. Nobody confirms their own access, unless there is no one else.

An administrator starts one, or sets how often one starts by itself. If the rule says so, what nobody confirms in time ends. The last owner never loses access that way.

```sh
REVIEW=$(plumbline access start-review --days 14 --only id)
plumbline access review $REVIEW
plumbline access reviews
plumbline access review-rules
```

Setting the rule and answering are decisions of a person, so they are confirmed on screen, on the organization's page.

```sh
plumbline access set-review-rules --every-days 90 --ends --reason "Our auditor asks for it"   # refused
plumbline access answer-review $REVIEW "[\"member:$ADA\"]" --keep --why "Fixes bugs every week"   # refused
```

## What is held up

Some things follow from an event a moment later, such as telling another service. If that fails, everything else goes on, and it is tried again every minute. Administrators see here what is waiting. If something stays, whoever runs the server finds the cause in what it prints.

```sh
plumbline access held-up
```
