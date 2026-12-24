# Keep what a case needs

A legal hold keeps what someone wrote, or what is in a place, although it is deleted, changed, or older than your [retention settings](chat.md) allow. Only an owner who is a person can begin, confirm and end one, on screen.

Nobody but the owners is told. To everyone else something deleted looks deleted, and a hold lets nobody read more than before.

## Begin one

On the web, open **Legal holds**, choose **Begin legal hold**, and say whom or what it is on, and why. In a terminal you can see what it would take:

```sh
MEMBER=$(plumbline access members --only items.0.id)
plumbline holds begin "{\"member\":\"$MEMBER\"}" "Case 12"   # refused
plumbline holds list
```

It counts from that moment. What was deleted before cannot be brought back. Drafts, inboxes and other things that are only someone's own are not kept.

## Say that it is still needed

After 90 days, or the time you chose, a hold comes to every owner under **What needs you**. Say that it is still needed and why, or end it. Until someone answers, it stays.

```sh
plumbline holds confirm HOLD "The hearing is in March"   # refused
```

## Read what it kept

An [export](exports.md) of the organization with private conversations has it, in the folder `held-content`, with what was changed or deleted, when, and under which hold. Such an export needs a reason and is announced to everyone a day ahead. The announcement does not mention holds.

## End it

When you end a hold, what it kept is erased for good, unless another hold keeps it too. That there was one, who decided it and why, stays on record for owners. An organization with a hold cannot be deleted.

```sh
plumbline holds end HOLD "The case is closed"   # refused
```
