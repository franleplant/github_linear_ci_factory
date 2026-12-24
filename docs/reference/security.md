<!-- Written by `cargo xtask generate` from the operation registry. Do not edit. -->
# Reference: security

Everything that can be done with security. [The guide](../guide/security.md) explains how it fits together.

## Advisories

What a repository published about its own vulnerabilities, newest first.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_advisories` |
| Command line | `plumbline security advisories` |
| API | `POST /api/v1/ORGANIZATION/security.advisories` |

It takes:

| Field | Value | |
|---|---|---|
| `repo` | text | The repository, by name or identifier. |
| `after` | text | Optional. |

It answers:

| Field | Value | |
|---|---|---|
| `items` | list of {id, repo, title, details, severity, affected, origin, by, at, changed_at, credit, commits, withdrawn, repo_name, report} |  |
| `next` | text | Optional. Pass as `after` to get the next page. Absent when this is the last one. |

```sh
plumbline security advisories tills
```

## Advisory

One advisory of a repository: what is affected, how badly, and which version fixes it.

Changes nothing.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_advisory` |
| Command line | `plumbline security advisory` |
| API | `POST /api/v1/ORGANIZATION/security.advisory` |

It takes:

| Field | Value | |
|---|---|---|
| `advisory` | text |  |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `details` | text | Markdown: what someone could do with it, and what to do until the fixed version is in use. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical |  |
| `affected` | list of {ecosystem, name, from, fixed} |  |
| `origin` | {hash, untrusted} |  |
| `by` | {member, client, run} | Whoever published it, or agreed that it is published once the fix merges. |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number | Optional. When it was last corrected, if it was. |
| `credit` | text | Optional. Who found the vulnerability, if they want to be named. |
| `commits` | list of text | The commits that fix it. |
| `withdrawn` | {by, at, reason} | Optional. |
| `repo_name` | text |  |
| `report` | text | Optional. The private report it came from, if you can see that. |

```sh
plumbline security advisory adv1   # refused, as there is no such advisory
```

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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
VERSION=$(plumbline security get $REPORT --only draft.version)
plumbline security get $REPORT
```

## Do not publish by itself

Takes back that an advisory is published in the moment in which the fix merges. What is written stays.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_hold_advisory` |
| Command line | `plumbline security hold-advisory` |
| API | `POST /api/v1/ORGANIZATION/security.hold_advisory` |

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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security hold-advisory $REPORT   # refused, as nobody agreed to it yet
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security let-in $REPORT $SAM
```

## Publish advisory

Says in public what is affected, how badly, and which version fixes it, now or in the moment in which the fix merges. Everyone who can read the repository can read it, and repositories that use the package are told, also those whose people cannot read this one. Only a person who manages the repository can do this.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_publish_advisory` |
| Command line | `plumbline security publish-advisory` |
| API | `POST /api/v1/ORGANIZATION/security.publish_advisory` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `version` | number | The version of the draft that you read. Refused if someone changed it since. |
| `with_fix` | yes or no | Optional. Not now, but in the moment in which the fix merges into the default branch. |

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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security publish-advisory $REPORT $VERSION --with-fix   # refused, as a person has to confirm it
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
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
| `items` | list of {id, repo, title, description, origin, by, at, severity, people, closed, fix, fixed, draft, advisory, credit, repo_name, fix_name, can_fix, can_manage, yours} |  |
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
FIX=$(plumbline security start-fix $REPORT --only fix)
```

## Withdraw advisory

Says that an advisory was a mistake, with the reason. It stays readable, and no repository is told to change anything because of it any more. Only a person who manages the repository can do this.

Has consequences that are hard to undo. Preview it first.

A person has to confirm it with their own sign-in.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_withdraw_advisory` |
| Command line | `plumbline security withdraw-advisory` |
| API | `POST /api/v1/ORGANIZATION/security.withdraw_advisory` |

It takes:

| Field | Value | |
|---|---|---|
| `advisory` | text |  |
| `reason` | text | Such as that it turned out to do no harm. Everyone who can read the advisory reads it. |

It answers:

| Field | Value | |
|---|---|---|
| `id` | text |  |
| `repo` | text | The repository it is about, by identifier. |
| `title` | text |  |
| `details` | text | Markdown: what someone could do with it, and what to do until the fixed version is in use. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical |  |
| `affected` | list of {ecosystem, name, from, fixed} |  |
| `origin` | {hash, untrusted} |  |
| `by` | {member, client, run} | Whoever published it, or agreed that it is published once the fix merges. |
| `at` | number | Milliseconds since 1970. |
| `changed_at` | number | Optional. When it was last corrected, if it was. |
| `credit` | text | Optional. Who found the vulnerability, if they want to be named. |
| `commits` | list of text | The commits that fix it. |
| `withdrawn` | {by, at, reason} | Optional. |
| `repo_name` | text |  |
| `report` | text | Optional. The private report it came from, if you can see that. |

```sh
plumbline security withdraw-advisory adv1 "It was never negative"   # refused, as a person has to confirm it
```

## Write advisory

Writes what will be said in public about a vulnerability. Those who can work on the fix can do this. Nothing is public until a person who manages the repository publishes it, and a change after they agreed needs them again.

Not settled yet: it can still change without notice.

| Through | Call |
|---|---|
| MCP | `security_write_advisory` |
| Command line | `plumbline security write-advisory` |
| API | `POST /api/v1/ORGANIZATION/security.write_advisory` |

It takes:

| Field | Value | |
|---|---|---|
| `report` | text |  |
| `title` | text | What is wrong, in a few words. |
| `details` | text | Markdown: what someone could do with it, and what to do until the fixed version is in use. |
| `severity` | unknown\|low\|medium\|high\|notice\|critical |  |
| `affected` | list of {ecosystem, name, from, fixed} | Which versions have it, and which version fixes it. At least one. |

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
| `draft` | {version, title, details, severity, affected, origin, by, at, agreed} | Optional. What will be said in public. |
| `advisory` | text | Optional. The advisory that was published for it, by identifier. |
| `credit` | text | Optional. The name to thank in the advisory. The reporter decides, and nobody is named without it. |
| `repo_name` | text | The name of the repository. |
| `fix_name` | text | Optional. The name of the private copy in which it is fixed, if you can see that. |
| `can_fix` | yes or no | You can start the fix, or work on it. |
| `can_manage` | yes or no | You manage the repository, so you decide what happens with this. |
| `yours` | yes or no | You wrote it, so you decide whether you are thanked. |

```sh
plumbline security write-advisory $REPORT "Prices can be negative" "Anyone could be paid for ordering. Until you update, refuse amounts below zero." high '[{"ecosystem": "crates.io", "name": "tills", "from": "1.1.0", "fixed": "1.3.0"}]'
```
