# Workflows

A workflow says what should happen when something else does: test every push, ask a person before a release, tell a team that something broke.

## Write one

A workflow is a short text. This one creates a ticket to tell people whenever a ticket is cancelled, and can also be started by hand.

```toml
# follow-up.toml
name = "Follow up on cancelled tickets"
about = "Creates a ticket to tell whoever was waiting."
on = [{ by_hand = true }, { event = "ticket.closed", when = "event.data.category == 'cancelled'" }]
inputs = [{ name = "what", default = "a cancelled ticket" }]
may = { write = ["team:core"] }

[[steps]]
id = "create"
act = { op = "tickets.create", input = { team = "core", title = "Tell whoever waited for {{ inputs.what }}" } }
```

`on` says what starts it: an event, a schedule, a web request, a person, or another workflow. `may` is the most it can do. Every step does one thing:

| Step | What it does |
|---|---|
| `run` | A command on a [machine](machines.md), of the kind and size that it asks for. |
| `agent` | Work for an agent. |
| `act` | Anything that can be done in Plumbline. |
| `ask` | A question for a person. |
| `call` | A request to another service. |
| `wait` | Waits for a time or an event. |
| `workflow` | Runs another workflow. |

Steps run one after the other unless `needs` says otherwise.

A step after a question runs whatever the answer is, unless it says under which one. Checking tells you where that is missing. Whoever is asked sees what the agents before the question found out.

```toml
# refund.toml
name = "Refund"
on = [{ by_hand = true }]
may = { write = ["team:core"] }

[[steps]]
id = "sure"
ask = { question = "Pay this back?", options = ["Pay it back", "Do not pay"] }

[[steps]]
id = "pay"
when = "steps.sure.output.answer == 'Pay it back'"
act = { op = "tickets.create", input = { team = "core", title = "Pay it back" } }
```

```sh
plumbline workflows check team:core - < refund.toml
```

## Check it, save it, and turn it on

Checking finds mistakes and says in words what the workflow could do. A new workflow does nothing until someone turns it on.

```sh
plumbline workflows check team:core - < follow-up.toml
FLOW=$(plumbline workflows save --place team:core - --only id < follow-up.toml)
plumbline workflows turn-on $FLOW
```

Whoever first turns it on is accountable for it, and it can never do more than they can. If they leave, someone else takes over:

```sh
plumbline workflows take-over $FLOW
```

To take over everything of someone at once, name them. Workflows that you may not take over stay as they are, and the answer says why. Grace here is new, so there is nothing to take over yet:

```sh
GRACE=$(plumbline access add-member "Grace" person --only id)
plumbline workflows take-over-all $GRACE
```

A program that changes workflows, such as an editor, can hand over the changed definition as data, and get the text back with comments and order kept:

```toml
# note.toml
# Tells the team.
name = "Tell"
on = [{ by_hand = true }]

[[steps]]
id = "tell"
act = { op = "tickets.create", input = { team = "core", title = "Look here" } }
```

```sh
plumbline workflows rewrite team:core - --definition '{"name": "Tell everyone", "on": [{"by_hand": true}], "steps": [{"id": "tell", "act": {"op": "tickets.create", "input": {"team": "core", "title": "Look here"}}}]}' < note.toml
```

Everything the text can have, with what it is for, is there as a JSON schema for editors and agents:

```sh
plumbline workflows language
```

## Start it by hand

```sh
RUN=$(plumbline workflows start $FLOW --inputs '{"what": "the new checkout"}' --only id)
plumbline runs get $RUN
```

[Runs](runs.md) shows how to follow a run, and what to do when one fails.

## Change it

Saving again makes a new version. Runs that have started keep the version they began with. To go back, save the older text again.

```sh
plumbline workflows save --workflow $FLOW - < follow-up.toml
plumbline workflows versions $FLOW
plumbline workflows get $FLOW --version 1
plumbline workflows list --place team:core
```

## Try it without doing it

