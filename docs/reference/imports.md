<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: imports

Everything that can be done with imports. [The guide](../guide/imports.md) explains how it fits together.

## Accept import

Says that agents may rely on what an import brought, which otherwise counts as written by outsiders. For all of it, or only for what members with write access wrote, which leaves out code. All of it includes branches, tags and pull requests that merged, but not the commits of others, which are accepted by approving them. What others changed since is not included.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_accept` |
| Command line | `plumbline imports accept` |
| API | `POST /api/v1/ORGANIZATION/imports.accept` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `only_members` | yes or no | Optional. Only what was written by people who are members with write access where it is now. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports accept $IMPORT --only-members # refused: a person confirms this in Plumbline
```

## Import

Writes what an import found, or goes on with one that was stopped. Work goes on meanwhile, and nobody is notified of what arrives.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_begin` |
| Command line | `plumbline imports begin` |
| API | `POST /api/v1/ORGANIZATION/imports.begin` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `twice` | yes or no | Optional. Import even what another import already brought in, which then exists twice. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports begin $IMPORT
```

## Import conflicts

Fields that were changed both here and there since the last import. They stay as they are here until someone decides.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_conflicts` |
| Command line | `plumbline imports conflicts` |
| API | `POST /api/v1/ORGANIZATION/imports.conflicts` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {import, key, label, field, subject, ours, theirs} |  |
| `next` | text | Optional. |

```sh
plumbline imports conflicts $IMPORT
```

## Import

How far an import is: what it found, what it made and changed here, and what it left out.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_get` |
| Command line | `plumbline imports get` |
| API | `POST /api/v1/ORGANIZATION/imports.get` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports get $IMPORT
```

## What was found

Everything an import found, to look at before it is written: tickets first, then comments, then links.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_items` |
| Command line | `plumbline imports items` |
| API | `POST /api/v1/ORGANIZATION/imports.items` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {key, what, title, by, at, url, subject} |  |
| `next` | text | Optional. |

```sh
plumbline imports items $IMPORT
```

## Keep in step

Keeps an import and the service it came from in step, in both directions, about once a minute: what changes there changes here, and what changes here is changed there with the key of the import. A field that changed on both sides waits for someone to decide. For GitHub, Linear and Jira.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_keep_in_step` |
| Command line | `plumbline imports keep-in-step` |
| API | `POST /api/v1/ORGANIZATION/imports.keep_in_step` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `on` | yes or no | False ends it. Everything stays as it is on both sides. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports keep-in-step $IMPORT # refused: a person confirms this in Plumbline
plumbline imports keep-in-step $IMPORT --on # refused: a person confirms this in Plumbline
```

## Imports

What was imported or is being imported, newest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_list` |
| Command line | `plumbline imports list` |
| API | `POST /api/v1/ORGANIZATION/imports.list` |

It takes:

| Field | Value | |
|---|---|---|
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, from, name, team, file, address, user, within, state, round, by, at, changed_at, counts, total, written, missed, problem, accepted, elsewhere, next, began, read_at, since, step} |  |
| `next` | text | Optional. |

```sh
plumbline imports list
```

## Match person

Says which member someone in the other service is, or that they are none. If their things are already here, repeat the import to put the member's name on them.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_match_person` |
| Command line | `plumbline imports match-person` |
| API | `POST /api/v1/ORGANIZATION/imports.match_person` |

It takes:

| Field | Value | |
|---|---|---|
| `person` | text | Such as `beads:ada`. |
| `member` | text | Optional. Leave it out if they are not a member here. |

It answers:

| Field | Value | |
|---|---|---|
| `key` | text |  |
| `name` | text |  |
| `email` | text | Optional. |
| `member` | text | Optional. |
| `matched` | no\|email\|chosen |  |
| `stand_in` | text | Optional. The member without access who stands for them here, so that what they wrote has an author. |

```sh
plumbline imports match-person beads:ada --member $ADA
```

## Not imported

What an import could not bring along, or not in full, each with the reason and what to do instead.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_missed` |
| Command line | `plumbline imports missed` |
| API | `POST /api/v1/ORGANIZATION/imports.missed` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {key, part, why, instead} |  |
| `next` | text | Optional. |

```sh
plumbline imports missed $IMPORT
```

## Imported from

Where something was imported from, for anyone who can read it. Empty if it was made here.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_of` |
| Command line | `plumbline imports of` |
| API | `POST /api/v1/ORGANIZATION/imports.of` |

It takes:

| Field | Value | |
|---|---|---|
| `subject` | text | Such as `ticket:k3f9`. |

It answers:

