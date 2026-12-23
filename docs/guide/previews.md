# Previews and terminals

A preview is a running copy of a change that people can try. A terminal is a shell where a step failed, to look into it.

## Have a preview for each change

A step with `preview` stays running and serves a page on a port. Whoever can see the place can open it, at an address of its own.

```toml
# preview.toml
name = "Preview"
on = [{ by_hand = true }]

[[steps]]
id = "show"
run = "make serve"
preview = { port = 3000, hours = 4 }
```

With `on = [{ event = "branch.moved" }]` every push makes one. The newest takes the place of the one before, and it goes when its pull request is closed.

```sh
FLOW=$(plumbline workflows save --place team:core - --only id < preview.toml)
plumbline workflows turn-on $FLOW
plumbline workflows start $FLOW
```

## A machine serves it

These are the calls of the runner program, as in [Machines](machines.md). It says when the page answers, and then holds lines open for visitors.

```sh
KEY=$(openssl rand -hex 32)
HASH=$(printf %s $KEY | openssl dgst -sha256 -r | cut -d " " -f 1)
MACHINE=$(plumbline machines add org "Build machine" $HASH --only id)
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
plumbline machines ready $MACHINE $KEY "$ATTEMPT"
plumbline machines line $MACHINE $KEY "$ATTEMPT"
```

## Visit it

```sh
plumbline previews list --place team:core
PREVIEW=$(plumbline previews list --place team:core --only items.0.id)
plumbline previews get $PREVIEW
plumbline previews enter $PREVIEW
```

In a browser, open it from its page. A program sends its access token to `/enter/YOUR_ORGANIZATION/PREVIEW` and follows where it is sent, keeping the cookie.

Previews need an address that is not part of Plumbline's own, because they run code that nobody has reviewed. Whoever runs the server sets it with `PREVIEW_URL`.

## Close it, and start it again

It closes by itself after its hours. Closing it earlier gives the machine back.

```sh
plumbline previews close $PREVIEW
plumbline previews start-again $PREVIEW
```

## Open a terminal where a step failed

It has the same image, code and files as the step, and none of its secrets. Who opened it, and what was typed and shown, stays on record.

```toml
# test.toml
name = "Test"
on = [{ by_hand = true }]

[[steps]]
id = "test"
run = "make test"
machines = "tests"
```

```sh
TESTS=$(plumbline machines add org "Test machine" $HASH --group tests --only id)
TEST=$(plumbline workflows save --place team:core - --only id < test.toml)
plumbline workflows turn-on $TEST
RUN=$(plumbline workflows start $TEST --only id)
FAILING=$(plumbline machines take $TESTS $KEY --only work.attempt)
plumbline machines finish $TESTS $KEY "$FAILING" false --note "A test failed."
TERMINAL=$(plumbline runs open-terminal $RUN 0 --minutes 20 --only id)
plumbline previews close $TERMINAL
```
