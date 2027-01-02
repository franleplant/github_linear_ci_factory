<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: documents

Everything that can be done with documents. [The guide](../guide/documents.md) explains how it fits together.

## Put document away

Takes a document out of the lists, or brings it back. Nobody can write in it meanwhile, and links to it still work.

| Through | Call |
|---|---|
| MCP | `documents_archive` |
| Command line | `plumbline documents archive` |
| API | `POST /api/v1/ORGANIZATION/documents.archive` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `archived` | yes or no | `false` brings it back. |

```sh
plumbline documents archive $DOC true
```

## Say document is right

Says that a document is right as it is now, with your name. Readers and agents see it, and see when the text was changed afterwards. Only a person who can write there can say so. Said through a program, it is shown as that and does not count.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `documents_check` |
| Command line | `plumbline documents check` |
| API | `POST /api/v1/ORGANIZATION/documents.check` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number | The version of the text you have read. |
| `right` | yes or no | `false` takes back what was said before. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or project it belongs to, such as `team:core`. Its readers can read it. |
| `title` | text |  |
| `text` | text | Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. |
| `version` | number | How many edits its text has had. |
| `marks` | list of {comment, from, to} |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `archived_at` | number | Optional. Since when it is put away. |
| `checked` | {by, at, version} | Optional. The last person who said that it is right, and which version they meant. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline documents check $DOC $VERSION true
```

## Comment on document

Comments on a passage of a document, or on all of it if you give no passage. Everyone who can read the document can comment.

| Through | Call |
|---|---|
| MCP | `documents_comment` |
| Command line | `plumbline documents comment` |
| API | `POST /api/v1/ORGANIZATION/documents.comment` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `quote` | text | Optional. The passage exactly as it is in the text. Leave the rest out if you give this. |
| `version` | number | Optional. The version of the text that `from` and `to` are counted in. |
| `from` | number | Optional. In characters from the start. |
| `to` | number | Optional. |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `document` | text |  |
| `place` | text |  |
| `quote` | text | Optional. The words it was made on, as they were then. Nothing if it is on the whole document. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `text` | text |  |
| `replies` | list of {by, at, text, origin} |  |
| `resolved` | {by, at} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
COMMENT=$(plumbline documents comment $DOC "Also on holidays?" --quote "On Sundays we are closed." --only id)
```

## Compare versions

What was written and what was taken out between two versions of a document.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `documents_compare` |
| Command line | `plumbline documents compare` |
| API | `POST /api/v1/ORGANIZATION/documents.compare` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `from` | number |  |
| `to` | number | Optional. The text as it is now, if left out. |

```sh
plumbline documents compare $DOC 1
```

## New document

Creates a document for a team or a project, such as a specification. Everyone who can write there can write in it, at the same time.

| Through | Call |
|---|---|
| MCP | `documents_create` |
| Command line | `plumbline documents create` |
| API | `POST /api/v1/ORGANIZATION/documents.create` |

It takes:

| Field | Value | |
|---|---|---|
| `title` | text |  |
| `team` | text | Optional. The team it belongs to. Leave it out if you give a project. |
| `project` | text | Optional. |
| `text` | text | Optional. Markdown. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or project it belongs to, such as `team:core`. Its readers can read it. |
| `title` | text |  |
| `text` | text | Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. |
| `version` | number | How many edits its text has had. |
| `marks` | list of {comment, from, to} |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `archived_at` | number | Optional. Since when it is put away. |
| `checked` | {by, at, version} | Optional. The last person who said that it is right, and which version they meant. |
| `origin` | {hash, untrusted} |  |

```sh
DOC=$(plumbline documents create "Opening hours" --team core --text "We open at eight. On Sundays we are closed." --only id)
```

## Edit document

Changes the title, or replaces passages you quote. Works while others write in it: only what you quote is changed, and comments stay on their words.

