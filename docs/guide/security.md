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

## Answer a report

Whoever manages the repository can let someone in who knows that code. They can also say that nothing has to be fixed. The report stays private then too.

```sh
SAM=$(plumbline access me --only id)
plumbline security let-in $REPORT $SAM
plumbline security close-report $REPORT "The shop checks this when it packs the order."
plumbline security reopen-report $REPORT
```
