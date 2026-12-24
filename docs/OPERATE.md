# Running Plumbline yourself

Everything Plumbline does works on your own machines. It contacts nothing outside except what you connect: your mail server, model providers, other services your workflows call, and the public lists of known vulnerabilities, which `ADVISORIES=off` turns off. While it is installed, the packages it is built from are fetched.

`plumbline --help` explains every setting. Here is how to install it, keep it safe, and what to do when something breaks. `scripts/check.sh install` does most of this page with a new installation, so that the page stays true. `scripts/try_stranger.py` goes further with the first part: it copies the commands out of this page, word for word, and then has a bug repaired on what they installed. Both need Docker and only run when named, so name them after changing the images, the settings or this page.

## On one machine

You need Docker with Compose, 4 processors, 8 GB of memory, and a name that leads to the machine.

```sh
git clone https://github.com/franleplant/github_linear_ci_factory plumbline
cd plumbline/deploy
cp example.env .env        # then fill it in
mkdir -p backups && sudo chown 10001 backups
docker compose up --detach --build --wait
```

Then open the address you set as `PUBLIC_URL`. You create your account there, and your organization, which you own. Do it right away, because whoever comes first can. Without a mail server, the code to sign up with is printed: `docker compose logs server`. The certificate is made by itself if the machine can be reached from the internet. In a closed network, add `tls internal` to `deploy/Caddyfile`, or `tls` with the files of a certificate of your own.

Repositories are cloned over HTTPS, or over SSH at port 2222. Set `SSH_PORT` to change that.

### Room for code

Each server keeps a working copy of the repositories it serves, beside the file store. So on one machine code takes twice its size on the disk, also while a large repository is pushed for the first time: 20 GB for one of 10 GB. Without that room the push is refused, nothing is kept, and it can be sent again.

### Previews of changes

Previews run code that nobody has reviewed, so they need a domain that is not part of the one in `PUBLIC_URL`. Let every name under it, such as `*.previews.example`, lead to this machine, set `PREVIEW_URL=https://{}.previews.example` in `.env`, and take the example at the end of `deploy/Caddyfile` into use with a certificate for all those names. Everything else works without this.

### A machine for work

Workflows run on machines that you attach under Machines, which gives each a key. Use another machine than the server's, because workflows run other people's code. It needs Linux and Docker:

```sh
docker build -f deploy/Dockerfile --target runner -t plumbline-runner .
docker run --detach --restart unless-stopped --privileged --env RUNNER_KEY \
  --volume runner:/var/lib/plumbline-runner plumbline-runner \
  start --server https://plumbline.example.com --org acme --machine ID
```

`--privileged` lets it keep each step in a box of its own: a step sees neither the machine nor other steps. Without Docker, `cargo build --release -p runner` makes the program, and `runner --help` says what it needs. It also runs on macOS and Windows, without containers: read [Machines](guide/machines.md) first.

To look at Plumbline on a single computer first, set `PUBLIC_URL=http://localhost`, and add `--network host` to `docker run`, because only the computer itself is found under that name. Do not let others in like that: nothing is encrypted, and the work runs beside your data.

## So that no single machine matters

On one machine, losing it means going back to the last backup. In this form, nothing that was shown as saved is lost with any one machine:

- **Postgres on three machines**, where a commit counts once a second machine has it: `synchronous_standby_names = 'ANY 1 (one, two)'`. Something has to notice when the first one is gone and promote another, such as Patroni, or the service you rent it from. Give all of them in `DATABASE_URL`: `postgres://plumbline:PASSWORD@one,two,three/plumbline?target_session_attrs=read-write`.
- **Files in storage that keeps copies on several machines**, through the protocol of S3: `S3_BUCKET` and the settings after it. Garage with `replication_factor = 3` is one you can run yourself. Give each server the node on its own machine as `S3_ENDPOINT`, so that a server never depends on another machine for its files.
- **Two or more servers** behind something that spreads requests over them, with the same settings, the same `SECRETS_KEY`, and the same `signing-key` and `ssh-host-key` in their directory for files. None of them is special, and they keep nothing that others need. Give each its own `PEER_URL`, where the others reach it. Send each client to the same server while it is there, as `deploy/Caddyfile` does. Pages work without that, but ask more often.

`scripts/try_loss.py` sets this up with containers, and shows each step. It removes a machine with the leading database, a node for files and a server while people work, promotes the next database, and looks for everything that was answered.

## Is it healthy?

`GET /health` answers 200 while a server can be sent requests. It answers 503 when it cannot reach the database or is about to stop, and says how each part is:

```json
{ "release": "0.1.0", "ready": true, "stopping": false, "all_working": false,
  "parts": { "database": { "state": "working", "last_worked": 1798022849740 },
             "mail": { "state": "failing", "last_worked": 1798021000000 } } }
```

Each server speaks for itself, so ask every one. Watch `all_working`: a part that fails holds up only what depends on it. `stuck` means that a part began something more than 15 minutes ago and has not come back. Why a part fails is in what the server prints: `docker compose logs server`.

## Backing up

```sh
docker compose exec server plumbline backup --to /backups --keep 14
```

People go on working meanwhile. A backup holds the database as it was at one moment and every file it refers to. Files are shared between the backups in one directory, so a later one adds only what is new. Do this every day, for example with cron, and copy the directory to another place.

**Keep the keys apart from the backups.** They are not in them, because together they open every secret. Keep a copy of `.env`, and of `signing-key`, `ssh-host-key` and `server-key`:

```sh
docker compose exec -T server tar c -C plumbline-files --ignore-failed-read signing-key ssh-host-key server-key > keys.tar
```

Without `SECRETS_KEY`, the secrets of workflows have to be entered again. Without the others, commits are signed with a new key from then on, people who use SSH are warned that the server changed, and whoever gets web requests from Plumbline needs the new key to check them. With S3, `server-key` is in the bucket.

## Restoring

Into an empty installation, with the `.env` and `keys.tar` you kept:

```sh
docker compose up --detach --wait database
docker compose run --rm --no-deps server restore --from /backups/2026-12-23T094100Z
docker compose run --rm --no-deps -T --entrypoint tar server x -C plumbline-files < keys.tar
docker compose up --detach --wait
```

It refuses a backup that is damaged or not finished, and a database that is in use. It checks the history of every organization from its first entry. `plumbline check` does that at any time, and reads back every file. Mail and web requests that were waiting to be sent when the backup was made are sent again. Try this once before you need it.

## Upgrading

Make a backup first. Then:

```sh
git pull
docker compose build
docker compose up --detach --wait
```

A server that is told to stop takes nothing new, finishes what was begun for up to 30 seconds, and leaves. Then the new one starts. Requests that arrive in between wait at the proxy, so people see a pause and no failure. The proxy repeats a change whose connection was cut, which is safe because each has an `Idempotency-Key` and is done only once. Another proxy has to be told that, as `deploy/Caddyfile` does. Runs go on: machines and agents hold their work for longer than this takes, and report again when the server is back. Open pages connect again by themselves.

Servers of different releases never work at the same time, because an older one would drop what a newer one added. If you run several, start the new ones first: they get ready, wait until the last old one has stopped, and take over. There is no way back except the backup, because an older release refuses a database that a newer one has used.
