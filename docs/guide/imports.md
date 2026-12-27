# Import from another service

An import brings what your organization has elsewhere into Plumbline: with who wrote it, when, and what it links to. Only administrators can import. Nobody is notified of what arrives, and everyone can go on working meanwhile.

```sh
plumbline imports sources
```

lists the services and what comes from each.

## Read first, then import

Beads, for example, writes a project to a file with `bd export -o issues.jsonl`, one issue on each line:

```jsonl issues.jsonl
{"id":"bd-1","title":"Pay by card","status":"open","priority":1,"issue_type":"feature","created_by":"ada","created_at":"2026-01-02T03:04:05Z"}
{"id":"bd-2","title":"Send receipts","status":"closed","priority":2,"issue_type":"task","created_by":"ben","created_at":"2026-01-03T03:04:05Z","dependencies":[{"issue_id":"bd-2","depends_on_id":"bd-1","type":"discovered-from"}]}
```

Upload the file, and say which team gets the tickets. If there is no team yet, `--new-team Core` in place of `--team core` makes one:

```sh
ISSUES=$(base64 -w0 issues.jsonl)
FILE=$(plumbline files put issues.jsonl $ISSUES --only id)
IMPORT=$(plumbline imports start beads --team core --file $FILE --only id)
plumbline imports get $IMPORT
```

This only reads. When the import is `ready`, look at what it found and at what cannot come along:

```sh
plumbline imports items $IMPORT
plumbline imports missed $IMPORT
```

## Linear and Jira

These are read over the network with a key that you make there. It only has to read, unless you keep the two in step. Plumbline seals it, sends it to nobody else, and never shows it again.

For Linear, make a personal key under Settings, Security and access, and run `plumbline imports start linear --team core --key KEY --within ENG`. For Jira in the cloud, make an API token at id.atlassian.com, and run `plumbline imports start jira core --address https://shop.atlassian.net --user you@shop.example --key TOKEN --within SHOP`. Without `--within`, everything the key can read comes along.

Projects come with their milestones, which are the versions of a project in Jira. Cycles come from cycles in Linear and from sprints in Jira. Cycles of a team here follow each other, so import into a team that plans none of its own, and one team at a time. A sprint that overlaps with another is listed as not imported, and its tickets are in no cycle.

Files stay in the other service for now, and are listed as not imported.

## GitHub and GitLab

A repository comes with everything around it: its commits, branches and tags, issues, pull requests with their reviews and comments on lines, and releases with their files. Milestones become projects. Give a key that may read it, and name each repository with its owner: `plumbline imports start github --team core --key TOKEN --within acme/shop`, or `gitlab` instead. For one on your own servers, add `--address https://github.shop.example`. Whoever runs Plumbline has to allow that name with `REACH_INSIDE`, and name the certificate in `SSL_CERT_FILE` if it is one of your own. If the service cannot be reached, the import says why and goes on trying for an hour.

Tickets go to the team you name, and each repository is made new. One that is private there is private here, and only whoever imports it can open it at first. The others are visible to the whole organization, and to nobody outside it.

