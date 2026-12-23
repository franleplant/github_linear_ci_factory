# Keep code safe

A repository can say who looks after which files and which code is critical. Plumbline also looks for leaked passwords and for packages with known vulnerabilities.

## Owners and critical code

These two files are in the repository itself, so changing them is a change like any other. They count as they are on the branch that a pull request goes into.

```toml
# owners
*           @team:core
/prices/    @Sam
```

```toml
# critical
prices/total.py#total   Everyone pays what this says
```

```sh
plumbline code create shop
git clone $SERVER/git/acme/shop
cd shop
mkdir -p .forge
cp ../owners .forge/owners
cp ../critical .forge/critical
git add .
git commit -m "Say who looks after what"
git push origin HEAD:main
plumbline code owners shop
plumbline code critical shop
plumbline code about-path shop prices/total.py
```

Owners are asked to review changes to their files. Changes to critical code are shown first, and [rules for branches](code.md) can ask for more approvals and stronger [evidence](evidence.md) for them.

## Passwords and keys

A push that brings a password, a token or a key is refused, and says where it is. This lists those that are in the history already. The credentials themselves are never shown.

```sh
plumbline code secrets shop
```

Replace each one at the service it is for. If it opens nothing, someone who manages the repository can say so, with the code from the refusal:

```sh
plumbline code allow-secret shop k3f9ak3f9ak3f9ak "Only for a test"   # refused
```

## Packages

What your code uses is read from its lock files, with licenses. Known vulnerabilities are compared again every hour.

```sh
plumbline code dependencies shop
plumbline code vulnerabilities shop
```

If one does no harm here, say why. It stays on record, and can be put back.

```sh
plumbline code dismiss-vulnerability shop GHSA-0000-0000-0000 "We never open files with it."   # refused
plumbline code undismiss-vulnerability shop GHSA-0000-0000-0000   # refused
```

There are none in this example.

## Workflows that ask for more

If a change lets a workflow do more than before, the earlier version stays in force until a person who manages the repository accepts exactly that change.

```sh
plumbline code accept shop .forge/workflows/deploy.toml   # refused
```

## Your keys

Add your public key to show that commits are yours, and to use Git over SSH. A key belongs to one member.

```sh
KEY=$(plumbline code add-key "My laptop" "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIItNTRxb45nrZbehk1vhYKuNMm+d698hhgWXhn++hMLF" --only fingerprint)
plumbline code keys
plumbline code ssh
plumbline code remove-key $KEY
```

Commits signed with a removed key stay, and say that it was removed.

## Files that cannot be merged

Lock a drawing or a recording while you work on it. [Git LFS](https://git-lfs.com) keeps others from pushing changes to it meanwhile.

```sh
LOCK=$(plumbline code lock-file shop logo.png --only id)
plumbline code file-locks shop
plumbline code unlock-file shop $LOCK
```
