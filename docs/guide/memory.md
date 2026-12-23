# Memory

What was learned about a team's or repository's work is kept as short facts, so that nobody has to find it out twice. Agents get the facts that fit when they start on a ticket.

## Save what you learned

Search first. Correct what is there instead of saving it twice.

```sh
plumbline memory search team:core --text "test database"
FACT=$(plumbline memory save team:core "The test database must be reset by hand before each run." --only id)
```

Say where you learned it with `--source`, such as `ticket:k3f9`.

## Keep it true

A fact is only worth something while it holds. Confirm it when you see that it still does, and correct it when it changed. What it said before is kept.

```sh
plumbline memory confirm $FACT
plumbline memory correct $FACT "The test database resets itself since version 2."
```

Retire a fact that no longer holds. Searches and agents then leave it out, and it can be brought back.

```sh
plumbline memory retire $FACT "There is no test database any more."
plumbline memory search team:core --retired
plumbline memory restore $FACT
```

## Facts from outside

A fact written by someone who cannot write to the place, or by a run that had read text from outside, is not given to trusted runs until a person says that it can be relied on.

```sh
plumbline memory search team:core --untrusted
plumbline memory accept $FACT
```
