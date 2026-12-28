# Releases

A release is a version of a repository that you hand to others, with notes and files to download. It shows which pull requests are in it.

```sh
plumbline code create shop
plumbline code edit shop "Write down the prices" '[{"do": "add", "path": "prices.toml", "text": "tea = 9\n"}]'
```

## Write the notes

The first version of the notes comes from the pull requests and tickets since the release before. Nothing is saved yet.

```sh
plumbline code draft-notes shop v1.0
```

The notes are for those who use the repository. What customers asked for comes first. Work inside is only counted: titles that begin with `refactor:`, `chore:`, `test:`, `docs:`, `ci:`, `build:` or `style:`, and changes of documentation and tests alone that no ticket asked for. A change that was taken back again is left out. The answer still lists every pull request, with the critical code that it touches.

With an empty tag, `next` of the answer proposes one.

## Release

The tag is made and signed if it is not there. With `--draft`, only those who can write see it.

```toml
# prices.toml
tea = 9
```

```sh
FILE=$(plumbline files put prices.toml - --only id < prices.toml)
plumbline code create-release shop v1.0 --title "The first menu" --notes "Tea." --files $FILE --at main --draft
plumbline code edit-release shop v1.0 v1.0 --title "The first menu" --notes "Tea, and only tea." --files $FILE --publish
plumbline code releases shop
plumbline code get-release shop v1.0
```

`latest` in the list is the newest version for everyone. A repair of an older version can be published later, and does not become the latest.

## Which version has it

Name a pull request or a ticket. It answers with the first version that has it, or with none while it waits for a release.

```sh
TICKET=$(plumbline tickets create core "Sell coffee" --only id)
plumbline code released-in ticket:$TICKET
```

A customer who asked for something is told once a version for everyone has it. Where a repository is deployed to production, that decides instead. Where it is neither released nor deployed, it is there once it is merged.

Deleting a release removes its notes and files. The tag and the commits stay.

```sh
plumbline code delete-release shop v1.0
```