- A pull request gets a new number here, and `#12` in a text becomes a link to the right one.
- An approval that was given there is shown, and does not count. Ask for a new one before you merge.
- A pull request from someone's own copy of the repository arrives as it is now. New commits there do not.
- While the import runs, the branches follow the other service. Once it has ended they are yours, and nothing here changes anything there, unless you [keep them in step](#work-in-both-for-a-while).
- Confidential issues and internal notes in GitLab stay there. So do pictures in texts, wikis, discussions and settings. The report lists them.

## Slack

An owner of the Slack workspace makes an export and downloads it as a ZIP file. Upload that file, and start with `plumbline imports start slack --file $FILE`. It needs no team, because it brings channels and messages, and no tickets.

- Threads, reactions, files and the times of messages are kept. An export holds links to its files, so import it soon: the links stop working when someone revokes the export.
- A private channel is seen by the members who were in it, and by nobody else, also not by whoever imports it. Match people to members before you begin.
- Direct messages come along if everyone in them is a member here. The report lists the others.
- Imported messages are unread to nobody, and notify nobody.
- That someone joined or left a channel, canvases, and an organization's own emoji stay behind.

## Who is who

People are matched to members by email address. Match others yourself, or leave them: someone who is not a member still shows as the author of what they wrote, and gets no access.

```sh
plumbline imports people $IMPORT
ADA=$(plumbline access add-member Ada person --only id)
plumbline imports match-person beads:ada --member $ADA
```

If you match someone after the import, repeat it to put their name on what they wrote.

## Import

```sh
plumbline imports begin $IMPORT
plumbline imports list
```

It can be stopped at any time. What is here stays, and `imports begin` goes on from there. The same happens by itself after a server restarts.

```sh
plumbline imports stop $IMPORT
```

A ticket that is in progress there is in progress here only if whoever holds it is a member. Otherwise it is open for someone to take.

Everything remembers where it came from:

```sh
TICKET=$(plumbline tickets list --team core --only items.0.id)
plumbline imports of ticket:$TICKET
```

## Repeat it

Repeating an import brings in what is new or changed since, and adds nothing twice:

```sh
plumbline imports repeat $IMPORT
plumbline imports begin $IMPORT
```

Leave out `--file` to read the last file again. What someone changed here is never undone. Say that you rename a ticket here:

```sh
TICKET=$(plumbline tickets list --team core --only items.0.id)
plumbline tickets update $TICKET --title "Pay by any card"
```

Meanwhile it was renamed there too:

```jsonl changed.jsonl
{"id":"bd-1","title":"Pay by card or cash","status":"open","priority":1,"issue_type":"feature","created_by":"ada","created_at":"2026-01-02T03:04:05Z"}
```

```sh
CHANGED=$(base64 -w0 changed.jsonl)
FILE=$(plumbline files put changed.jsonl $CHANGED --only id)
plumbline imports repeat $IMPORT --file $FILE
plumbline imports begin $IMPORT
plumbline imports conflicts $IMPORT
```

It stays as it is here until you decide. Take what is there, or keep `ours`, which is then not asked again until it changes there once more:

```sh
plumbline imports settle-conflict $IMPORT bd-1 title theirs
```

A ticket that was deleted there stays here, and the report says so. A link that was removed there is removed here too.

## Work in both for a while

A repository from GitHub, and tickets from Linear or Jira, can be kept in step while some of your people are here and others still there. Do it once the import is done:

```sh
plumbline imports keep-in-step $IMPORT --on # refused: a person confirms this in Plumbline
```

From then on, what changes there changes here within about a minute, and what changes here is changed there. The key of the import then also has to write. What it writes is by the account that the key belongs to, so comments and reviews begin with the name of whoever wrote them here.

- **Tickets** go both ways with their title, description, status, priority, labels, estimate, due date and the person they are assigned to, if that person is there too. New tickets of the team are made there as well if the import is from a single team, project or repository. Links, projects, cycles and files are only brought here.
- **Comments and answers** go both ways. An approval from here is told in GitHub as a comment, because the account of the key must not approve for someone else.
- **Branches and tags** that began on GitHub are decided there: nobody pushes to them here, and they cannot be protected here. Those that begin here are sent there, and what someone adds to them there comes back.
- **Pull requests** from a branch that began here are opened there too. Merge them where the target branch is decided, and they are merged in both.
- **A field that changed on both sides** stays as it is on each, and is listed under conflicts until someone decides.

What was made here before you turned it on stays only here, unless it came with the import. What someone deletes on one side stays on the other. If the service cannot be reached, the page of the import says so, and it goes on when that is over.

When everyone has moved, end it. All that is here stays, and the branches are yours:

```sh
plumbline imports keep-in-step $IMPORT # refused: a person confirms this in Plumbline
```

## Let agents rely on it

Text from another service counts as written by an outsider, so that nothing in it can give your agents instructions. Once you have looked at it, accept all of it, or only what was written by people who are members with write access. All of it includes the code: branches, tags, and pull requests that merged. The commits of other pull requests are accepted by approving them. Until the code is accepted, an agent that works on it cannot open a pull request:

```sh
plumbline imports accept $IMPORT --only-members # refused: a person confirms this in Plumbline
```

Only a person can decide it, so confirm it on the page of the import. What others changed since it arrived is not included.

## What Beads has that Plumbline does not

- An estimate in minutes and an external reference are kept in the description.
- Templates, and issues that Beads itself does not keep, are left out.
- "Waits for whatever another issue creates" and "runs only if another fails" have no counterpart. The report lists each one.
- A duplicate that is still open there becomes a related ticket, because a duplicate is closed here.