This shows what a workflow would do for something that happened, or for a made-up event. Each step only says what it would do and cost. Nobody is asked a question: the test goes on as if the answer were the one it recommends, or else its first, so you see what comes after. The attempts are kept apart from its runs.

```sh
plumbline workflows past $FLOW
plumbline workflows try $FLOW --inputs '{"what": "the new checkout"}'
plumbline workflows tests $FLOW
```

## Have changes looked at first

With this on, a change to a workflow that is on waits until someone other than its author accepts it. The version before stays in force until then.

```toml
# follow-up-2.toml
name = "Follow up on cancelled tickets"
on = [{ by_hand = true }]
inputs = [{ name = "what", default = "a cancelled ticket" }]
may = { write = ["team:core"] }

[[steps]]
id = "create"
act = { op = "tickets.create", input = { team = "core", title = "Ask about {{ inputs.what }}" } }
```

```sh
plumbline workflows review $FLOW true
plumbline workflows save --workflow $FLOW - < follow-up-2.toml
plumbline workflows decline $FLOW 3
plumbline workflows review $FLOW false
```

## What agents and others change

A workflow never becomes a way to do more than you may. Each change to one that is on is kept with what whoever made it could do at that moment, and the workflow stays within that:

- If the workflow can do something that you may not, your change waits until a person who may do it accepts it. Several people can accept it together, each for their part. `waits.beyond` says what is still missing.
- Any agent that turned on or changed a workflow limits it from then on, to what that agent could do then and may do now. The workflow pauses with the agent. The person who answers for the agent is accountable for what it adds.
- A component brings its agents and limits to every workflow that uses it.
- What a run changes after it read something from outside always waits for a person.

The same holds for a workflow kept in a repository, by who pushed what is in it. Whoever wrote it on a branch counts, also when someone else merges it. Approving the pull request does not accept it: a person does that on the page of the workflow, which shows what they allow.

`workflows get` shows who that is, and what the text allows and does not happen, under `authors`. A person ends it by accepting the workflow as it stands, on its page. From then on, what that person may do at that moment is the limit. Someone who gets more access later has to accept again for the workflow to use it.

## Start from the files of a repository

Plumbline looks at the files and proposes a workflow that tests them. Nothing is saved until you save it.

```sh
REPO=$(plumbline code create shop --visibility private --only id)
plumbline workflows propose $REPO
```

## See what is broken

Each problem says since when a step fails, and in how many runs.

```sh
plumbline workflows problems --place team:core
```

## Hear what happens everywhere

A trigger hears what happens in the workflow's own place, or in the one that `place` names. With `everywhere = true` it hears what happens inside of that place too. For the organization that is every team, repository and channel, also those that are made later. For a team it is the teams inside it.

```toml
# greet.toml
name = "Say hello to new tickets"
on = [{ event = "ticket.created", everywhere = true }]

[[steps]]
id = "look"
act = { op = "tickets.get", input = { ticket = "{{ event.data.ticket }}" } }
```

```sh
plumbline workflows check org - < greet.toml
plumbline workflows save --place org - --only id < greet.toml
```

It hears only of places that everyone who can read the workflow can read too. Nothing says that something was left out, because that alone would tell that it happened. To hear a private team, name it in `place` and in `may.read`.

Each run can read the place that its event was in, and no other one. To change something there, the workflow still has to name the place in `may.write`. If an agent wrote the workflow, it hears only the places that this agent could read then, until a person accepts it.

If you leave `everywhere` out where it would make a difference, `workflows check` says so under `notes`.

## Start it from a label, or when main breaks

Some events say more under `event.about` than what happened, so that a condition can ask for exactly what you mean:

```toml
# labelled.toml
name = "Look at bugs"
on = [{ event = "ticket.labelled", when = "'bug' in event.about.new_labels" }]
may = { write = ["team:core"] }

[[steps]]
id = "ask"
act = { op = "chat.post", input = { conversation = "{{ event.subject }}", text = "Which version was it?" } }
```

