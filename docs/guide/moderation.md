# Hold back abuse

On public repositories, forms and shared channels, people who do not belong to the organization can take part. Those who manage a place can hide what does not belong there, lock a conversation, block someone, and limit for a while who can take part.

## Report something

Anyone who can see a message, ticket or pull request can report it, from the menu beside it. On public pages this works without signing in. Those who manage the place are told in their inbox. Whoever wrote it is not told.

```sh
SITE=$(plumbline code create site --visibility public --only id)
TICKET=$(plumbline tickets create core "Buy cheap watches" --only id)
plumbline moderation report ticket:$TICKET spam --text "Nobody here sells watches."
REPORT=$(plumbline moderation reports --only items.0.id)
```

## Hide it

```sh
plumbline moderation hide ticket:$TICKET spam
plumbline moderation settle $REPORT --acted
plumbline moderation show ticket:$TICKET
```

What is hidden is seen only by whoever wrote it and by those who manage the place. Everyone else sees that something was hidden, and why. It is not found by search either. To remove a message for good, use `chat.delete`.

## Lock a conversation

Only those who can write at the place can then go on with it. Everyone else still reads it.

```sh
plumbline moderation lock ticket:$TICKET --reason "Everything was said."
plumbline moderation get --on ticket:$TICKET
plumbline moderation unlock ticket:$TICKET
```

## Block someone

Someone who is blocked, and each agent they are accountable for, can only read. Blocking works for one repository, team or channel, or for the whole organization. An address that writes to a team's [form or mailbox](intake.md) is blocked as `email:` and the address. Nobody can block those who manage the same place.

```sh
EVE=$(plumbline access add-member Eve person --role guest --only id)
plumbline moderation block $EVE --place repo:$SITE --days 7 --reason "Keeps posting advertisements"
plumbline moderation unblock $EVE --place repo:$SITE
```

## Limit who can take part

When many arrive at once, let only those who are invited take part for some hours. With `--only-members`, guests and partners in shared channels have to wait too. Everyone goes on reading, and it ends by itself.

```sh
plumbline moderation limit 24 --place repo:$SITE --reason "Too many comments at once"
plumbline moderation end-limit --place repo:$SITE
```

## How much anyone can ask for

Everyone has a limit on how many requests they make in a minute. It is much lower for those who have not signed in, who are counted by address, so that a crowd from outside is held back before members notice. People from outside can also add only so much in an hour, each of them and all together. The answer says when to try again.
