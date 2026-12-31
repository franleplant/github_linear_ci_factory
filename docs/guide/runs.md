# Runs

A run is one time that a workflow did its work, with every step, what it wrote, and what it cost.

The examples use this workflow. Its second step tells another service.

```toml
# publish.toml
name = "Publish"
on = [{ by_hand = true }]
may = { reach = ["shop.example.com"] }

[[steps]]
id = "build"
run = "make site"
keep = [{ path = "site/**" }]

[[steps]]
id = "tell"
call = { method = "POST", url = "https://shop.example.com/refresh" }
```

```sh
FLOW=$(plumbline workflows save --place team:core - --only id < publish.toml)
plumbline workflows turn-on $FLOW
RUN=$(plumbline workflows start $FLOW --only id)
```

## Look at one

`note` says in a sentence why a run is where it is. Each step has a position, counted from 0.

```sh
plumbline runs list --place team:core --open
plumbline runs get $RUN
plumbline runs get $RUN --only run.note
```

An agent can follow `plumbline://runs/get?run=RUN` and is told when it changes, as [Connect an agent](connect.md) shows.

## Read what a step wrote

Start at the first error, or search. Files that the step kept are listed with the date until which they are kept.

```sh
plumbline runs log $RUN 0 --at-error
plumbline runs log $RUN 0 --search "warning*"
plumbline runs files $RUN
```

## See what it made

The tickets, pull requests, messages and other things that the run made or changed. `new` says which of them were not there before. The run itself says what each step cost, in millionths of a dollar.

```sh
plumbline runs made $RUN
```

## Have an agent look at a failure

These workflows can take a run that failed and look into it. Start one with the run as its input.

```sh
plumbline runs helpers $RUN
```

To look yourself, [open a terminal](previews.md) where the step failed.

## Pause, resume, and cancel

While a run is paused, the machine of an agent in it holds still with all its files for up to two hours: no program on it moves, and its access to Plumbline does not work. `machine_until` in the answer says until when. If the run goes on by then, the agent goes on there. If not, or if the machine cannot hold still, what was not pushed is gone and the agent begins again on a new machine. Only machines with containers on Linux can hold still, and they take no other work in that place meanwhile. Every other step that is interrupted by a pause starts again when the run goes on.

An [emergency stop](agents.md) keeps no machine. Cancelling still runs the cleanup steps.

```sh
plumbline runs pause $RUN
plumbline runs resume $RUN
plumbline runs cancel $RUN
```

## Run it again

This makes a new run and leaves the first as it was. With `--from-failed`, steps that succeeded are not repeated.

```sh
AGAIN=$(plumbline runs rerun $RUN --from-failed --only id)
```

A new run goes by the workflow as it was then. If the workflow itself was wrong, change it and add `--changed`. Steps before the first one that you changed keep their results.

```sh
plumbline runs rerun $RUN --from-failed --changed
```

## When nobody knows whether a step happened

If the connection breaks after a request was sent, the other service may or may not have done it. Plumbline does not guess, and does not send it twice. The run waits for a person to say, signed in to Plumbline.

```toml
# tell.toml
name = "Tell the shop"
on = [{ by_hand = true }]
may = { reach = ["shop.example.com"] }

[[steps]]
id = "tell"
call = { method = "POST", url = "https://shop.example.com/refresh" }
```

```sh
TELL=$(plumbline workflows save --place team:core - --only id < tell.toml)
plumbline workflows turn-on $TELL
DOUBT=$(plumbline workflows start $TELL --only id)
plumbline runs get $DOUBT --only run.note
plumbline runs record-step $DOUBT 0 true   # refused, so do it on its page
```

If doing it twice does no harm, write `repeatable = true` in the step, and Plumbline tries again by itself.
