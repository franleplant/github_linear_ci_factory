# Merge queue

A merge queue merges changes one after another, each tested exactly as it will land, so that a busy branch never breaks.

## Give a branch a queue

A rule of the repository does it, which a person sets or agrees to. Name the checks that have to pass.

```sh
plumbline code create web --visibility private
git clone $SERVER/git/acme/web
cd web
git commit --allow-empty -m "Begin"
git push origin HEAD:main
plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "queue": true, "checks": ["test"]}}' "Changes used to break each other"
# A person agrees to it in Plumbline, under Agents, Rules.
plumbline queue list
```

From now on `main` changes only through the queue.

## Queue a change

Give the commit you looked at. If there are newer ones, it is refused.

```toml
# hours.toml
opens = "08:00"
```

```sh
git checkout -b hours
cp ../hours.toml hours.toml
git add .
git commit -m "Open at eight"
git push origin HEAD:hours
PULL=$(plumbline pulls create web hours "Open at eight" --description "The shop opens at eight from May." --only pull.id)
HEAD=$(plumbline pulls get $PULL --only pull.head)
ENTRY=$(plumbline queue add $PULL $HEAD --only entry.id)
```

The queue puts each change on top of those ahead of it and tests that. What passes lands as it was tested. What fails leaves, with the reason, and those behind it are tested again without it.

```sh
plumbline queue get web
plumbline queue entry --pull $PULL
```

`why` says why an entry is where it is, and `expected` when it should merge.

An entry can be private: the fix of a vulnerability that nobody is told of yet. It has its place in line and says nothing else about itself. Someone who manages the repository can take it out like any other.

## When something is urgent

See what it would cost the others before you do it. A reason is kept for everyone to read.

```sh
plumbline queue preview $ENTRY --priority high
plumbline queue prioritize $ENTRY "The shop shows the wrong hours" --priority high
```

`--urgent` puts it ahead of everything. An entry passes only those with a lower priority, and each of them only so many times, so nobody waits forever.

## Stop for a while

A pause stops testing and merging. A freeze goes on testing and holds back only the merging, until the time you set.

```sh
plumbline queue pause web "The machines are being replaced"
plumbline queue resume web
UNTIL=$(date -d "30 days" +%s000)
plumbline queue freeze web $UNTIL "Nothing changes during the sale"
plumbline queue thaw web
```

An agent that manages the repository can do both too. What it stops goes on by itself after a day at most, and no agent can stop the same queue again within a day of that. A person can make a pause longer by pausing again while it lasts, let agents pause again before that day is over, and change how long an agent's pause can last in the settings.

```sh
plumbline queue let-agents-pause web   # refused, as a person has to confirm it
```

## Take one out

```sh
plumbline queue remove $ENTRY --reason "The hours are not decided yet"
plumbline queue history web
```

A change that failed too often is refused until its contents change. If the fault was elsewhere, such as in a machine, allow one more try. If tests that failed before were removed on purpose, accept that they are gone. Here neither is the case:

```sh
plumbline queue allow-try $PULL "The machine had no space left"   # refused, as it never failed
plumbline queue let-cases-go $PULL "They tested the old page"   # refused, as no test is missing
```

A check that a rule asks for has to come from a workflow that starts on `queue.testing`. If none does, the queue's page says so, and you can ask for yourself:

```sh
REPO=$(plumbline code repository web --only id)
plumbline checks given $REPO test
```

To see which checks there are to ask for, and how they went on some versions:

```sh
plumbline checks offered $REPO
plumbline checks of-versions $REPO main
```

## Tune it

```sh
plumbline rules propose queue.set '{"repo": "web", "most": 10, "wait_minutes": 5, "retries": 1}' "Many small changes arrive at once"
plumbline queue set web --most 10 --reason "Many small changes arrive at once"   # refused, as a person has to confirm it
plumbline queue measures web --days 30
```

How often a failed check is tried again decides what counts as passed, so these settings are rules. A person who manages the repository changes them on the queue's Settings tab, or agrees to a proposal under Agents, Rules.

The measures show how long merging took, how much failed and why, and what it cost.
