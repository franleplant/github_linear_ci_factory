# Targets

A target is somewhere to deploy to, such as production. It says who approves deployments to it and which branches they can come from.

## Add one

```sh
plumbline targets set team:core staging --url https://staging.example.com
plumbline targets set team:core production --policy '{"approvals": 1, "branches": ["main"]}'
plumbline targets list --place team:core
```

The list shows what is live on each, what is on its way, and what waits. To change a target, set it again.

## Deploy to it

A step of a workflow deploys, and says how carefully. This one goes to a tenth first and checks after each part. If something is wrong it goes back by itself.

```toml
# deploy.toml
name = "Deploy"
on = [{ by_hand = true }]
may = { deploy = ["production"] }

[[steps]]
id = "deploy"
run = "./deploy"
deploy = { to = "production", parts = [10, 100], minutes = 10, healthy = "./check" }
```

```sh
FLOW=$(plumbline workflows save --place team:core - --only id < deploy.toml)
plumbline workflows turn-on $FLOW
```

## Remove it

What runs there goes on, and the history of what was deployed is kept.

```sh
plumbline targets remove team:core staging
```
