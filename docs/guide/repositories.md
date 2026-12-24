# Look after repositories

Rename, open, copy, move, close and delete repositories, and keep them in step with other Git hosts.

```sh
WEB=$(plumbline code create web --visibility private --only id)
plumbline code edit web "Begin" '[{"do": "add", "path": "index.html", "text": "Welcome\n"}]'
```

## Rename

Links and Git addresses with the old name go on working.

```sh
plumbline code edit-repository web --name website --description "What visitors see"
```

## Open it to others

First see what would happen: who could read it, which copies there are, and whether passwords are in its history. What others copied while it was open stays with them.

```sh
plumbline code if-visibility website organization
plumbline code set-visibility website organization website
```

## Begin with another one

A new repository can begin with what another one has: its files, rules, workflows and labels, and none of its history. First see what that is.

```sh
plumbline tickets set-labels $WEB '[{"name": "slow", "about": "Takes more than a second."}]'
plumbline tickets labels --repo $WEB
plumbline code template website
plumbline code create intranet --template website --visibility private
```

A workflow that can do more than look at its own repository waits there until a person accepts it, as any new one does. Only a person can bring rules along. An agent leaves them out with `--without-rules`, and proposes them afterwards. Secrets keep their values to themselves, so a workflow that needs one waits until someone gives it.

## Copy it

A fork is a copy that you manage. Change it as you like and propose changes back with a [pull request](pulls.md).

```sh
plumbline code fork website --name my-website
plumbline code forks website
```

Later, see how far it is behind, and bring what is new:

```sh
FIRST=$(plumbline code commits website --only items.0.id)
plumbline code edit website "Greet everyone" '[{"do": "write", "path": "index.html", "text": "Welcome, everyone\n"}]' --from $FIRST
plumbline code compare-fork my-website
plumbline code sync-fork my-website
```

## Keep it in step with another host

With `from`, the other host decides, and its branches come here. With `to`, what changes here is sent there.

```sh
plumbline code set-mirror my-website to https://git.example.com/acme/website.git --user sam --secret TOKEN-FROM-THERE
plumbline code mirrors my-website
plumbline code mirror-now my-website to
plumbline code stop-mirror my-website to
```

## Give it to another organization

A person who manages the repository makes a code that works for 7 days. Whoever uses it in the other organization has the code, branches, releases and rules from then on, and old addresses lead there. Pull requests and tickets stay.

```sh
SECRET=$(plumbline new-secret)
HASH=$(plumbline hash $SECRET)
plumbline code offer-transfer website $HASH website   # refused
plumbline code offered-transfer website
plumbline code cancel-transfer website
```

In the other organization, a person takes it over and sees when it has arrived:

```sh
plumbline code take-over acme.$SECRET website   # refused
plumbline code arrivals
```

## Close or delete it

An archived repository can be read and not changed.

```sh
plumbline code archive my-website
plumbline code unarchive my-website
```

A deleted one can be brought back for 30 days, with everyone's access. Then it is gone for good. Give its name to say that you mean it.

```sh
plumbline code delete website website
plumbline code deleted
plumbline code restore $WEB
```
