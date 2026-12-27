# Deployments

A deployment brings one version of the code to a [target](targets.md), in parts if you like. You see what it changes, how far it is and who approved it, and you can stop it or go back at any time.

## Start one

A step of a workflow deploys. This one goes to a tenth first, waits ten minutes, and then goes to everyone.

```toml
# deploy.toml
name = "Deploy"
on = [{ by_hand = true }]
may = { deploy = ["production"] }
limits = { overlap = "both" }

[[steps]]
id = "deploy"
run = "./deploy"
deploy = { to = "production", parts = [10, 100], minutes = 10 }
```

```sh
SHOP=$(plumbline code create shop --visibility private --only id)
FIRST=$(plumbline code edit shop "Begin" '[{"do": "add", "path": "deploy", "text": "echo Deployed\n"}]' --only commit)
plumbline targets set team:core production
FLOW=$(plumbline workflows save --place team:core - --only id < deploy.toml)
plumbline workflows turn-on $FLOW
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$FIRST\"}"
```

## See how far it is

```sh
plumbline deployments list team:core production
DEPLOYMENT=$(plumbline deployments list team:core production --only items.0.id)
plumbline deployments get $DEPLOYMENT
```

The answer has the changes and tickets that it brings, and the version it would go back to. Changes that touch critical code come first, with why it is critical, and each says how many customers wait for it.

To see it from the other side, ask where a merged pull request, or what closed a ticket, is live:

```sh
DONE=$(plumbline tickets create core "Say hello" --unrelated --only id)
plumbline deployments reach ticket:$DONE
```

Only targets that count as [production](#say-what-counts-as-production) are named. Nothing is named before something merged.

## Do the work on a machine

The runner program does this by itself. These are its calls, as in [Machines](machines.md):

```sh
KEY=$(openssl rand -hex 32)
HASH=$(printf %s $KEY | openssl dgst -sha256 -r | cut -d " " -f 1)
MACHINE=$(plumbline machines add org "Build machine" $HASH --only id)
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
```

Now a tenth has the new version.

## Pause it, or go on sooner

```sh
plumbline deployments pause $DEPLOYMENT "Orders look slow."
plumbline deployments resume $DEPLOYMENT
plumbline deployments promote $DEPLOYMENT
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
```

To promote it means that it goes to everyone without waiting between the parts. If its health is to be checked, that happens right away, and once more some time after everyone has it.

## Tell whether it is healthy

A service that watches your product can report what it sees. If something is wrong, the deployment goes back or pauses, as its workflow says.

```sh
plumbline deployments report $DEPLOYMENT true
```

## Go back

This restores the version that was live before, also while the new one is still going out. Here a second version has reached a tenth:

```sh
SECOND=$(plumbline code edit shop "Say more" '[{"do": "write", "path": "deploy", "text": "echo Deployed again\n"}]' --from $FIRST --only commit)
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$SECOND\"}"
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
NEWER=$(plumbline deployments list team:core production --only items.0.id)
plumbline deployments roll-back $NEWER "Orders fail."
ATTEMPT=$(plumbline machines take $MACHINE $KEY --only work.attempt)
plumbline machines finish $MACHINE $KEY "$ATTEMPT" true
plumbline targets list --place team:core
```

The first deployment to a target has nothing to go back to.

## Choose who is next

Deployments to a target go one after the other. If a newer one arrives, it takes the place of those that wait, unless the target has `keep_older`. An urgent one can go ahead of those that wait, and one that has not begun can be taken out.

```sh
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$FIRST\"}"
plumbline workflows start $FLOW --contents "{\"repo\": \"$SHOP\", \"commit\": \"$FIRST\"}"
URGENT=$(plumbline deployments list team:core production --only items.0.id)
plumbline deployments put-first $URGENT "It repairs the checkout."
plumbline deployments withdraw $URGENT
```

## Say what counts as production

When a deployment to production fails, that is the first thing on [Now](home.md) for whoever manages the place. A target named `production` counts as that. For another one that people depend on, say so in its policy, with the rest of it:

```sh
plumbline targets set team:core shop --policy '{"production": true}'
```

## Approve one

If the target asks for approvals, the deployment waits for them. Only a person can approve, and only the exact version that they looked at:

```sh
plumbline targets set team:core production --policy '{"approvals": 1, "branches": ["main"]}'
plumbline deployments approve $URGENT $FIRST true   # refused
```
