# Take your data out

Everything in Plumbline can leave it again, in formats that other programs read.

## The whole organization

Administrators can export all data of the organization. It asks for your own sign-in, so do it on the page **Exports**, under More. A program that tries is told so:

```sh
plumbline exports start organization   # refused: person
plumbline exports list
```

Programs can follow one that you started, and stop or delete it:

```sh
plumbline exports get EXPORT      # refused: put its identifier here
plumbline exports delete EXPORT   # refused: put its identifier here
```

You are told when it is ready. Then only you can download it, for a week. Large archives can be downloaded in parts: if the connection breaks, `curl -C -` goes on where it stopped.

```text
curl -C - -H "Authorization: Bearer YOUR_TOKEN" -O "https://YOUR-SERVER/exports/ORGANIZATION/EXPORT"
```

An export has what you can see when it is made. Private channels and direct messages that you are not in are left out, unless you choose **With private conversations** and say why. Everyone in the organization, guests too, is then told who asked and for what reason, and it begins a day later. Until then it can be stopped.

## What is your own

Everyone can export what is their own, under the same page: what you wrote, made and uploaded, as far as you can still see it, with your drafts, settings and what you were told. What others wrote is not in it.

## What is in the archive

It is one `tar` file.

- `README.md` says which folder has what, how many records there are, and what was left out and why.
- A folder for each kind of record, such as `tickets` or `messages`, with files of [JSON Lines](https://jsonlines.org): one record on each line, in UTF-8. References are identifiers, such as `ticket:k3f9`, and times are milliseconds since 1970.
- `schemas` has a [JSON Schema](https://json-schema.org) for each of these folders, which says what every field means.
- `repositories` has each repository as Git keeps it, with all branches, tags and history. Large files are where Git LFS looks for them.
- `files` has what people uploaded and what runs made, each in a folder named after its identifier.
- `history` says who did what and when, in order.
- `SHA256SUMS` is for checking that everything arrived.

```text
tar -xf ORGANIZATION-EXPORT.tar
sha256sum --check SHA256SUMS
git clone repositories/web.git
grep -h "Pay by card" tickets/*.jsonl
```

Passwords, tokens and the values of secrets are never in an export. While one is made people go on working. What they change after it began may or may not be in it.

## A repository with its tickets

This clones a repository with Git and puts a copy of its tickets beside the code. You can read and change them [without a connection](tickets.md), and send what you changed later. Git asks this program how to sign in, so you can push from the clone without setting up anything else.

```sh
WEB=$(plumbline code create web --visibility private --only id)
plumbline tickets create core "Greet visitors by name" --repositories $WEB
plumbline clone web
cd web
plumbline --offline tickets list --team core
```

Say which team with `--team` if several have tickets for this repository.
