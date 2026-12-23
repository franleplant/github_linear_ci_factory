# Pull requests

A pull request proposes a change to a branch, and keeps together what it is for, what others think of it, and what it still needs.

## Propose a change

Push a branch, then say what was asked and what changes. If there is a ticket for it, link that, and it is done when the change merges.

```toml
# hours.toml
opens = "08:00"
```

```sh
WEB=$(plumbline code create web --visibility private --only id)
TICKET=$(plumbline tickets create core "Write down when we open" --only id)
git clone $SERVER/git/acme/web
cd web
git commit --allow-empty -m "Begin"
git push origin HEAD:main
git checkout -b hours
cp ../hours.toml hours.toml
git add .
git commit -m "Open at eight"
git push origin HEAD:hours
PULL=$(plumbline pulls create web hours "Open at eight" --description "The shop opens at eight from May." --closes $TICKET --only pull.id)
```

Start with `--draft` if it is not ready to be looked at. This one becomes a draft for a moment:

```sh
plumbline pulls unready $PULL
plumbline pulls ready $PULL
```

Say it better, or change where it goes. What you leave out stays.

```sh
plumbline pulls edit $PULL --title "Open at eight from May"
```

## See where it stands

`needed` in the answer lists all that is missing, and who can do something about it. When it is empty, the pull request can merge.

```sh
plumbline pulls get $PULL
plumbline pulls list --repo web
```

Each push makes a new version, and the ones before stay.

```sh
plumbline pulls versions $PULL
plumbline pulls commits $PULL
```

Read what it changes, most worth reading first, and then one file. `since` shows only what is new after a version you have seen.

```sh
plumbline pulls changes $PULL
plumbline pulls diff $PULL hours.toml
plumbline pulls checks $PULL
plumbline pulls history $PULL
```

Mark a file when you have read it. The mark is for you alone, and goes when the file changes.

```sh
FILE=$(plumbline pulls changes $PULL --only files.0.id_after)
plumbline pulls mark-viewed $PULL hours.toml true --id $FILE
plumbline pulls viewed $PULL
```

## Review

Not sure whom to ask? This names people who know the files and have time:

```sh
plumbline pulls suggest-reviewers $PULL
```

Ask people, agents, or a whole team:

```sh
plumbline pulls ask-review $PULL --who '[{"team": "core"}]'
```

A team can hand each request to those of its members who have the fewest waiting:

```sh
plumbline pulls set-team-reviews core 1 --input '{"skip": []}'
plumbline pulls team-reviews core
```

A review is about the commit you looked at, so give that one. If someone pushes while you read, nothing you say covers what you have not seen.

```sh
HEAD=$(plumbline pulls get $PULL --only pull.head)
plumbline pulls remark $PULL $HEAD --text "Is this for every shop?"
plumbline pulls request-changes $PULL $HEAD --text "Please also say when we close."
plumbline pulls approve $PULL $HEAD --text "Good now."   # refused, as this is your own
```

An approval comes from someone else, who can write to the repository and did not work on the change. The rules of a [repository](code.md) say how many are needed.

While something is still missing, you can already say that it should merge as soon as nothing is. You can take that back.

```sh
plumbline pulls auto-merge $PULL true
plumbline pulls auto-merge $PULL false
```

When a review no longer applies, set it aside and say why. It stays on record.

```sh
REVIEW=$(plumbline pulls get $PULL --only reviews.1.id)
plumbline pulls set-aside-review $PULL $REVIEW "We close at the same time as before."
```

## Let an agent settle it

An agent that can write to the repository can take care of what a reviewer asked for, a check that failed, missing evidence, or conflicts. What it does comes back as new commits, which are reviewed like any other.

```sh
ADA=$(plumbline access add-member "Ada" agent --only id)
plumbline access give repo:$WEB "{\"member\": \"$ADA\"}" write
plumbline pulls hand-over $PULL $ADA '"everything"' --note "The closing time is on the door."
REQUEST=$(plumbline pulls requests $PULL --only requests.0.id)
plumbline pulls take-back $PULL $REQUEST
```

## What a person has to accept

Two things wait for a person with their own sign-in, and count for exactly the commits they read. Commits that come from outside the organization are kept away from secrets until someone accepts them. A change to the rules themselves, such as who owns a part of the code or what a check does, needs someone who manages the repository.

```sh
plumbline pulls accept-content $PULL $HEAD   # refused, as only a person can do this
plumbline pulls accept-rules $PULL $HEAD   # refused, as only a person can do this
```

## Merge

First see whether it still fits the newest version of the branch it goes into. Checks then run on the two together.

```sh
plumbline pulls try-merge $PULL
```

Merge it:

```sh
plumbline pulls merge $PULL $HEAD
```

Pull requests can build on each other. This shows them in the order in which they have to merge:

```sh
plumbline pulls stack $PULL
```

A busy branch can have a [merge queue](queue.md), and then changes reach it only through that.

If you change your mind, close it. You can open it again while its branch is there.

```sh
git checkout -b later
git commit --allow-empty -m "Open on Sundays"
git push origin HEAD:later
SUNDAYS=$(plumbline pulls create web later "Open on Sundays" --description "The shop also opens on Sundays." --draft --only pull.id)
plumbline pulls close $SUNDAYS
plumbline pulls reopen $SUNDAYS
```

## When two changes do not fit together

Someone else began before the change above was merged, and wrote another hour into the same line.

```toml
# early.toml
opens = "07:00"
```

```sh
git checkout -b early HEAD~2
cp ../early.toml hours.toml
git add .
git commit -m "Open at seven"
git push origin HEAD:early
EARLY=$(plumbline pulls create web early "Open at seven" --description "The bakery opens at seven." --only pull.id)
plumbline pulls conflicts $EARLY
```

You see both sides, and which merged pull request the other one comes from. Decide for each file: `here` for the pull request's version, `there` for the one on the target branch, or the whole text anew.

```sh
HERE=$(plumbline pulls conflicts $EARLY --only head)
THERE=$(plumbline pulls conflicts $EARLY --only onto)
plumbline pulls settle-conflicts $EARLY $HERE $THERE '[{"path": "hours.toml", "choice": "here"}]'
```

If nothing is in conflict and the target branch has only moved on, take in what is new:

```sh
plumbline pulls catch-up $SUNDAYS
```

## Take a change back

This opens a pull request that undoes what a merged one did, and nothing that came after it.

```sh
plumbline pulls revert $PULL "The shop opens at nine after all."
```
