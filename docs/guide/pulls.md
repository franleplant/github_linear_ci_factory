# Pull requests

A pull request proposes the commits of a branch for another branch. It says what was asked, collects what people and agents think of it, and always says what is still missing before it can merge.

## Open one

Suppose the shop keeps its prices in this file.

```toml
# prices.toml
coffee = 12
tea = 9
```

```sh
plumbline code create shop
git clone $SERVER/git/acme/shop
cd shop
cp ../prices.toml prices.toml
git add .
git commit -m "Write down the prices"
git push origin HEAD:main
```

Someone wants to sell cakes, and pushes a branch that says so.

```toml
# cakes.toml
coffee = 12
tea = 9
cake = 15
```

```sh
git checkout -b cakes
cp ../cakes.toml prices.toml
git commit -a -m "Sell cakes"
git push origin HEAD:cakes
PULL=$(plumbline pulls create shop cakes "Sell cakes" --description "Customers ask for them every day." --only pull.id)
```

Say what was asked and what changes, so that whoever judges it does not have to guess. A ticket that says so is enough: link it with `--closes`, or write "Closes #k3f9" in the description, and it is done when this merges. A change can also come from a copy of the repository, with `--from-repo`.

```sh
plumbline pulls edit $PULL --title "Sell cakes in the shop"
plumbline pulls list --repo shop
plumbline pulls unready $PULL
plumbline pulls ready $PULL
```

A draft is not offered to anyone for review.

## Say what you were unsure of

An agent has to say this before its pull request can be reviewed, and a person can. What it assumed about what people want is shown first, with the criteria of its tickets that no evidence addresses.

```sh
plumbline pulls say-unsure $PULL --assumed "Cakes are sold whole" --least-sure "How the price is rounded" --tried "A file for each cake, which nobody would keep in order"
plumbline pulls settle-assumption $PULL --n 1 --correction "Cakes are sold by the slice"   # refused
```

A person confirms or corrects each assumption on screen, and the ticket then says so too. A correction becomes one of its acceptance criteria. The pull request waits on its author until there are new commits.

Where nothing shows that the change does what the tickets ask for, a person sends it back in one step and names which criteria have to be shown, from `unaddressed` of `pulls get`:

```sh
plumbline pulls have-shown $PULL "{\"ticket\": \"k3f9\", \"criterion\": \"1\"}"   # refused
```

What an agent names only when its work is over, as left or guessed, is in `at_end` of `pulls get`, for those who can see its run. Others read there that there is more (`hidden`). It is in the inbox of whoever merges too. A guess from there is settled by its words, and everyone who can read the pull request sees it from then on. If nobody could see it before the merge, the ticket says that something is left.

```sh
plumbline pulls settle-assumption $PULL --said "Cakes are never cut"   # refused
```

## See what is missing

`get` answers what everyone asks first. Under `needed` is each thing that is still missing, whose move it is, and what settles it.

```sh
plumbline pulls get $PULL
plumbline pulls checks $PULL
```

Checks run on what the target branch would be after the merge, not on the branch alone. A workflow gives a check for a pull request when it starts on `pull.tried`, which happens each time those files are ready. If the target has moved, ask for a new test.

```sh
plumbline pulls try-merge $PULL
```

## Read the change

Files are listed with the ones most worth reading first.

```sh
HEAD=$(plumbline pulls get $PULL --only pull.head)
plumbline pulls changes $PULL
plumbline pulls diff $PULL prices.toml
plumbline pulls commits $PULL
plumbline pulls versions $PULL
```

Each push makes a version. With `--since`, `changes` and `diff` show only what is new after a version you have read.

Mark a file as viewed to remember where you were. Only you see that, and the mark goes when the file changes.

```sh
FILE=$(plumbline pulls changes $PULL --only files.0.id_after)
plumbline pulls mark-viewed $PULL --path prices.toml --viewed --id $FILE
plumbline pulls viewed $PULL
```

## Ask for a review

Plumbline suggests people who know these files and are not too busy.

```sh
plumbline pulls suggest-reviewers $PULL
LIN=$(plumbline access add-member "Lin" agent --only id)
SHOP=$(plumbline code repository shop --only id)
plumbline access give repo:$SHOP "{\"member\": \"$LIN\"}" write
plumbline pulls ask-review $PULL "[{\"member\": \"$LIN\"}]"
```

