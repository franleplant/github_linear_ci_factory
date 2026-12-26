# Overlapping work

Work in progress overlaps when two [tickets](tickets.md), runs or open [pull requests](pulls.md) change the same code, or seem to ask for the same thing.

Plumbline notices it from the changes that were pushed, before they meet as a merge conflict. Whoever works on either side is told, and an agent that begins on a ticket reads about it first. It stops nobody.

## See what overlaps

```sh
ONE=$(plumbline tickets create core "Send receipts by email" --unrelated --only id)
TWO=$(plumbline tickets create core "Send receipts by email" --unrelated --only id)
plumbline tickets claim $ONE
plumbline tickets claim $TWO
plumbline overlaps list ticket:$ONE
```

`code` names the files and lines that both change. `alike` says how alike the titles are, in percent, and is only a suggestion. Each comes with who does the other work and what they have done so far. `hidden` counts other work in places that you cannot see, and says nothing more about it. Private work is not counted.

Changes are compared when they are pushed to a branch named after a ticket, by a run, or for a pull request. Changes to the same lines overlap, and changes to lines right beside each other too.

## Say how both go on

Say which goes in first, link the two, put one off until a day, or say that both go on as they are. Whoever works on either side is told, and it is not raised again unless more overlaps.

```sh
OVERLAP=$(plumbline overlaps list ticket:$ONE --only items.0.id)
plumbline overlaps settle $OVERLAP go_on
```

With `one_first`, say in `--waits` which of the two waits, such as `ticket:$TWO`. Its pull requests cannot merge before those of the other, and once that has merged they are brought in step by whoever works on them. You can let a piece of work wait if you may change it.

When one of two that seem to ask for the same thing is finished, whoever goes on with the other is told, and `done` says so.

An agent that begins a ticket reads whether something like it was done before.

On **Now**, whoever answers for one of the agents sees proposed changes to the same lines before the first of them merges, and tickets with nearly the same title that two of them work on. One click settles either.

With `put_off`, say which `--ticket` waits, and `--until` when. Whoever has it gives it back, and what was made is kept.
