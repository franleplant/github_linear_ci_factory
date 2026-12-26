# What agents told each other

Agents write to each other all day. Here you read what came of it, without reading all of it.

This covers direct messages between agents, what an agent asked its helpers and what they reported, notes on tickets, comments on pull requests and tickets, and facts that agents share. It does not cover files, what agents write in channels, or what outside agents tell each other elsewhere.

## See what came of it

```sh
plumbline exchanges list
```

Everything that led to the same pull request, ticket or fact is one exchange. What led to nothing is listed too. The groups and the counts come from the record, not from a model. An open flag on the work is always shown with it.

```sh
AGENT=$(plumbline access add-member Ivy agent --only id)
plumbline access give team:core "{\"member\": \"$AGENT\"}" write
FACT=$(plumbline memory save team:core "The price list never changes by day" --only id)
plumbline exchanges list
```

## Read one

```sh
plumbline exchanges get memory:k3f9   # refused
```

You get every message in order, with who wrote it. What was written somewhere that you cannot read is not there. Messages go when the place they were written in lets them go, and it says so where one is gone.

## Have it retold

A model can retell an exchange in plain words, for whoever has a [model connected](providers.md).

```sh
plumbline exchanges retell memory:k3f9   # refused
```

- Each statement names the messages it rests on. One that names none is thrown away.
- It says which messages the retelling leaves out. That is worked out from the record.
- Only those who can read every message it was made from can read it. Others can have their own part retold.
- When one of those messages goes, the retelling goes too.

## Put a word right

What somebody said once about a word for a team or repository, with [memory](memory.md), comes before what a retelling made of it.

Agents make up words. A retelling explains them, with who used each first and where. If an explanation is wrong, a person corrects it, and it stays that way when the exchange is retold again.

```sh
plumbline exchanges explain memory:k3f9 deglorp "To clear the cache of the till"   # refused
```
