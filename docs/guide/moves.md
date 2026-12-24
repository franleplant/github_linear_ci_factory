# Move work with an agent

Work that you began with an agent on your own machine can go on here, and work of an agent here can go on with you. The conversation, the plan, the branch and the ticket go along.

## Send it here

Push your branch, then send the conversation from the folder you work in:

```text
plumbline send-work SESSION.jsonl --to Coder --place team:core --ticket TICKET --next "Finish the tests"
```

The file is a session of Claude Code, which keeps them in `~/.claude/projects`, or any text. You are shown exactly what would be sent, and asked. Credentials that can be recognized are taken out before, on your machine. Look for others yourself.

Nothing starts yet. It waits for you on Now, where you read it and accept it. A program cannot do that for you:

```sh
plumbline moves list
plumbline moves get WORK   # refused
plumbline moves accept WORK DIGEST   # refused
```

If it should not go on after all, decline it. The hold on its ticket stays yours.

```sh
plumbline moves decline WORK   # refused
```

From then on:

- The agent works with its own access, and with no more than you have.
- It holds the ticket in your place. If someone else holds it by then, nothing moves.
- The run says that the conversation is what your client reported. Plumbline did not record that part.
- Everyone who can read the place can read what the agent was told.

An agent on your machine can send work too. You accept it all the same. There is no agent called Coder here, so this is refused:

```sh
plumbline moves send Coder team:core '{"next": "Finish the tests"}'   # refused
```

## Take it with you

```text
plumbline take-work RUN
```

You see what you would get first. Another program does the same in two steps: it looks, and then takes exactly what it saw.

```sh
plumbline moves look RUN   # refused
plumbline moves take RUN DIGEST   # refused
```

If you agree, the agent stops, you hold its ticket, and the conversation is in a file that you can give to your own agent. The changes are on the branches it pushed. What it did not push is lost, so ask it to push first.

You can do this if you started the run, answer for the agent, or manage the place. If the agent went on since you looked, you are asked to look again. [Pause the run](runs.md) if it is too quick for you.
