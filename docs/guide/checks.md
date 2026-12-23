# Checks

A check says whether one exact version of the code is good, and which workflow found that out.

## Add one

A step with `check` reports its result under that name.

```toml
# test.toml
name = "Test"
on = [{ by_hand = true }, { event = "branch.moved" }]

[[steps]]
id = "test"
run = "make test"
check = "tests"
```

```sh
REPO=$(plumbline code create web --visibility private --only id)
FLOW=$(plumbline workflows save --place repo:$REPO - --only id < test.toml)
plumbline workflows turn-on $FLOW
```

From now on every push is tested.

## See the results

Ask for the exact version. When a check ran more than once, all of its results are shown, so one that only sometimes passes cannot hide.

```sh
plumbline checks list $REPO 1111111111111111111111111111111111111111
```

## Report one from another service

A service that checks your code elsewhere can say how it went. That is always shown as reported, and a branch waits for it only if its rules name the check and the service.

```sh
git clone $SERVER/git/acme/web
cd web
cp ../test.toml test.toml
git add .
git commit -m "Keep how it is tested"
git push origin HEAD:main
COMMIT=$(plumbline code commits web --only items.0.id)
plumbline checks report $REPO $COMMIT licenses passed
```
