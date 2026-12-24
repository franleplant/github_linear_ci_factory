# Decisions

A question with a few options, a recommendation, and a record of who answered. Agents and workflows ask this way when something is not theirs to decide, and people can too.

## Ask

```sh
TICKET=$(plumbline tickets create core "Choose the color of the logo" --only id)
ASKED=$(plumbline decisions ask ticket:$TICKET "Which color?" '[{"label": "Blue", "consequence": "As on the old signs"}, {"label": "Green", "consequence": "New signs for every shop"}]' --recommended 0 --only id)
plumbline decisions get $ASKED
```

Say what each option means for whoever is asked, because they may read nothing else. The question appears in that conversation, and reaches those named in `--ask`. With nobody named, anyone who can write there may answer.

Give a `--deadline` when the work cannot wait. With `--on-silence` you say what happens if nobody answers: `"wait"`, `"stop"`, or `{"take": 0}` for an option that is safe to take. No answer never counts as an approval.

## Answer

```sh
plumbline decisions list --mine
plumbline decisions answer $ASKED 0 --comment "The shops cannot replace their signs this year"
plumbline decisions list --about ticket:$TICKET
```

An answer is final, so that everyone can rely on it. To decide differently, ask again and name the old one.

```sh
AGAIN=$(plumbline decisions ask ticket:$TICKET "Which color, now that the signs are paid for?" '[{"label": "Blue"}, {"label": "Green"}]' --instead-of $ASKED --only id)
plumbline decisions withdraw $AGAIN
```

## Answer several at once

If several ask the same, with the same options, in the same place, and about the same kind of thing, [Now](home.md) shows them as one question, with everyone who asks and what each will do. `same` in `home show` lists them. One answer settles all that you name:

```sh
ONE=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
TWO=$(plumbline decisions ask ticket:$TICKET "May I order paint?" '[{"label": "Yes"}, {"label": "No"}]' --only id)
plumbline decisions answer-together --option 0 --decisions $ONE --decisions $TWO
```

Leave one out to answer it separately. A question that approves something, or that needs a person to confirm who they are, is never put together with others.

## In a workflow

A step with `ask` puts its question in the discussion of the run and waits. The next steps can use the answer.

```toml
[[steps]]
id = "ship"
ask = { question = "Ship version 12 to customers?", options = ["Ship", "Hold"], recommend = "Hold", hours = 24 }
```

Without an answer within 24 hours the step fails. When the run is stopped, the question is withdrawn. [Workflows](workflows.md) has more about steps.