- `ticket.labelled` comes when a ticket gets a label, also with a new ticket. `event.about.new_labels` has only the labels that are new, so later edits do not start it again.
- `check.finished` has `event.about.on_default_branch`, which is true if the check was about the newest version of the default branch. With `event.data.passed == false` it says that main is broken.

Checking a workflow lists under `lacks` each step that would be refused, because the workflow does not say that it may read or change that place, with the list of `may` that the place belongs in. It knows this only where a step names its place directly.

## Why did it start, or not?

Everything a workflow looked at is kept, with the run it started or the reason it did not. Ask for a workflow, or for one event by its position in the log.

```sh
plumbline workflows history $FLOW
plumbline workflows why 12
```

## Pause it

A paused workflow starts nothing, and keeps what it misses. After turning it on again, choose which of those to replay.

```sh
plumbline workflows pause $FLOW
TICKET=$(plumbline tickets create core "Payments fail" --only id)
plumbline tickets cancel $TICKET "Fixed by the bank"
MISSED=$(plumbline workflows history $FLOW --missed --only items.0.id)
plumbline workflows turn-on $FLOW
plumbline workflows replay $MISSED
```

## Let another service start it

The other service signs its requests with a [secret](secrets.md) that you share with it.

```toml
# deployed.toml
name = "Note each release"
on = [{ request = "deployed", signed_with = "SHOP" }]
may = { write = ["team:core"], secrets = ["SHOP"] }

[[steps]]
id = "note"
act = { op = "tickets.create", input = { team = "core", title = "Look at release {{ event.data.body.version }}" } }
```

It uses a secret, so a person has to turn it on, signed in to Plumbline. An access token cannot.

```sh
SHARED=$(openssl rand -hex 32)
printf %s $SHARED | plumbline secrets set team:core SHOP --value -
HOOK=$(plumbline workflows save --place team:core - --only id < deployed.toml)
plumbline workflows turn-on $HOOK   # refused, so do it on its page
```

It then sends `POST https://YOUR_SERVER/hooks/YOUR_ORGANIZATION/WORKFLOW/deployed`, with the signature in `X-Hub-Signature-256`. Services that already sign requests for GitHub work without changes. Try it yourself:

```sh
SIGNATURE=$(printf %s '{"version": "1.4"}' | openssl dgst -sha256 -hmac $SHARED -r | cut -d " " -f 1)
plumbline workflows receive $HOOK deployed '{"version": "1.4"}' $SIGNATURE
```

## Keep it with the code

A workflow can also live in a repository, in `.forge/workflows/`. What the main branch says is what runs, and a change is reviewed like any other.

```toml
# publish.toml
name = "Publish"
on = [{ event = "branch.moved" }]
may = { reach = ["shop.example.com"] }

[[steps]]
id = "refresh"
call = { method = "POST", url = "https://shop.example.com/refresh" }
```

```sh
WEB=$(plumbline code create web --visibility private --only id)
git clone $SERVER/git/acme/web
cd web
mkdir -p .forge/workflows
cp ../publish.toml .forge/workflows/publish.toml
git add .
git commit -m "Tell the shop about each change"
git push origin HEAD:main
```

This one may reach another service. A change that lets a workflow do more than before waits until a person who manages the repository accepts exactly that version, on the page of the workflow.

```sh
plumbline workflows in-code $WEB
PUBLISH=$(plumbline workflows in-code $WEB --only files.0.workflow)
VERSION=$(plumbline workflows in-code $WEB --only files.0.waits.version)
plumbline workflows accept $PUBLISH $VERSION   # refused, so do it on its page
```

## Let it publish what it reads in private

A run that read something in a restricted place cannot write where people see it who cannot read that place. Whoever manages the restricted place can allow it, for one workflow and one place to publish to. `outside` stands for services outside Plumbline.

```sh
plumbline workflows allow-publishing team:core $FLOW outside
plumbline workflows publishing team:core
plumbline workflows allow-publishing team:core $FLOW outside --allowed=false
```

## Remove it

Its runs stop. The record of what they did stays.

```sh
plumbline workflows remove $FLOW
```
