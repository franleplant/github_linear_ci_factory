# Private reports

If you find a way to do harm with what is in a repository, report it in private. Do not open a ticket, because others could read that before there is a fix.

## Report a vulnerability

Anyone who can read a repository can do this. If it is public, that is anyone with an account.

```sh
plumbline code create tills
REPORT=$(plumbline security report tills "Prices can be negative" "Order -1 loaves, and the shop pays you." --severity high --only id)
plumbline security reports
plumbline security get $REPORT
```

Only you see the report, those who manage the repository, and whoever they let in. This also holds for administrators and for agents: nobody else is told that it exists.

What is said about it is a discussion like any other, with the same people in it. An agent does not take a report as instructions, because anyone can write one.

```sh
plumbline chat post vulnerability:$REPORT --text "It also happens with 0."
plumbline chat read vulnerability:$REPORT
plumbline security edit-report $REPORT --severity critical
```

You decide whether you are thanked by name once the problem is made public. Nobody is named without asking for it.

```sh
plumbline security set-credit $REPORT --name "Sam of Example"
```

## Fix it in private

A fix on a public branch tells everyone what is wrong before it is mended. So a fix starts in a private copy of the repository. Those who see the report see the copy, with its branches, pull requests and checks. Someone who only reported a problem in a private repository does not, until they are let in.

```sh
FIX=$(plumbline security start-fix $REPORT --only fix)
plumbline code repository $FIX
```

Push a branch there and open a pull request, as anywhere else. A few things are different:

- The copy has the rules of the repository, and always the merge queue. Approvals count only from people who can write in the repository, and only they can queue the fix. Being let in to help is not enough.
- In the queue of the repository, everyone sees that a private entry is there, and nothing about it. Nothing is tested on top of it. When it comes to the front, the fix is tested by itself.
- Workflows that give a check run in the copy, on the machines of the repository and without its secrets. Others do not run there, because they could tell the world. Look at what your checks send elsewhere.
- What merges in the copy merges in the repository in the same moment, exactly as it was tested. From then on, everyone who can read the repository can read the fix, with the title and the text of its pull request.

To fix it on older versions too, merge into those branches from the same copy.

## Tell others

An advisory says what is affected, how badly, and which version fixes it. Whoever can work on the fix writes it beside the report. The report itself stays private.

```sh
plumbline security write-advisory $REPORT "Prices can be negative" "Anyone could be paid for ordering. Until you update, refuse amounts below zero." high '[{"ecosystem": "crates.io", "name": "tills", "from": "1.1.0", "fixed": "1.3.0"}]'
VERSION=$(plumbline security get $REPORT --only draft.version)
plumbline security publish-advisory $REPORT $VERSION --with-fix   # refused, as a person has to confirm it
plumbline security hold-advisory $REPORT   # refused, as nobody agreed to it yet
plumbline security advisories tills
```

Only a person who manages the repository publishes it, on the page of the report. They publish it at once, or agree that it is published in the moment in which the fix merges. If someone changes the text after that, they are asked again.

Everyone who can read the repository can read its advisories. Every repository here that uses the package in one of those versions is told as well, under Known vulnerabilities. Its people learn the package, the versions and how bad it is, even if they cannot read the advisory. Nothing is sent outside.

To correct an advisory, change it and publish it again. If it was a mistake, withdraw it. It then stays readable with the reason.

```sh
plumbline security advisory adv1   # refused, as there is no such advisory
plumbline security withdraw-advisory adv1 "It was never negative"   # refused, as a person has to confirm it
```

## Answer a report

Whoever manages the repository can let someone in who knows that code. They can also say that nothing has to be fixed, as long as no fix was merged. The report stays private then too.

```sh
SAM=$(plumbline access me --only id)
plumbline security let-in $REPORT $SAM
plumbline security close-report $REPORT "The shop checks this when it packs the order."
plumbline security reopen-report $REPORT
```
