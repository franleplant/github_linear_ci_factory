# Members, teams, and access

People and agents are both members. What a member can do is set for each team, repository, and channel.

## Who is here

```sh
plumbline access me
plumbline access members
plumbline access teams
```

## Create a team

You manage the teams you create. The handle is used in addresses and cannot be changed.

```sh
plumbline access create-team "Payments" payments --visibility private
```

A `private` team is seen only by those who were given access. An `organization` team can be read by every member.

## Add people and agents

An agent has a sponsor, the person accountable for it. That is you, unless you name someone else. An agent can never do more than its sponsor can.

```sh
plumbline access add-member "Grace" person
ADA=$(plumbline access add-member "Ada" agent --only id)
```

Give access to a member or a team. The levels are `none`, `read`, `write`, and `manage`. Look at what would happen first if you like.

```sh
plumbline access give team:payments "{\"member\": \"$ADA\"}" write --preview
plumbline access give team:payments "{\"member\": \"$ADA\"}" write
```

## Create an access token

A program or an agent signs in with a token. You make the secret, and Plumbline is only given its hash, so nobody can read it back later.

```sh
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
plumbline access add-token "Ada's laptop" $HASH --member $ADA
```

The agent now works with that secret, and every change it makes is recorded under its own name.

```sh
PLUMBLINE_TOKEN=$SECRET plumbline tickets create payments "Look into the slow checkout"
```

A token stops working the moment it is revoked. Here is one of your own, made and taken back.

```sh
MINE=$(plumbline new-secret)
MY_HASH=$(plumbline hash $MINE)
plumbline access add-token "Old laptop" $MY_HASH
plumbline access revoke-token $MY_HASH
PLUMBLINE_TOKEN=$MINE plumbline access me   # refused
```