Those who own the files it changes, by the file `.forge/owners` on the branch it goes into, are asked by themselves once it is not a draft. Each is asked once, so a request you take back stays back.

You can also ask a team. It can hand each review to the members who have the fewest waiting, and leave out those who should only be asked by name.

```sh
plumbline pulls set-team-reviews core 1 --skip $LIN
plumbline pulls team-reviews core
```

## Review

A review is about the exact commits you read, so it takes the last one. If there are newer ones, everyone sees that your review is about the older ones.

```sh
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
plumbline access add-token "Lin's work" $HASH --member $LIN
PLUMBLINE_TOKEN=$SECRET plumbline pulls remark $PULL $HEAD --text "Reads well."
PLUMBLINE_TOKEN=$SECRET plumbline pulls request-changes $PULL $HEAD --text "Fifteen is too much for a cake."
```

Nobody can approve what they worked on themselves.

```sh
plumbline pulls approve $PULL $HEAD   # refused
```

Reviews that wait for you are one list, the one that waited longest first: those asked of you, and those asked of a team you are in that nobody in it has given yet. Each says how much there is to read, and with `weight` how careful a look it needs: `low` if only documents and tests change, `high` if it touches critical code or files that decide how changes are judged, and why.

```sh
plumbline pulls list --waiting
```

Changes of agents that you answer for are in it too if they wait for a person and nobody was asked, or only an agent that has not come for hours. With `merges`, nothing is missing and it only waits for someone to merge it: with `pulls merge` if that says `at_once`, or with `queue add` if it says `through_queue`. With `doubtful`, read it first: a check `failed`, something is `left`, it rests on something `guessed`, or its agent said more than you can see (`hidden`). `pulls get` has the words. With `at_work`, its agent is not done yet and may still say so.

With `beside`, know of another change first, whose number is in `pull`. It builds on one that was `sent_back`, directly or further down, both change the `same_lines` and nobody has said which goes first, or they seem to be for the `same_wish`. With `somewhat_alike`, only the titles of their tickets are a little alike. With `beside_unseen`, there is such a change in a place that you cannot see. See [Overlapping work](overlaps.md) for how to say what goes first.


## Comment on lines

A comment can be about some lines, and suggest what they should be instead. It stays with the lines when the code around them moves.

```sh
THREAD=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls comment $PULL --text "Ten is what others ask." --on "{\"path\": \"prices.toml\", \"side\": \"after\", \"from\": 4, \"to\": 4, \"head\": \"$HEAD\"}" --suggestion "cake = 10" --only id)
plumbline pulls threads $PULL
```

When you review, keep comments as you read and send them all with your verdict. The author then hears of everything once. Until then only you see them, wherever you go on.

```sh
LINE="{\"path\": \"prices.toml\", \"side\": \"after\", \"from\": 4, \"to\": 4, \"head\": \"$HEAD\"}"
KEPT=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls keep-comment $PULL --on "$LINE" --text "Who asked for this?" --only comments.0.id)
PLUMBLINE_TOKEN=$SECRET plumbline pulls drop-comment $PULL --comment $KEPT
PLUMBLINE_TOKEN=$SECRET plumbline pulls keep-comment $PULL --on "$LINE" --text "Is this with tax?"
PLUMBLINE_TOKEN=$SECRET plumbline pulls kept-comments $PULL
PLUMBLINE_TOKEN=$SECRET plumbline pulls remark $PULL $HEAD --with-kept
```

Whoever has read everything already, such as an agent, can give all of it at once with `--comments`.

To reply, write in the conversation of the comment with `plumbline chat post`.

Take the suggestion with one command. It becomes a commit on the branch, and settles the comment.

```sh
plumbline pulls apply-suggestions $PULL $HEAD $THREAD
HEAD=$(plumbline pulls get $PULL --only pull.head)
plumbline pulls reopen-thread $PULL $THREAD
plumbline pulls resolve-thread $PULL $THREAD
```

What agents and programs write is folded away, so that the words of people come first. A person can show one of these comments to everyone, on screen.

```sh
plumbline pulls promote-comment $PULL $THREAD --on   # refused
```

## Ask an agent

An agent can settle a comment, what a reviewer asked for, a failed check, missing evidence, or conflicts. What it does comes back as new commits.

