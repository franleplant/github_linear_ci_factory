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

Deleting a release removes its notes and files. The tag and the commits stay.

```sh
plumbline code delete-release shop v1.0
```
