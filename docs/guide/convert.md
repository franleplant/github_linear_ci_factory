# Converting pipelines

A repository that comes from elsewhere may have pipelines for GitHub Actions or CircleCI. Plumbline can write them as workflows.

## See what they become

This repository has one pipeline, and it uses a program from GitHub's marketplace.

```yaml
# test.yml
name: Test
on: [push, pull_request]
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - run: make test
      - uses: someone/tell-the-team@v1
```

```sh
APP=$(plumbline code create app --visibility private --only id)
git clone $SERVER/git/acme/app
cd app
mkdir -p .github/workflows
cp ../test.yml .github/workflows/test.yml
git add .
git commit -m "Test every change"
git push origin HEAD:main
plumbline workflows convert $APP
```

The answer has a workflow for each pipeline, as text, and notes. A note is a part that cannot be said the same way here, with its line, the reason, and what to do instead. On the web, the same is under **Workflows**, then **Convert workflows**.

Nothing is left out in silence:

- A condition that Plumbline does not understand never holds, so nothing runs that would not have run before.
- A program that only runs on GitHub, or an orb of CircleCI, becomes a command that fails and says what is missing. A check cannot pass without it.
- Jobs for macOS and Windows are left out. Those run directly on [machines of your own](machines.md), which a person has to allow.
- Secrets are not in the files. Add them here with the same names.

## Use them

Put the text into `.forge/workflows` on a branch, do what the notes ask for, and merge it like any other change.

```sh
mkdir -p .forge/workflows
plumbline workflows convert $APP --only files.0.workflows.0.text > .forge/workflows/test.toml
git add .
git commit -m "Run the tests here"
git push origin HEAD:convert-pipelines
```

On the web, **Convert workflows** makes the branch for you. The old files stay as they are, so a repository that is still kept in step with GitHub goes on working there.

## What changes

One job becomes one step, with one machine and one folder. Its steps become the parts of one command, each apart from the others as before.

| There | Here |
| --- | --- |
| `matrix`, services, containers | the same, by those names |
| `actions/setup-node` and its like | the step's `image` |
| `actions/cache`, `save_cache` | `cache`, chosen by the files in the key |
| artifacts and workspaces | `keep`, and `take` in a later step |
| an approval in CircleCI | a step that asks |
| `concurrency` | `limits.overlap` |
| `paths` | `reuse`: a step whose files did not change uses its last result |