```sh
REQUEST=$(plumbline pulls hand-over $PULL $LIN "{\"comment\": \"$THREAD\"}" --note "Please check the price of tea too." --only id)
plumbline pulls requests $PULL
plumbline pulls take-back $PULL $REQUEST
```

An agent that runs in Plumbline begins on it by itself. You do not even have to ask when you request changes on what it made, as long as you have write access: it goes on with your words and your comments, on the same branch. If it stops without a new version or cannot begin, that is in the inbox of whoever asked. If you approve after all, take the request back, or finish the pull request, it stops. If you can only read there, whoever answers for the agent decides whether it begins. What it had left or taken for granted before stays on the pull request until it says that it does not hold any more. An agent that works elsewhere finds the request in its inbox, and if nothing came after a day, you hear that.

When you are asked to look again, `asked_before` has what you had asked for, how often, whether anything changed since, and which of your comments on lines nobody answered. Such a pull request stands under "Look closely", not with the small ones.

```sh
plumbline pulls list --waiting
```

## Settle conflicts

Meanwhile, coffee went up on the main branch, on the lines next to the cakes.

```toml
# coffee.toml
coffee = 12
tea = 11
```

```sh
git checkout main
cp ../coffee.toml prices.toml
git commit -a -m "Tea costs more"
git push origin HEAD:main
plumbline pulls conflicts $PULL
```

The answer has each file piece by piece, both sides, and the merged pull requests that caused it. Say what each file should have in it. `here` takes the pull request's version, and `there` the target's.

```sh
ONTO=$(plumbline pulls conflicts $PULL --only onto)
plumbline pulls settle-conflicts $PULL $HEAD $ONTO '[{"path": "prices.toml", "choice": {"text": "coffee = 12\ntea = 11\ncake = 10\n"}}]'
```

When nothing is in conflict, `catch-up` brings what is new on the target into the branch.

```sh
git commit --allow-empty -m "Open on Sundays"
git push origin HEAD:main
plumbline pulls catch-up $PULL
```

## Build on another one

A pull request can go into the branch of another one. Together they are a stack, and the lower one merges first.

```sh
git fetch origin cakes
git checkout -b tarts FETCH_HEAD
git commit --allow-empty -m "Sell tarts"
git push origin HEAD:tarts
TARTS=$(plumbline pulls create shop tarts "Sell tarts" --into cakes --description "They sell well elsewhere." --only pull.id)
plumbline pulls stack $TARTS
```

## Merge

```sh
HEAD=$(plumbline pulls get $PULL --only pull.head)
PLUMBLINE_TOKEN=$SECRET plumbline pulls approve $PULL $HEAD --text "Ten is fair."
plumbline pulls merge $PULL $HEAD
plumbline pulls history $PULL
```

`merge` is refused while something is missing, and says what. With `auto-merge` it happens by itself as soon as nothing is. A branch with a merge queue takes pull requests through the queue instead.

```sh
plumbline pulls auto-merge $TARTS --on=false
```

A review that no longer applies can be set aside, with a reason.

```sh
ASIDE=$(plumbline pulls get $TARTS --only pull.head)
REVIEW=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls request-changes $TARTS $ASIDE --text "Which tarts?" --only reviews.0.id)
plumbline pulls set-aside-review $TARTS $REVIEW "The menu says which."
```

Close what is not wanted. It can be reopened while its branch exists.

```sh
plumbline pulls close $TARTS
plumbline pulls reopen $TARTS
```

## Take it back

A revert is a pull request of its own. It takes back what this one did, and nothing that came after it.

If a later change altered the same lines, nothing is made, and the answer names the later changes and which goes first. The page of a merged pull request lists what was built on it since. Name the ticket that complained, and it is finished once the revert merges.

```sh
plumbline pulls revert $PULL "Nobody bought any cake."
```

### Find the change that brought a fault