| Field | Value | |
|---|---|---|
| `from` | list of {service, key, url, at} |  |

```sh
plumbline imports of ticket:$TICKET
```

## People in an import

Who wrote what an import found, and which members they are here.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_people` |
| Command line | `plumbline imports people` |
| API | `POST /api/v1/ORGANIZATION/imports.people` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `after` | text | Optional. The `next` value of the page before. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {key, name, email, member, matched, stand_in} |  |
| `next` | text | Optional. |

```sh
plumbline imports people $IMPORT
```

## Repeat import

Reads the other service again, to bring in what is new or changed. Nothing is added twice, and what was changed here stays.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_repeat` |
| Command line | `plumbline imports repeat` |
| API | `POST /api/v1/ORGANIZATION/imports.repeat` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `file` | text | Optional. A new export, if it reads a file. The last one is read again if this is left out. |
| `key` | text | Optional. Another key, if the last one no longer works. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports repeat $IMPORT --file $FILE
plumbline imports repeat $IMPORT
```

## Settle conflict

Decides whether a field that changed on both sides stays as it is here or becomes what it is there.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_settle_conflict` |
| Command line | `plumbline imports settle-conflict` |
| API | `POST /api/v1/ORGANIZATION/imports.settle_conflict` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |
| `key` | text |  |
| `field` | text |  |
| `take` | ours\|theirs |  |

```sh
plumbline imports settle-conflict $IMPORT bd-1 title theirs
```

## Import sources

Services that Plumbline can import from, what it brings from each, and how to start.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_sources` |
| Command line | `plumbline imports sources` |
| API | `POST /api/v1/ORGANIZATION/imports.sources` |

It answers:

| Field | Value | |
|---|---|---|
| `sources` | list of {from, name, brings, how, files, asks, within} |  |

```sh
plumbline imports sources
```

## Read import

Reads everything there is in another service, for you to look at. Nothing is written until imports.begin.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_start` |
| Command line | `plumbline imports start` |
| API | `POST /api/v1/ORGANIZATION/imports.start` |

It takes:

| Field | Value | |
|---|---|---|
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `team` | text | Optional. The team that gets the tickets. Not needed for what brings none, such as Slack. |
| `file` | text | Optional. A file you uploaded, such as the export of Beads. |
| `address` | text | Optional. Where the service is, such as `https://shop.atlassian.net`. |
| `user` | text | Optional. The account that the key belongs to, for Jira: an email address. |
| `key` | text | Optional. What opens the service. It is sealed, and nobody can read it back. |
| `within` | list of text | Optional. Only these teams or projects of the service, by their keys, such as `ENG`. |
| `name` | text | Optional. What to call it. The name of the file or the service, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
IMPORT=$(plumbline imports start beads --team core --file $FILE --only id)
```

## Stop import

Stops an import where it is. What it wrote stays, and imports.begin goes on from there.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `imports_stop` |
| Command line | `plumbline imports stop` |
| API | `POST /api/v1/ORGANIZATION/imports.stop` |

It takes:

| Field | Value | |
|---|---|---|
| `import` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `from` | github\|gitlab\|linear\|jira\|slack\|beads |  |
| `name` | text |  |
| `team` | text | Where its tickets go. |
| `file` | text | Optional. SHA-256 of the file it reads. |
| `address` | text | Optional. Where the service is, for one that is read over the network. |
| `user` | text | Optional. The account that the key for it belongs to. |
| `within` | list of text | Only these teams or projects there. Everything the key can read, if there are none. |
| `state` | writing\|done\|failed\|reading\|ready\|stopped |  |
| `round` | number | How often it was read. Repeating it begins the next round. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number |  |
| `counts` | {channel, comment, cycle, link, project, pull, release, repository, review, ticket} |  |
| `total` | number | How many were in need of writing and how many of those are written. |
| `written` | number |  |
| `missed` | number | Lines in the report on what was not imported. |
| `problem` | text | Optional. Why it failed or does not get on, and what to do. |
| `accepted` | {by, at, round, only_members, count, code, going} | Optional. Who accepted what it brought, so that agents can rely on it. |
| `elsewhere` | {import, count} | Optional. How many of the items it found were already brought in by another import, and by which. |
| `next` | list |  |
| `began` | number | When writing began this time. |
| `read_at` | number | Optional. When reading began this time. |
| `since` | number | Optional. Only what changed there after this moment is read. Everything if left out. |
| `step` | {by, at, seen, looking, looked_at, problem, turn, next_at, failures} | Optional. Set while it is kept in step with the service. |

```sh
plumbline imports stop $IMPORT
```
