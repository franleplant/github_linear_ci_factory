# Evidence

Evidence shows that a change does what it says. A claim is one sentence that can be true or false. Checks, proofs, recordings and reviews support it, and Plumbline works out from them how strongly.

In this example an agent, Ada, changes the prices of a shop, and Sam looks at what shows that it is right.

```sh
WEB=$(plumbline code create shop --only id)
ADA=$(plumbline access add-member "Ada" agent --only id)
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
plumbline access add-token "Ada's work" $HASH --member $ADA
plumbline access give repo:$WEB "{\"member\": \"$ADA\"}" write
plumbline access give team:core "{\"member\": \"$ADA\"}" write
BASE=$(plumbline code edit shop "Write down the prices" '[{"do": "add", "path": "prices.toml", "text": "coffee = 12\ntea = 9\n"}]' --only commit)
```

## Say what always holds

Someone who can write in the repository says what must be true of every version. A claim can be about certain files only.

```sh
ALWAYS=$(plumbline evidence add-claim --repo shop --text "No price is below zero" --paths prices.toml --only id)
plumbline evidence properties shop
```

## Say what a change does

Ada proposes a change and claims what it achieves:

```sh
NEXT=$(PLUMBLINE_TOKEN=$SECRET plumbline code edit shop "Tea pays for the new cups" '[{"do": "write", "path": "prices.toml", "text": "coffee = 12\ntea = 11\n"}]' --from $BASE --new-branch tea --only commit)
PULL=$(PLUMBLINE_TOKEN=$SECRET plumbline pulls create shop tea "Tea pays for the new cups" --description "The cups cost more than we thought." --unsure '{"assumed": ["Only tea gets dearer"], "least_sure": ["Whether people buy less then"]}' --only pull.id)
CLAIM=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence add-claim --on pull:$PULL --text "Two teas cost 22" --only id)
```

## Hand in what a tool said

What a [workflow](workflows.md) keeps is read by itself. From anywhere else, upload what the tool wrote and say which tool it was. You never say how strong it is.

```xml
<!-- tests.xml -->
<testsuite name="prices">
  <testcase name="two teas cost 22" time="0.02"/>
  <testcase name="no price is below zero" time="0.01"/>
  <testcase name="cups are counted" time="0.01"><failure message="expected 40, got 39"/></testcase>
</testsuite>
```

```sh
FILE=$(PLUMBLINE_TOKEN=$SECRET plumbline files put tests.xml - --only id < tests.xml)
REPORT=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence submit shop $NEXT junit $FILE --from "Ada's machine" --only id)
plumbline evidence list shop --commit $NEXT
plumbline evidence results $REPORT
plumbline evidence get $REPORT.0
```

Most test programs can write `junit`. Coverage, mutation tests, security scans, benchmarks, proofs from Lean, and model checks from Kani and TLC are read as their tools write them. For anything else, such as a recording, there is a format of our own, `evidence`.

Handed in like this, it is shown as reported. It counts once the repository says whose word it takes. That decides what can be merged, so a person confirms it with their own sign-in:

```sh
plumbline evidence policy shop
plumbline evidence set-policy shop "{\"trusted\": [{\"member\": \"$ADA\"}], \"retries_count\": true, \"matches_accepted\": true, \"warnings_accepted\": true}" "So that nobody has to read a passing test"   # refused
```

## See a recording without playing it

Agents cannot play a video, and not everyone can. So a still picture is taken of each step in a recording, at the moment its caption ends, and comes with what happens there. Over MCP an agent sees the pictures themselves.

```sh
FILM='{"evidence": 1, "tool": "film", "results": [{"name": "Ada pays", "kind": "video", "ended": "passed", "recording": {"scene": "pay", "file": "pay.mp4", "length": 9000, "captions": [{"at": 0, "text": "Ada chooses two teas"}, {"at": 4000, "text": "Ada pays 22"}], "account": "Ada buys two teas and pays 22."}}]}'
STEPS=$(printf %s "$FILM" | PLUMBLINE_TOKEN=$SECRET plumbline files put film.json - --only id)
SEEN=$(PLUMBLINE_TOKEN=$SECRET plumbline evidence submit shop $NEXT evidence $STEPS --only id)
plumbline evidence pictures $SEEN.0
```

The video itself was not handed in here, so this shows only the words. Screenshots work the same way. For everything else, `evidence get` has the results and failing cases as data.

## Say which check shows what

A check says something in the language of its tool. Ada links it to the claim and says what it states in plain words. Then someone else compares the two.

```sh
CHECK="JUnit/two teas cost 22"
PLUMBLINE_TOKEN=$SECRET plumbline evidence link shop $CLAIM "$CHECK" "One order of two teas costs 22."
plumbline evidence view pull:$PULL
plumbline evidence accept-match pull:$PULL $CLAIM "$CHECK"
```

For a list of changes, ask for all of them at once. It says how many claims each makes, how many are supported or fail, and how many checks it weakens:

