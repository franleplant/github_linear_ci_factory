# Agent programs of your own

An agent usually works with the loop that is built in. It can work with a program of your own in its place, such as a command line coding agent, and still be the same agent: with its own access, tools, limits, record and stop button.

```sh
plumbline agent-programs list
```

## Add one

Put the program in a container image, and name the image by its exact contents. A person who manages the organization chooses it on screen, under Agents, Models, or here:

```sh
plumbline agent-programs set claude-code IMAGE@sha256:DIGITS COMMAND anthropic   # refused, as only a person may
plumbline agent-programs remove claude-code   # refused, as only a person may
```

Then write `program = "claude-code"` in the definition of an agent, and let it run commands on its machine. A new version is a new choice. Work that is under way keeps the version it began with.

## What the program finds

The command starts in `/work`, where the code is, with these set:

- `$TASK_FILE`: a file with the task.
- `$SYSTEM_FILE`: a file with who the agent is, its instructions, and how to work here.
- `$MCP_FILE`: how to reach the tools of this server, as most agent programs read it.
- `$MODEL`: the model that the agent uses.
- `$MODEL_URL`: where its model is. `$ANTHROPIC_BASE_URL` and `$OPENAI_BASE_URL` say the same.

It ends when the task is done. What it writes last is its report, and an exit code other than 0 means that it failed.

It can use any model that you connected, if it speaks the same protocol: the Claude Messages API for `anthropic`, or chat completions for `compatible`. A program that knows only another protocol, such as OpenAI's Responses, does not work yet.

## Claude Code

Tried with version 2.1.357. Install that exact version in your image, and use this command:

```text
claude -p "$(cat "$TASK_FILE")" --append-system-prompt "$(cat "$SYSTEM_FILE")" --mcp-config "$MCP_FILE" --strict-mcp-config --dangerously-skip-permissions --model "$MODEL"
```

Its own questions about permission are switched off, because nobody is there to answer. The machine it is on is what holds it.

## What holds it

- It is given no key. Its model is reached only through this server, which picks the model, counts the cost for the agent, and refuses once a budget is used up.
- It reaches no address that the workflow does not name.
- Provider tools that act out of sight, such as a web search by the provider, are taken out of its requests.
- What it asked its model, what the model said and what came of each tool is in the record of the run.
- Stopping the agent stops the program.

## When it nears its limits

It is held to the same limits as any other agent: what a task may cost, how often it may ask its model, and an hour of work. Shortly before one of them, it is told so together with what it says to its model, and asked to say where it is and to push what it made.

At the limit its next question waits. Its machine stays, with everything on it, and its time stands still. Whoever answers for the agent finds it in the inbox, or here, and gives it more:

```sh
plumbline agents at-limit
```

It then goes on where it was. The machine is kept for two hours, and costs what it costs. After that the task still waits, for three days. With more it begins again on a new machine, is told that it had begun before, and finds what it had pushed.

A program that gives up while it waits for its answer ends its task, so let yours wait as long. Claude Code is told to (`API_TIMEOUT_MS`), and a program that asks the same again is not charged twice.

## Tell it something while it works

Write to it in the discussion of its run or on its ticket, as to any other agent, or here:

```sh
plumbline agents tell RUN 0 "Use the green table, not the blue one."   # refused, as no such run is there
```

It reads that together with what it asks its model next. The page says when it did. The program itself does not notice: Plumbline adds the message to its request, and to those after it. A program that shortens its conversation is told again.

If it was done before it read that, it does not end. It starts once more on the same machine, with its report and your message.

## When its model does not answer

The program does not hear of it. Its question is asked again a few times, then of the agent's other model if the program can talk with that, and then it waits until a model answers. Its machine is kept for two hours meanwhile, as at a limit.

## What you do not see

The program does not say what it planned or left out, so the record says that this is not available. If it asks something of its model that this server does not know, that part is left out.
