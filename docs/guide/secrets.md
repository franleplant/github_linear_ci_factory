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

Everyone who can change the code that a step runs could make it send the secret somewhere. Limit secrets that matter to protected branches.

## Do without one

The best key is one that nobody has to keep. Large clouds, and many other services, can let a step in because Plumbline vouches for which workflow it is. The workflow names the services, and a step says in which environment variable it wants to find the proof:

```toml
# publish.toml
name = "Publish the shop"
on = [{ by_hand = true }]
may = { prove = ["sts.amazonaws.com"], reach = ["*.amazonaws.com"] }

[[steps]]
id = "publish"
run = "aws s3 sync dist s3://shop"
prove = { AWS_WEB_IDENTITY_TOKEN_FILE = "sts.amazonaws.com" }
env = { AWS_ROLE_ARN = "arn:aws:iam::123456789012:role/shop" }
```

The variable names a file. A proof lasts 10 minutes, and the file is kept fresh while the step runs. It is handled like a secret: a person has to allow each service, each use is logged, and a run that has read something from outside is given none. Using a proof is a connection to outside too, so do all that needs one in the same step.

This says what to enter at the other service, so that it lets in this workflow and nothing else:

```sh
PUBLISH=$(plumbline workflows save --place team:core - --only id < publish.toml)
plumbline workflows proofs $PUBLISH
```

`issuer` is who vouches. Each of `cases` is something that a run can be for, with the subject by which the service recognises it. Compare subjects in full, and let in only the cases that need it, such as the target `production` or the branch `main`. A run for a pull request or the merge queue never has the subject of a branch. Subjects are made of ids that are never used again, so a new branch or repository with an old name is not let in.

## Remove it

Steps that name it fail from then on.

```sh
plumbline secrets remove team:core SHOP_KEY
```
