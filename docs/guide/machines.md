# Machines

Commands and agents run on machines. You can attach your own, also ones that the internet cannot reach.

## Attach one

The machine has a key that only it knows. Plumbline is given a fingerprint of the key, never the key.

```sh
KEY=$(openssl rand -hex 32)
HASH=$(printf %s $KEY | openssl dgst -sha256 -r | cut -d " " -f 1)
MACHINE=$(plumbline machines add org "Build machine" $HASH --only id)
plumbline machines list --place org
```

Then start the runner program on it. It asks for work, so nothing has to be able to connect to it.

```text
RUNNER_KEY=$KEY runner start --server https://plumbline.example.com --org acme --machine $MACHINE
```

`runner --help` lists what it needs and its options. Give `team:core` or a repository in place of `org` to use the machine only for that. Add `--group gpu` for steps that ask for `machines = "gpu"`.

## Detach one

What it was doing is given to another machine.

```sh
OLD=$(plumbline machines add org "Old machine" $HASH --only id)
plumbline machines remove $OLD
```

## Write your own runner

The runner program uses the calls below, and yours can too. They need the machine's key and no account. This is one step from start to end.

```toml
# build.toml
name = "Build"
on = [{ by_hand = true }]
may = { secrets = ["SHOP_KEY"] }

[[steps]]
id = "build"
run = "make"
secrets = ["SHOP_KEY"]
cache = [{ name = "objects", paths = ["objects"] }]
```

It uses a secret, so a person has to turn it on, signed in to Plumbline. An access token cannot.

```sh
openssl rand -hex 32 | plumbline secrets set team:core SHOP_KEY --value -
FLOW=$(plumbline workflows save --place team:core - --only id < build.toml)
plumbline workflows turn-on $FLOW   # refused, so do it on its page
plumbline workflows start $FLOW
```

Take a step. What comes back says what to run, and `attempt` names it in every later call.

```sh
plumbline machines waiting $MACHINE $KEY
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
```

Get what it needs:

```sh
plumbline machines secrets $MACHINE $KEY "$ATTEMPT"
plumbline machines cache $MACHINE $KEY "$ATTEMPT" objects 5f2c
```

While it runs, send what it writes, and renew before `hold_until`. Stop at once when `go_on` is false.

```sh
plumbline machines say $MACHINE $KEY "$ATTEMPT" 0 "Compiling"
plumbline machines renew $MACHINE $KEY "$ATTEMPT"
```

An agent's step has no command of its own. The agent thinks elsewhere and asks for one errand after another, such as reading a file or running a program. Ask what is next, do it in the step's container, and say what came of it. This step has a command, so it is refused here:

```sh
plumbline machines errand $MACHINE $KEY "$ATTEMPT"   # refused
plumbline machines errand-done $MACHINE $KEY "$ATTEMPT" 0 "All tests passed"   # refused
```

Say how it went. If the step was given to another machine in the meantime, `counted` is false and nothing changes.

```sh
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
```