```sh
plumbline evidence brief pull:$PULL
```

Whoever made the change cannot accept that. If you were wrong, take it back, or remove the link.

```sh
plumbline evidence take-back-match shop $CLAIM "$CHECK"
plumbline evidence unlink shop $CLAIM "$CHECK"
```

## See whether a test would notice

A test can pass and still show nothing, because it passes without the change as well. For the changes of agents this is found out by itself, two quiet minutes after a new version or a new link. For any other, try the tests that the claims rest on once more, on the code from before the change. Only the step that ran them runs again, as a test that sets nothing else off, and it runs with the test files of the change and all other files as they were.

```sh
PLUMBLINE_TOKEN=$SECRET plumbline evidence try-without pull:$PULL   # refused
```

Here nothing ran in a workflow, so there is nothing to try. Otherwise `evidence view` says beside each check whether it passes, fails or cannot run without the change. If the same test, with the same text, passed on the version before, that is known without trying. Tests in the same file as the code cannot be told apart from it.

A claim that rests only on tests that pass without the change stays supported, but it does not count as good until someone accepts that the test fits the claim.

## Say what you could not show

Sometimes a claim is right and nothing shows it yet. Whoever made the change says so, with the reason. Reviewers see it on the claim, which stays unsupported. Without a claim, it is about the recording from before and after.

```sh
PLUMBLINE_TOKEN=$SECRET plumbline evidence not-shown pull:$PULL --claim $CLAIM --why "The tests do not reach the till yet."
PLUMBLINE_TOKEN=$SECRET plumbline evidence not-shown pull:$PULL --claim $CLAIM --undo
```

An agent that changes code is held to this. When it says that it is done, Plumbline looks at each acceptance criterion of the tickets its pull request closes. For each it needs a check that ran on this version and passed, or a word on why there is none. If files that decide how something looks changed, the same goes for a recording from before and after. What it leaves out all the same stands in the outcome of its work.

## Look for yourself

You can examine a claim yourself. That counts as a review, and not as more. Or you ask someone for something stronger.

```sh
plumbline evidence review-claim pull:$PULL $CLAIM --holds --why "I ordered two teas and paid 22."
plumbline evidence ask shop $CLAIM tested "Show it for more than one order." --assignee $ADA --on pull:$PULL
plumbline evidence stop-asking shop $CLAIM
plumbline evidence claim-history $CLAIM --repo shop
```

What was handed in and failed does not count against a claim by itself. Look at it, and take it as true if it is:

```sh
plumbline evidence link shop $CLAIM "JUnit/cups are counted" "There are 40 cups after two teas."
plumbline evidence accept-report shop $CLAIM $REPORT.2
```

When something failed, open a ticket from it. It holds how to see the failure again.

```sh
plumbline evidence open-ticket $REPORT.2 core
plumbline evidence repeat $REPORT.2   # refused
```

What came from a run can be repeated. This was handed in, so only Ada can make it again.

## See who stands behind a test that stops you

Anyone can add a test, an agent too, and it can then stop others. When one fails on a change, you see what added it, who wrote it, the claim it is for, and which person accepted that. If it is for no claim, or no person accepted it, it says so.

```sh
plumbline evidence failing-tests pull:$PULL
```

If it should not stop you, ask. The question goes to the pull request that added the test. Nothing failed here, so there is nothing to ask about:

```sh
plumbline evidence question-test pull:$PULL "JUnit/cups are counted" "Do we still count cups?"   # refused
```

## Point at the code that matters

A change shows the code most worth reading first. Add a piece, or take one away. Everyone sees who did it and why.

```sh
plumbline evidence pick-code pull:$PULL prices.toml --shown --why "The one number that changes."
```

## Accept a weaker check

If a change removes a test or makes a check look at less, a warning says so, with the old and the new text. A person who did not make the change accepts it with a reason, or asks for it to be put back. There is no such warning here:

```sh
plumbline evidence accept-warning pull:$PULL k3f9a "The test moved to another file."   # refused
```

## Everything about a ticket or a run

```sh
TICKET=$(plumbline tickets create core "Pay for the new cups" --only id)
plumbline evidence about ticket:$TICKET
```

A repository can show a tool's results on a page of its own, from `.forge/views`:

```sh
plumbline evidence custom-view $REPORT.0
```

## See what needs a look

For every repository you can read, this names what always held and now fails, became weaker or is no longer checked, the open pull requests that would make something worse, and how many changes merged in the last week without claiming anything:

```sh
plumbline evidence overview
```

## Change your mind about a claim

```sh
plumbline evidence edit-claim shop $ALWAYS --text "Every price is above zero"
plumbline evidence dispute-claim shop $CLAIM "Nobody orders two teas."
plumbline evidence dispute-claim shop $CLAIM "They do." --undo
PLUMBLINE_TOKEN=$SECRET plumbline evidence withdraw-claim shop $CLAIM "It is clear from the number."
```