| Through | Call |
|---|---|
| MCP | `documents_edit` |
| Command line | `plumbline documents edit` |
| API | `POST /api/v1/ORGANIZATION/documents.edit` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text | Optional. |
| `title` | text | Optional. |
| `replace` | list of {find, with} | Optional. Carried out one after another. |
| `append` | text | Optional. Goes at the end, as a paragraph of its own. |
| `text` | text | Optional. All of the text anew. Prefer `replace`, which leaves alone what others write. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or project it belongs to, such as `team:core`. Its readers can read it. |
| `title` | text |  |
| `text` | text | Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. |
| `version` | number | How many edits its text has had. |
| `marks` | list of {comment, from, to} |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `archived_at` | number | Optional. Since when it is put away. |
| `checked` | {by, at, version} | Optional. The last person who said that it is right, and which version they meant. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline documents edit --document $DOC --title "Opening hours of the shop"
plumbline documents edit --document $DOC --append "In December we open every day."
plumbline documents edit --document $DOC --replace '[{"find": "at eight", "with": "at nine"}]'
```

## Document

The text of a document, its comments, and whether you can write in it.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `documents_get` |
| Command line | `plumbline documents get` |
| API | `POST /api/v1/ORGANIZATION/documents.get` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `document` | {id, place, title, text, version, marks, created_by, created_at, changed_by, changed_at, archived_at, checked, origin} |  |
| `place_name` | text | The place it belongs to, by name. |
| `comments` | list of {id, document, place, quote, by, at, text, replies, resolved, origin} | Oldest first. |
| `can_write` | yes or no |  |
| `by_person` | yes or no | Optional. A person began it or said that it is right. Otherwise agents alone wrote it, as far as is known. |
| `still_checked` | yes or no | Optional. A person stands for the text as it is now. |
| `news` | {from, read_at, by, at} | Optional. What others changed since you read it, if you had read it before. |

```sh
VERSION=$(plumbline documents get $DOC --only document.version)
plumbline documents get $DOC
```

## History of document

Who wrote in a document and when, latest first. Edits by one person without a long pause are one entry.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `documents_history` |
| Command line | `plumbline documents history` |
| API | `POST /api/v1/ORGANIZATION/documents.history` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `before` | number | Optional. Go on from here, with `next` of the answer before. |

It answers:

| Field | Value | |
|---|---|---|
| `sittings` | list of {by, at, from, to, added, removed} |  |
| `next` | number | Optional. There is more before this version. |

```sh
plumbline documents history $DOC
```

## Documents

Documents you can read, the one changed last first: all of them, or those of a team, of a project, or that mention an object.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `documents_list` |
| Command line | `plumbline documents list` |
| API | `POST /api/v1/ORGANIZATION/documents.list` |

It takes:

| Field | Value | |
|---|---|---|
| `team` | text | Optional. |
| `project` | text | Optional. |
| `about` | text | Optional. Only those whose text refers to this, such as `ticket:k3f9a` or `pull:12`. |
| `archived` | yes or no | Optional. Those that are put away, instead. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, title, place, changed_by, changed_at, open_comments, archived, by_person, read, changed_since_read, checked, still_checked} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline documents list --team core --archived
plumbline documents list --team core
```

## New ticket from passage

Creates a ticket from a passage of a document. The passage becomes its description, and the document gets a link to the ticket behind it.

| Through | Call |
|---|---|
| MCP | `documents_make_ticket` |
| Command line | `plumbline documents make-ticket` |
| API | `POST /api/v1/ORGANIZATION/documents.make_ticket` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `quote` | text | Optional. The passage exactly as it is in the text. Leave the rest out if you give this. |
| `version` | number | Optional. The version of the text that `from` and `to` are counted in. |
| `from` | number | Optional. In characters from the start. |
| `to` | number | Optional. |
| `title` | text | Optional. The first line of the passage, if left out. |
| `team` | text | Optional. The team of the document or the one that leads its project, if left out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `team` | text |  |
| `title` | text |  |
| `description` | text |  |
| `type` | text | `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own. |
| `category` | triage\|backlog\|not_started\|in_progress\|in_review\|done\|cancelled\|duplicate |  |
| `status` | text | One of the team's statuses, within the category. |
| `priority` | number | 0 is urgent, 4 is lowest. |
| `assignee` | text | Optional. |
| `labels` | list of text |  |
| `estimate` | number | Optional. In whatever unit the team uses. |
| `start` | text | Optional. `YYYY-MM-DD`. |
| `due` | text | Optional. `YYYY-MM-DD`. |
| `project` | text | Optional. |
| `milestone` | text | Optional. |
| `cycle` | text | Optional. |
| `rolled_over` | number | Optional. How many cycles it was left over from. |
| `repositories` | list of text | Repositories the work is in. |
| `needs` | list of text | What someone needs to be able to do to take it, such as `rust` or `design`. |
| `fields` | JSON | The team's own fields. |
| `criteria` | list of {id, text, supported, accepted} |  |
| `proof` | none\|supported\|accepted |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `created_seq` | number | The log position it was created at, which orders tickets of the same priority. |
| `created_nth` | number | Optional. Its place among those created together, such as all that a proposal says. |
| `updated_at` | number |  |
| `closed_at` | number | Optional. |
| `parent` | text | Optional. |
| `duplicate_of` | text | Optional. |
| `hold` | {holder, epoch, until, length, run, paused, changed} | Optional. |
| `had` | {holder, heard, ended} | Optional. Whose hold ran out, if nobody took it since and it was not moved. |
| `claims` | number | How many times it has been claimed. |
| `put_off` | number | Optional. Not to be started before this time, in milliseconds since 1970. |
| `waiting` | yes or no | It waits on something unfinished. Kept up to date in the commit that changes what it waits on. |
| `later` | number | The latest time it or a parent is put off until. 0 if neither is. |
| `wanted` | number | Optional. How many customers want it. |
| `reopened` | number | Optional. The log position at which it was last reopened. What merged before then no longer completes it. |
| `reason` | text | Optional. Why it was closed, taken over, or completed anyway. |
| `reopened_why` | text | Optional. Why it was last opened again. |
| `completed_anyway` | yes or no | Optional. Someone completed it although something was missing. |
| `word` | {by, left, guessed, shown, tells} | Optional. An agent finished it, and what stands behind that. Gone once a person confirms it. |
| `shaken` | {at, tells} | Optional. Something that it was built on was opened again after it was finished. Gone once a person confirms it. |
| `agreed` | {by, at, n} | Optional. A person who said that it asks for the right thing, after an agent had changed that. |
| `temporary_until` | number | Optional. Removed at this time, leaving a line on its parent. |
| `summary` | text | Optional. A short account of an old closed ticket. The ticket itself is kept. |
| `origin` | {hash, untrusted} | Where its title, description and criteria came from. |
| `home` | text | Optional. The status to go back to when a hold ends. |
| `changed` | JSON | Optional. The log position at which each field last changed, for combining edits made offline. |
| `hidden` | {by, at, why} | Optional. Someone who manages the place hid what it says. |

```sh
plumbline documents make-ticket $DOC --quote "In December we open every day."
```

## Mark document as read

Keeps which version of a document you have read, so that you are shown what others change after it. Only you see this.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `documents_mark_read` |
| Command line | `plumbline documents mark-read` |
| API | `POST /api/v1/ORGANIZATION/documents.mark_read` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number | The version of the text you have read. |

```sh
plumbline documents mark-read $DOC 3
```

## Reply to comment

Answers a comment on a document. If it was settled, it is open again.

| Through | Call |
|---|---|
| MCP | `documents_reply` |
| Command line | `plumbline documents reply` |
| API | `POST /api/v1/ORGANIZATION/documents.reply` |

It takes:

| Field | Value | |
|---|---|---|
| `comment` | text |  |
| `text` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `document` | text |  |
| `place` | text |  |
| `quote` | text | Optional. The words it was made on, as they were then. Nothing if it is on the whole document. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `text` | text |  |
| `replies` | list of {by, at, text, origin} |  |
| `resolved` | {by, at} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline documents reply $COMMENT "Yes, on holidays too."
```

