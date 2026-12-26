# Memory

What was learned about a team's or repository's work is kept as short facts, so that nobody has to find it out twice. Agents get the facts that fit when they start on a ticket.

## Save what you learned

Search first. Correct what is there instead of saving it twice.

```sh
plumbline memory search team:core --text "test database"
FACT=$(plumbline memory save team:core "The test database must be reset by hand before each run." --only id)
```

Say where you learned it with `--source`, such as `ticket:k3f9`.

## Say what a word means

People and agents make up words for what they work on. Explain one once, with `--word`, and people see it wherever the word is used. Agents that start on a ticket with the word are told.

```sh
WORD=$(plumbline memory save team:core "A count that one of the two warehouses has not sent yet." --word "amber halo" --only id)
plumbline memory words
plumbline memory words --word "amber halo"
plumbline memory get $WORD
```

On screen, mark the word in any text and choose Where is this from. [Search](search.md) says who wrote it first.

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
