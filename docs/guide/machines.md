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

`runner --help` lists what it needs and its options. Give `team:core` or a repository in place of `org` to use the machine only for that.

The runner program comes with the source of Plumbline. On Linux, with Docker, make it once in a copy of the source:

```text
docker build -f deploy/Dockerfile --target runner -t plumbline-runner .
```

Then put `docker run --detach --restart unless-stopped --privileged --env RUNNER_KEY --volume runner:/var/lib/plumbline-runner plumbline-runner` in place of the word `runner` in the command above. `--privileged` lets it keep every step in a box of its own. Without Docker, `cargo build --release -p runner` makes the program.

## Ask for a kind of machine

Each machine says what it is when its runner program starts. A step names what it needs with `machines`, and how much with `size`.

```toml
# lamp.toml
name = "Build the lamp"
on = [{ by_hand = true }]

[[steps]]
id = "board"
run = "make board"
machines = "linux-arm64"
size = "medium"
```

These kinds are built in. The runner program runs on them, and every step has a container of its own there.

| `machines` | What it is |
|---|---|
| `linux-x86_64` | Linux on Intel and AMD processors |
| `linux-arm64` | Linux on Arm processors |

| `size` | Processors | Memory |
|---|---|---|
| `small`, if left out | 2 | 4 GB |
| `medium` | 4 | 8 GB |
| `large` | 8 | 16 GB |

A step that names no kind runs on any Linux machine. Where there are both processors, it is always `linux-x86_64`, so that it builds the same each time. It never gets a machine that is smaller than its size.

Any other kind is a group of your own machines. Name the group when you attach one, and ask for it in the same way, with `machines = "gpu"`.

```sh
plumbline machines add org "Render machine" $HASH --group gpu
```

A step that asks for what nobody here provides fails at once, and says what there is. The same happens to a step that waits, when the last machine that could do it is detached. A machine that is attached and only does not answer is waited for. So is the first machine, by steps that name no kind.

## Macs, Windows, and graphics processors

The runner program also runs on macOS and Windows. Their kinds are `macos-arm64`, `macos-x86_64` and `windows-x86_64`. There are no containers there, so commands run directly on the machine.

Nothing shuts such a command in. It can do whatever the user who started the runner can, use the machine's network, read the machine's key, and leave things behind for the next step. So give the runner a user of its own, on a machine that has nothing else, and attach it only to the place that needs it.

A workflow has to say where it runs commands directly, and a person who manages its place turns that on:

```toml
# app.toml
name = "Build the app"
on = [{ by_hand = true }]
may = { directly = ["macos-arm64"] }

[[steps]]
id = "app"
run = "xcodebuild -scheme Lamp build"
machines = "macos-arm64"
keep = [{ path = "build/**" }]
```

```sh
APP=$(plumbline workflows save --place team:core - --only id < app.toml)
plumbline workflows turn-on $APP   # refused, so do it on its page
```

These never run directly:

- Agents, previews and terminals.
- Runs about content from outside that nobody accepted.
- Steps with an `image` or `services`, because those are containers.

What a command reached is not known there. So after one, later steps of the run get no secrets, as if it had been connected to an unknown address.

Commands are read by `bash` on macOS and by PowerShell on Windows. `runner start --shell cmd` changes that. What you install on the machine is what steps have. A path in `cache` has to be inside the step's folder.

A container does not reach a graphics processor. On a Linux machine that has one, start the runner with `--directly yes` and attach it with a group. Workflows then ask for that group, and name it in `may.directly`:

```text
RUNNER_KEY=$KEY runner start --directly yes --server https://plumbline.example.com --org acme --machine $MACHINE
```

`cargo build --release -p runner` makes the program on each system.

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

Say what the machine is, at the start and whenever that changes. Say that it is still there once a minute, without `--is`. A runner that never says what it is gets steps of any size, but none that name a built-in kind. Add `"bare": true` if nothing shuts a command in there.

```sh
plumbline machines report $MACHINE $KEY --is '{"system": "linux", "processor": "x86_64", "processors": 8, "memory": 16000}'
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

An agent can also work with [a program of its own](agent_programs.md) in the container. That program finds its model at the step's way out, and never sees the key. Hand on what it asks, and look for the answer until it is there:

```sh
plumbline machines think $MACHINE $KEY "$ATTEMPT" '{"messages": []}'   # refused
plumbline machines thought $MACHINE $KEY "$ATTEMPT" 1   # refused
```

Say how it went. If the step was given to another machine in the meantime, `counted` is false and nothing changes.

```sh
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
```
