<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: security

Everything that can be done with security. [The guide](../guide/security.md) explains how it fits together.

## Close private report

Says that a private report needs no fix, with the reason. It stays private, and can be opened again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_close_report` |
| Command line | `plumbline security close-report` |
| API | `POST /api/v1/ORGANIZATION/security.close_report` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `reason` | text | Why nothing has to be fixed. Whoever wrote the report reads it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security close-report $REPORT "The shop checks this when it packs the order."
```

## Edit private report

Changes the title, the text or the severity of a private report. Whoever wrote it can do this, and those who manage the repository.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_edit_report` |
| Command line | `plumbline security edit-report` |
| API | `POST /api/v1/ORGANIZATION/security.edit_report` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `title` | text | Optional. |
| `description` | text | Optional. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security edit-report $REPORT --severity critical
```

## Private report

One private report of a vulnerability. What was said about it is in chat.read, with vulnerability: and its identifier.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_get` |
| Command line | `plumbline security get` |
| API | `POST /api/v1/ORGANIZATION/security.get` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security get $REPORT
```

## Let someone in

Lets a member see a private report and work on its fix, or takes that away. Those who manage the repository see it anyway.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_let_in` |
| Command line | `plumbline security let-in` |
| API | `POST /api/v1/ORGANIZATION/security.let_in` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `member` | text |  |
| `remove` | yes or no | Optional. Takes the access away instead. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security let-in $REPORT $SAM
```

## Open report again

Opens a private report that was closed.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_reopen_report` |
| Command line | `plumbline security reopen-report` |
| API | `POST /api/v1/ORGANIZATION/security.reopen_report` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security reopen-report $REPORT
```

## Report a vulnerability

Tells those who manage a repository about a vulnerability in private. Only you, they, and those they let in can see it. Answers come in the discussion of the report. Do not open a ticket for it, because others could read that.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_report` |
| Command line | `plumbline security report` |
| API | `POST /api/v1/ORGANIZATION/security.report` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `title` | text | What is wrong, in a few words. |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
REPORT=$(plumbline security report tills "Prices can be negative" "Order -1 loaves, and the shop pays you." --severity high --only id)
```

## Private reports

The private reports of vulnerabilities that you can see, newest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_reports` |
| Command line | `plumbline security reports` |
| API | `POST /api/v1/ORGANIZATION/security.reports` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | Optional. Only those about one repository, by name or identifier. |
| `closed` | yes or no | Optional. Those that are closed, and not those that are open. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, repo, title, description, origin, by, at, severity, people, closed, fix, fixed, credit, repo_name, fix_name, can_fix, can_manage, yours} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline security reports
```

## Choose how you are thanked

Says which name the advisory thanks for a report, or that it names nobody. Only whoever wrote the report decides that.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_set_credit` |
| Command line | `plumbline security set-credit` |
| API | `POST /api/v1/ORGANIZATION/security.set_credit` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `name` | text | Optional. As it should stand in the advisory. Nobody is named if you leave it out. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security set-credit $REPORT --name "Sam of Example"
```

## Start the fix

Makes a private copy of the repository to fix a vulnerability in. Only those who see the report see it, with its branches, pull requests and checks. The rules of the repository hold there too. What merges in the copy merges in the repository at the same moment, and everyone who can read that can read the fix from then on.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_start_fix` |
| Command line | `plumbline security start-fix` |
| API | `POST /api/v1/ORGANIZATION/security.start_fix` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `description` | text | Markdown: what goes wrong, how to see it, and what someone could do with it. |
| `origin` | {hash, untrusted} | Reports count as written outside, whoever wrote them, until a person accepts them. |
| `by` | {member, client, run} |  |
| `at` | number | Milliseconds since 1970. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical | Optional. How bad it is, as far as anyone has said. |
| `people` | list of text | Members who were let in, apart from the reporter and those who manage the repository. |
| `closed` | {by, at, reason} | Optional. |
| `fix` | text | Optional. The private copy of the repository in which it is fixed, by identifier. |
| `fixed` | list of {branch, commit, at} | Optional. Where the fix was merged. It is public from then on. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
FIX=$(plumbline security start-fix $REPORT --only fix)
```
