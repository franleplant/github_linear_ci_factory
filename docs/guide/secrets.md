# Secrets

A secret is a password or key that a workflow needs. Nobody can read it back, on screen or through an agent.

## Save one

Give the value with a dash, so that it does not end up in the history of your shell. Here it is made up on the spot.

```sh
openssl rand -hex 32 | plumbline secrets set team:core SHOP_KEY --value -
plumbline secrets list --place team:core
```

Save it again to replace the value. A secret of the organization can be limited to certain teams and repositories, and any secret to certain branches:

```sh
openssl rand -hex 32 | plumbline secrets set org DEPLOY_KEY --value - --only-for team:core --branches main
```

## Use it

A step gets only the secrets it names, and its workflow has to allow them. They are environment variables of the same name.

```toml
may = { secrets = ["SHOP_KEY"] }

[[steps]]
id = "publish"
run = "./publish --key-from-env SHOP_KEY"
secrets = ["SHOP_KEY"]
```

A person who manages the place has to turn on a workflow that uses a secret, or let one that is on use another, signed in to Plumbline. An access token or an agent cannot, and neither can they change a step that is given a secret, or open a secret to more branches or teams than before.

If the value shows up in a log or a result, it is replaced there. A run that has read something from outside, such as code from someone without access, is given no secrets.

That includes what a command loads. Once a step was connected to an address in `may.reach`, later steps of the same run get no secrets, cannot deploy, and use a cache of their own. Sources of packages, such as `registry.npmjs.org`, do not count. So use a secret before that, or in the step that needs both. A deployment does each of its parts in a run of its own, so each part starts afresh. `reached` in `runs get` names the addresses for each step.

A workbench gets none, unless a person allows one for whoever opens it. See [Workbenches](workbenches.md).

Everyone who can change the code that a step runs could make it send the secret somewhere. Limit secrets that matter to protected branches.

## Do without one

The best key is one that nobody has to keep. AWS, Google Cloud, Azure and many other services can let a workflow in because Plumbline vouches for it. See [Clouds without stored keys](clouds.md).

## Remove it

Steps that name it fail from then on.

```sh
plumbline secrets remove team:core SHOP_KEY
```