For a ticket of the type `bug`, Plumbline names the last versions that reached people before it was reported, each with its changes. Those that share words with the ticket, or with what customers said about it, come first, with those words. That is a guess, so read the change before you take it back. Where a repository is deployed to no [production target](deployments.md#say-what-counts-as-production), its releases count. Where it has none of those either, you get what merged in the two weeks before. Each change also says what its author assumed because nobody had said, because that is often what was wrong.

```sh
FAULT=$(plumbline tickets create core "The cake is stale" --type bug --unrelated --only id)
plumbline tickets causes $FAULT
```

Say which one it was. Both pages show it, and whoever made the change hears of it, as does whoever answers for the agent that did:

```sh
plumbline tickets name-cause $FAULT $PULL
plumbline tickets brought-by $PULL
plumbline tickets name-cause $FAULT $PULL --not
```

Once a change brought a fault or is taken back, `brought-by` also names the other changes that rest on the same guess. They may be wrong in the same way. It compares the words of the guesses, so one that says the same in other words is not found.

You need not say it if you take the change back for that ticket: name it with `--closes`, and it follows from that. The quickest way to end a fault is to [roll back](deployments.md) the deployment. That takes back all that went out with it, and leaves it in the code.

## Clear away branches that are done

A branch is done once all that is on it has merged and nothing open builds on it. This lists each branch with the pull request it was last proposed with, and marks those as `done`.

```sh
plumbline pulls branches shop
```

On screen, the branches of a repository are in the same order: what is still open first, and what is done last, with one button to delete all of that.

To have it done by itself from now on, say so once for the repository. Protected branches stay, and so does a branch that something open goes into. The commits stay with the pull request.

```sh
plumbline code edit-repository shop --delete-merged
```

## What comes from outside

Commits by someone who is not trusted here run no checks with secrets, and no agent follows what they say, until a person has read them. A change to code owners, critical paths, or the definitions of checks needs the same. Only a person can say so, on screen.

```sh
plumbline pulls accept-content $TARTS $ASIDE   # refused
plumbline pulls accept-rules $TARTS $ASIDE   # refused
```

## Merge small changes without a person

A policy lets changes merge by themselves, within limits: which files, how many lines, what risk, by whom. There is none to begin with. It takes away nothing that the branch asks for. `try-unattended` says what a policy would have done with the latest pull requests that merged.

```sh
plumbline pulls try-unattended shop --policy '{"pattern": "main", "paths": ["*.toml"], "files": 1, "lines": 5}'
```

Until you turn it on, a policy only reports what it would let through. `why-unattended` says what keeps a pull request out.

```sh
plumbline rules propose pulls.set_unattended '{"repo": "shop", "policy": {"pattern": "main", "paths": ["*.toml"], "files": 1, "lines": 5}}' "Settings this small need nobody to read them"
# A person agrees to it in Plumbline, under Agents, Rules.
POLICY=$(plumbline pulls unattended shop --only items.0.id)
plumbline pulls why-unattended $TARTS
plumbline pulls set-unattended shop --id $POLICY --policy '{"pattern": "main", "mode": "on"}' --reason "It works"   # refused
plumbline pulls remove-unattended shop $POLICY "Not needed"   # refused
```

Only a person can set or end a policy, so a program [proposes](rules.md) it. With `"mode": "on"` it merges. It counts only while that person manages the repository.

## Say what the repository asks for

A repository can say what every pull request has to tell, with a file in `.forge/pull-requests` on the branch that changes go to. Each heading is a part of the description, and one marked `(required)` has to be filled in, by people and agents alike.

```markdown product.md
# Change to the shop
For anything that customers notice.

## What changes (required)
In plain words.

## How to undo it
```

```toml
# scones.toml
coffee = 12
tea = 9
scone = 8
```

```markdown scones.md
## What changes
The shop sells scones for 8.
```

```sh
git checkout main
git pull origin main
mkdir -p .forge/pull-requests
cp ../product.md .forge/pull-requests/product.md
git add .forge
git commit -m "Say what a change has to tell"
git push origin main
plumbline pulls templates shop
git checkout -b scones
cp ../scones.toml prices.toml
git commit -a -m "Sell scones"
git push origin scones
plumbline pulls create shop scones "Sell scones" --description "They are nice."   # refused
plumbline pulls create shop scones "Sell scones" --description - < scones.md
```

A refusal names the headings that are missing. A repository with several files lets whoever opens a pull request choose, with `--template` and the name of the file without its ending. A draft can leave parts out until it is ready, and a pull request that takes back another is never asked. A repository that only has `.github/pull_request_template.md` shows its parts too, and none has to be filled in unless it says `(required)`.
