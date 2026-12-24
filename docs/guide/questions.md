# Questions

A public repository can take questions and discussions. Anyone who is signed in can ask and answer, also from outside your organization, and everyone can read them.

## Take questions

Someone who manages the repository turns this on, and says what to know before asking:

```sh
plumbline code create kite --visibility public
plumbline questions set-place kite --open --about "Say which version you use."
plumbline questions place kite
```

## Ask and answer

Look first whether it was asked before. Answers are messages in the conversation of the question:

```sh
plumbline questions list kite --text start
QUESTION=$(plumbline questions ask kite "How do I start it?" "It says no." --only id)
REPLY=$(plumbline chat post topic:$QUESTION --text "Turn it on first." --only message.id)
plumbline questions mark-answer $QUESTION --message $REPLY
plumbline questions get $QUESTION
```

Whoever asked marks the answer, and so can everyone who can write to the repository. With `--kind discussion` it is something to talk about, which no single answer ends.

## Go on with it

A question that leads to work becomes a ticket. What someone from outside wrote stays marked as untrusted there, so agents do not take it for an instruction.

```sh
plumbline questions make-ticket $QUESTION core
plumbline questions rename $QUESTION "How do I start the kite?"
plumbline questions close $QUESTION "It is in the guide now"
plumbline questions reopen $QUESTION
```

## Keep order

Whoever manages the repository can hide a question, or lock it, so that only those who can write go on with it. `guide/moderation` says more, also about blocking someone.

```sh
plumbline moderation hide topic:$QUESTION off_topic
plumbline moderation show topic:$QUESTION
plumbline moderation lock topic:$QUESTION "Settled in the guide"
plumbline moderation unlock topic:$QUESTION
```
