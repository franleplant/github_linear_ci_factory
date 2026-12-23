# Repositories

Plumbline hosts Git repositories. Everything you do with Git works as you know it.

## Create a repository

```sh
plumbline code create web --description "The shop's website" --visibility private
plumbline code repositories
plumbline code repository web
```

You manage the repositories you create. A `public` repository can be read by anyone, one for the `organization` by its members, and a `private` one by those who were given access. See [Members, teams, and access](access.md).

## Clone and push

The address is `https://YOUR_SERVER/git/YOUR_ORGANIZATION/web`. Git asks for a name and a password. Give any name, and an [access token](access.md) as the password.

The first branch you push to an empty repository becomes its main branch.

## Branches and tags

```sh
plumbline code branches web
plumbline code branches web --starting release/
plumbline code tags web
```

Branches and tags can be created, moved, and deleted without Git, as long as the commits are in the repository. Give the full name, such as `refs/heads/main`. Leave out `to` to delete one. A commit that nobody has pushed yet is refused.

```sh
plumbline code push web '[{"name": "refs/heads/finished"}]'
plumbline code push web '[{"name": "refs/heads/next", "to": "1111111111111111111111111111111111111111"}]'   # refused
```

## Rules for branches

A rule says what has to be true before a branch changes. It covers one branch, or every branch that matches a pattern. When several rules cover a branch, all of them apply.

```sh
RULE=$(plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 1}' --only id)
plumbline code rules web --branch main
```

Not sure what a rule would stop? With `report_only`, it says what it would have refused and refuses nothing.

```sh
plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 2, "report_only": true}' --id $RULE
```

Every version of a rule is kept, with who set it.

```sh
plumbline code rule-history web $RULE
plumbline code remove-rule web $RULE
```
