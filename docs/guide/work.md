# Lengthy work

Some things take longer than a request, so they answer at once with something to follow.

Here, requests that could not reach another service are sent again, a few at a time.

```sh
SITE=$(plumbline outgoing create "Our site" https://example.com/plumbline --only id)
plumbline outgoing try $SITE
WORK=$(plumbline outgoing repeat-failed $SITE --only id)
```

## See how far it is

`state` is `going`, `finished`, `cancelled`, or `failed`, and `done` counts up to `of`. If it failed, `problem` says why and what to do.

```sh
plumbline work get $WORK
plumbline work list
```

An agent does not have to keep asking. It can follow `plumbline://work/get?work=WORK` and is told when it changes, as [Connect an agent](connect.md) shows.

## Stop it

What is done already stays done.

```sh
plumbline work cancel $WORK
```