## Settle comment

Puts a comment aside once it is dealt with, or opens it again. Whoever wrote it and everyone who can write in the document can do this.

| Through | Call |
|---|---|
| MCP | `documents_resolve` |
| Command line | `plumbline documents resolve` |
| API | `POST /api/v1/ORGANIZATION/documents.resolve` |

It takes:

| Field | Value | |
|---|---|---|
| `comment` | text |  |
| `resolved` | yes or no | `false` opens it again. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `document` | text |  |
| `place` | text |  |
| `quote` | text | Optional. The words it was made on, as they were then. Nothing if it is on the whole document. |
| `by` | {member, client, run} |  |
| `at` | number |  |
| `text` | text |  |
| `replies` | list of {by, at, text, origin} |  |
| `resolved` | {by, at} | Optional. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline documents resolve $COMMENT true
```

## Go back to version

Makes the text of a document what it was at an earlier version. This is a new edit, so nothing is lost, and it can be taken back the same way.

| Through | Call |
|---|---|
| MCP | `documents_restore` |
| Command line | `plumbline documents restore` |
| API | `POST /api/v1/ORGANIZATION/documents.restore` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `place` | text | The team or project it belongs to, such as `team:core`. Its readers can read it. |
| `title` | text |  |
| `text` | text | Markdown. A reference such as `#k3f9a`, `pull:12` or `@name` is shown as a link with its current title and state. |
| `version` | number | How many edits its text has had. |
| `marks` | list of {comment, from, to} |  |
| `created_by` | {member, client, run} |  |
| `created_at` | number |  |
| `changed_by` | {member, client, run} |  |
| `changed_at` | number |  |
| `archived_at` | number | Optional. Since when it is put away. |
| `checked` | {by, at, version} | Optional. The last person who said that it is right, and which version they meant. |
| `origin` | {hash, untrusted} |  |

```sh
plumbline documents restore $DOC 1
```

## Edits since

The edits of a document's text after a version, in order, to bring a copy up to date.

Changes nothing.

| Through | Call |
|---|---|
| MCP | `documents_since` |
| Command line | `plumbline documents since` |
| API | `POST /api/v1/ORGANIZATION/documents.since` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number |  |

It answers:

| Field | Value | |
|---|---|---|
| `edits` | list of {document, version, place, by, at, puts, origin} | At most 200. Ask again from the last one if there are more. |
| `version` | number | The version the text has now. |

```sh
plumbline documents since $DOC $VERSION
```

## Type in document

Carries out an edit made to a certain version of the text, as an editor does while someone types. If the text has changed since, take in the edits from documents.since first. To change a passage you can quote, use documents.edit.

| Through | Call |
|---|---|
| MCP | `documents_type` |
| Command line | `plumbline documents type` |
| API | `POST /api/v1/ORGANIZATION/documents.type` |

It takes:

| Field | Value | |
|---|---|---|
| `document` | text |  |
| `version` | number | The version of the text that the places are counted in. |
| `puts` | list of {at, remove, insert} | In order, without overlap, at most 1,000. |

It answers:

| Field | Value | |
|---|---|---|
| `version` | number | The version the text has now. |

```sh
plumbline documents type $DOC $VERSION '[{"at": 0, "remove": 0, "insert": "Draft. "}]'
```
