# Repositories

Plumbline hosts Git repositories. Everything you do with Git works as you know it.

## Create a repository

```sh
plumbline code create web --description "The shop's website" --visibility private
plumbline code repositories
plumbline code repositories --doing
plumbline code repository web
```

You manage the repositories you create. A `public` repository can be read by anyone, one for the `organization` by its members, and a `private` one by those who were given access. See [Members, teams, and access](access.md).

## Clone and push

The address is that of your server, then `git`, your organization, and the repository. Git asks for a name and a password. Give any name, and an [access token](access.md) as the password.

```sh
git clone $SERVER/git/acme/web
cd web
git commit --allow-empty -m "Begin"
git push origin HEAD:main
```

The first branch you push to an empty repository becomes its main branch.

## Read what is there

Suppose the shop keeps its prices in this file, and a branch changes it.

```toml
# prices.toml
coffee = 12
tea = 9
```

```sh
mkdir -p shop
cp ../prices.toml shop/prices.toml
git add .
git commit -m "Write down the prices"
git push origin HEAD:main
git checkout -b cakes
git mv shop/prices.toml shop/menu.toml
git commit -m "Call it a menu"
git push origin HEAD:cakes
```

You can read all of it without a clone. Leave out `--at` for the main branch, or give a branch, a tag, or a commit.

```sh
plumbline code folder web --path shop
plumbline code files web --at cakes
plumbline code file web --path shop/prices.toml
```

To see how it came to be, list the commits, or ask who wrote each line. Both follow a file to where it was before it moved.

```sh
plumbline code commits web --at cakes --path shop/menu.toml
plumbline code blame web --at cakes --path shop/menu.toml
```

Open one commit, or the lines it changed in one file.

```sh
LAST=$(plumbline code commits web --only items.0.id)
plumbline code commit web $LAST
plumbline code commit-diff web $LAST shop/prices.toml
```

Compare two branches. You see what the second added since they parted, as in a pull request. With `--directly`, you see how they differ now.

```sh
plumbline code compare web cakes
plumbline code diff web cakes shop/menu.toml --directly
plumbline code find-version web --text cak
```

A long file or list is cut short for agents, and the answer says how to get the rest.

## The map of a repository

The map says in plain words what each part of a repository does, so that you can find your way in code you did not write. A part is a package, or a folder beside others.

```sh
plumbline code map web
plumbline code part web shop
```

For each part you see what it uses and what uses it, what should always hold for it, how often it changes, and when a person last read, reviewed, or approved something there. A part that changes often and that no person has looked at for a week comes first. The map is a moment behind the main branch, and says so.

What a part does comes from its own code: the first words of its main file, its package file, or its README. You can say it better.

```sh
plumbline code describe-part web shop "Prices and what is on the menu."
```

If the organization has connected a model, that can describe the parts that nobody has. The organization pays for it.

```sh
plumbline code write-descriptions web   # refused
```

What a program or a model wrote is marked, so that nobody takes it for the word of a person. What a person wrote on screen is only changed by a person. Either is marked as out of date once the code of that part changes.

While a person has a file open in Plumbline, the map notes that someone read there. It keeps when, and never who. What programs read does not count, so this answers that nothing was noted:

```sh
plumbline code note-read web shop/prices.toml
```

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

A person who manages the repository sets rules on screen, so that nothing done by a program can loosen them. Anyone who can read the repository can read its rules.

```sh
plumbline rules propose code.set_rule '{"repo": "web", "rule": {"pattern": "main", "checks": ["test"], "approvals": 1}}' "So that main always works"
# A person agrees to it in Plumbline, under Agents, Rules.
plumbline code rules web --branch main
RULE=$(plumbline code rules web --only rules.0.id)
```

Only a person can set a rule, and always with a reason that whoever it stops can read. So a program [proposes](rules.md) it, and `code set-rule` is refused there. On screen, people set rules under Rules in the repository.

Not sure what a rule would stop? With `report_only`, it says what it would have refused and refuses nothing.

```sh
plumbline code set-rule web '{"pattern": "main", "checks": ["test"], "approvals": 2, "report_only": true}' "To see what two approvals would stop" --id $RULE   # refused
```

Every version of a rule is kept, with who set it.

```sh
plumbline code rule-history web $RULE
plumbline code remove-rule web $RULE "Nobody needs it any more"   # refused
```

The files `.forge/owners` and `.forge/critical` are rules too. Once a repository has code, a push that changes them on a protected branch or the default one is refused. Open a pull request for it, which a person who manages the repository accepts, or change them on screen.
