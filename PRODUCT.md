# Plumbline: product requirements

Plumbline is a working name. It is one product for building software with people and agents. It covers what teams use GitHub, Linear or Jira, CircleCI or GitHub Actions, Slack, and an agent factory for today.

This document says what the product does and what its users can rely on. It does not choose an architecture, languages, or proof tools.

## Contents

1. [The problem](#1-the-problem)
2. [Principles](#2-principles)
3. [Who uses it](#3-who-uses-it)
4. [Vocabulary](#4-vocabulary)
5. [How it fits together: key journeys](#5-how-it-fits-together-key-journeys)
6. [Guarantees](#6-guarantees)
7. [Requirements by area](#7-requirements-by-area)
   - [Accounts and permissions (ACC)](#71-accounts-and-permissions-acc)
   - [Code hosting (CODE)](#72-code-hosting-code)
   - [Pull requests (PR)](#73-pull-requests-pr)
   - [Evidence (EV)](#74-evidence-ev)
   - [Merge queue (MQ)](#75-merge-queue-mq)
   - [Tickets (TKT)](#76-tickets-tkt)
   - [Planning (PLAN)](#77-planning-plan)
   - [Workflows (WF)](#78-workflows-wf)
   - [Continuous integration and delivery (CI)](#79-continuous-integration-and-delivery-ci)
   - [Agent factory (FAC)](#710-agent-factory-fac)
   - [Chat (CHAT)](#711-chat-chat)
   - [MCP, API, and command line (MCP)](#712-mcp-api-and-command-line-mcp)
   - [Home, inbox, and search (NAV)](#713-home-inbox-and-search-nav)
   - [Administration, import, and export (ADM)](#714-administration-import-and-export-adm)
   - [Qualities of the whole product (QUAL)](#715-qualities-of-the-whole-product-qual)
   - [Lifecycles (LIFE)](#716-lifecycles-life)
8. [Outside the product](#8-outside-the-product)
9. [When the product is complete](#9-when-the-product-is-complete)
10. [Changing this document](#10-changing-this-document)

## 1. The problem

Agents now write code faster than people can read it. The tools around the code were built for a different world, and they fail in four ways.

**Review asks for the wrong thing.** A pull request opens on a list of changed lines. The reviewer has to work out from those lines whether the change does what was asked. As changes multiply, reviewers either become the bottleneck or approve without looking. What they need first is the reason to believe the change is right, and how strong that reason is.

**Work is scattered.** The request is in chat, the plan is in a tracker, the code is in a host, the results are in a CI service, and the agent ran somewhere else. People carry context between them by hand. Agents lose it.

**Agents are guests.** They reach each tool through a partial integration, with borrowed credentials and no shared memory of who is doing what. Two agents pick up the same task. Nobody can say what an agent was allowed to do or why it did it.

**Nobody can follow the agents.** Most of what agents write, they write to each other. They invent words that people do not know and rules that nobody asked for, and a person is stopped by a rule whose purpose no one can explain. The record is complete and too dense to read, so odd behavior goes unseen.

Plumbline puts the request, the plan, the code, the checks, the evidence, the conversation, and the agents in one place, where each is linked to the others and where people and agents have the same abilities.

## 2. Principles

These settle arguments when a requirement is unclear.

1. **Evidence first, code second.** The main view of a change answers "why should I believe this is right?". Code is always one step away and never hidden, but it is not the opening view.
2. **Say exactly how strong the evidence is.** A proof, a bounded check, a test, a recording, and a claim are different things. The product never presents one as another.
3. **People and agents are equals in ability, not in authority.** Anything a person can do on screen, an agent can do through MCP. What each may do is set by permissions.
4. **One object, one conversation, one history.** A ticket, pull request, or run looks the same and has the same discussion wherever it appears.
5. **Human attention is the scarce resource.** People are asked only for decisions that need them. Bots are quiet by default.
6. **Automation is ordinary.** Checks, deployments, and agent runs are one kind of thing, a workflow, built and watched in one way.
7. **Unattended work must be possible.** With the right policy, a change can go from request to merged with no person involved, and a person can later see precisely why it was allowed.
8. **People can follow.** However many agents work, a person can find out in minutes what is being done in their name, for whom, and why. A feature that lets agents do more also shows people what they did.

## 3. Who uses it

| User | What they come for |
|---|---|
| **Builder** | Turns intent into merged changes, writing code or directing agents. |
| **Reviewer** | Decides whether a change should land, quickly and with justified confidence. |
| **Planner** | Decides what matters, sequences it, and sees honest progress. |
| **Fleet lead** | Turns goals into work for many agents, answers what only a person can, and still understands what is done in their name. |
| **Factory operator** | Designs workflows and agents, watches cost and quality, and improves them. |
| **Administrator** | Controls access, secrets, policy, and audit. |
| **Agent** | Finds ready work, understands it, does it, proves it, and hands it over. |
| **Outside contributor** | Reports a problem or proposes a change to a public repository without being trusted. |

An agent is a full user in this document. "Anyone" includes agents unless a requirement says "person".

## 4. Vocabulary

| Term | Meaning |
|---|---|
| **Organization** | The top-level home for members, repositories, teams, channels, and policy. |
| **Team** | A group of members with its own tickets, cycles, and channels. |
| **Repository** | A Git repository with its settings and history. |
| **Ticket** | A unit of work. It can depend on other tickets. |
| **Project** | A set of tickets with a goal and a target date. |
| **Goal** | What a project, or a group of projects, is meant to achieve, in words a person wrote or agreed to (PLAN-6, PLAN-7). |
| **Pull request** | A proposed change to a branch, with its evidence and discussion. |
| **Claim** | A statement about a change that can be true or false, such as "a retried payment is never charged twice". |
| **Evidence** | A recorded result that supports or contradicts a claim. |
| **Supported** | Said of a claim that meets the test in EV-4. |
| **Check** | A workflow step that gives a pass or fail result about an exact version. |
| **Artifact** | A file produced by a run, such as a video, report, build, or proof log. |
| **Workflow** | A saved automation: triggers, conditions, and steps. |
| **Run** | One execution of a workflow. |
| **Agent** | A named, configured non-human member that can carry out steps and hold conversations. |
| **Sponsor** | The person or team accountable for an agent. |
| **Owner** | Used with its subject: an organization owner, a code owner (CODE-9), or a workflow owner (ACC-12). |
| **Bot** | Anything that posts without a person writing it: agents, workflows, and connected clients. |
| **Decision** | A question put to a person with defined options, which work may be waiting on. It is one kind of object wherever it is asked or answered. |
| **Lease** | A time-limited exclusive hold on a ticket. |
| **Trusted, untrusted** | Whether content or a run may be relied on for actions with consequences. Defined in ACC-14. |
| **Outsider** | Someone signed in who has no access to the object beyond what the public has. |
| **Policy** | Rules that say what must be true before something is allowed, such as a merge or a deployment. |

## 5. How it fits together: key journeys

Each journey must work from start to finish in the shipped product, and each is demonstrated by a recording (see section 9).

**J1. From a chat message to a merged change, unattended.** A team member reports a bug in a channel. A workflow turns the message into a ticket, checks for duplicates, and replies in the thread with a link. An agent claims the ticket, reproduces the bug on video, fixes it, records the fixed behavior, and opens a pull request. A different agent reviews it. Policy is satisfied, the merge queue tests it with everything ahead of it, and it merges. The ticket closes and the original thread gets the before and after recording. No person acted, and the pull request shows which rule allowed that.

**J2. A reviewer decides in minutes.** A reviewer opens a pull request that changes 2,000 lines. The first screen shows what was asked, four claims with the strength of support for each, a before and after recording, and three critical pieces of code with the reason each was picked. One claim is only asserted. The reviewer asks for proof of it, the author agent supplies it, and the reviewer approves.

**J3. A change that weakens its own checks is caught.** An agent makes a failing check pass by loosening the property it tests. The pull request opens with a warning that names the weakened check and shows the old and new statement. Policy requires a person to accept it.

**J4. A swarm works through a plan.** A planner writes a goal. An agent breaks it into forty tickets with dependencies. Ten agents take ready tickets at once and none collide. One agent stops responding, its lease expires, and another continues from its notes. Follow-up work found along the way becomes new tickets linked to where they were found.

**J5. Someone builds a workflow without documentation.** A person describes an automation in a sentence. The product drafts it. They adjust it on the canvas, test it against a real event from last week without causing side effects, see what it would have done and what it would have cost, and turn it on.

**J6. A bad combination never lands.** Two pull requests each pass alone and fail together. The merge queue finds out before either reaches the main branch, removes the one responsible, explains why with the failing evidence, and merges the rest.

**J7. An agent does everything a person can.** Using only MCP, an agent creates a repository, proposes a policy that a person agrees to, plans work, ships a change, builds a workflow, and answers a question in chat. A person watching the screen sees each step appear as it happens.

**J8. A team moves in.** An administrator imports repositories, issues, pull requests, chat history, and pipelines from existing tools, and gets a report of exactly what did not carry over.

**J9. An outsider contributes safely.** Someone without membership opens a pull request from a fork. Checks run with no access to secrets. Text in the pull request that tries to instruct an agent does not gain any ability the outsider lacks.

**J10. An incident is investigated.** An alert arrives from an outside monitor. A workflow opens a ticket and a channel, an agent traces the likely cause to a merged pull request, and proposes a revert with evidence that the revert fixes the problem. A person approves, and the revert goes to the front of the queue.

**J11. One person steers many agents.** Someone comes back on Monday to forty agents that worked all weekend. One screen says what changed, what was decided without them, and what it cost. They answer once a question that six agents asked. They send one result back with a correction, and it holds for later work too. They change a goal in one sentence, see which work that stops and which it redirects, and agree. They look at two changes picked at random from those that merged with no person involved. It takes ten minutes, and they read no code and no agent's transcript unless they choose to.

## 6. Guarantees

These are promises to users that hold at all times, including during failures, retries, and simultaneous actions. They are the statements about Plumbline itself that most need rigorous proof. If a requirement in section 7 appears to conflict with a guarantee, the guarantee wins.

| ID | Guarantee |
|---|---|
| **G1** | A protected branch only ever moves to a state whose exact contents passed every check its policy requires. No bypass can skip this. |
| **G2** | A pull request merges at most once, and only if, at the moment of merging, every condition of the policy was met or was covered by a recorded bypass that the policy permits. |
| **G3** | At most one holder has a valid lease on a ticket at any time. A holder whose lease expired cannot change the ticket as if they still held it. |
| **G4** | A ticket is listed as ready exactly when it is in the not started category, unheld, not put off, and everything it depends on has finished, as defined in TKT-5 and TKT-6. It becomes ready with no one acting. |
| **G5** | The waits that decide readiness never form a cycle. This covers blocking, parent, and duplicate links, waits a child inherits from its parents, and waits on and between pull requests (TKT-7). Waits on dates, runs, and decisions are not part of it, and TKT-10 shows them. |
| **G6** | Evidence shown as current was produced from the exact version being viewed, or from inputs shown to be identical (EV-9, CI-4). Anything else is marked out of date. |
| **G7** | The strength shown for a claim is never higher than what the evidence established about that claim, for the product and not only for a model of it. Where no independent reviewer has accepted that the evidence matches the claim, that is shown with the strength. |
| **G8** | No one, including an agent, sees or does something their permissions do not allow, through any route: screen, MCP, API, command line, search, notification, link preview, or agent run. |
| **G9** | A run never has more authority than both its workflow and its accountable owner or sponsor have at the moment of each action. |
| **G10** | For each accepted event, every matching workflow that was on when the event was accepted either starts exactly one run or records exactly one reason it did not, such as an overlap rule, a limit, or being switched off since. Replaying an event on purpose is a new start, linked to the first. |
| **G11** | A step's effects inside Plumbline, such as creating a ticket or posting a message, happen once even if the step is retried. |
| **G12** | Once a message, comment, or edit is shown as sent, it is not lost. It goes away only if someone permitted deletes it or a retention setting removes it. All readers of a conversation see the same messages in the same order. |
| **G13** | Every change to an object has an unalterable record, kept as long as the object, of who made it, on whose behalf, when, and through which route. |
| **G14** | A secret is never given to a step that does not name it, or to a run that has executed or read untrusted content, whoever started it, unless that exact content was accepted as described in ACC-14. Where a secret's value, plain or in a common encoding, appears in logs, text artifacts, transcripts, or agent context, it is hidden. This does not cover a trusted step that deliberately disguises a secret it was given. |
| **G15** | Everything that can be done on screen can be done through MCP with the same rules and the same result, except the listed exceptions in MCP-3 and the record of which route was used. |
| **G16** | A run never spends beyond its budget. The largest possible cost of each model request or command is set aside before it starts, and it does not start if the budget cannot cover it. The cost of cleanup steps is set aside when the run starts. |
| **G17** | Every run traces back, through every agent and workflow that passed the work on, to a person's own request or to a workflow or standing request with an accountable owner. Where an outside agent (FAC-4) asked and nothing earlier is known, the chain ends at that agent and its sponsor, and is marked so. No run exists without such a chain. |

## 7. Requirements by area

Every requirement is required. There are no optional or later items. Identifiers are permanent, so other documents, tickets, and evidence can refer to them.

### 7.1 Accounts and permissions (ACC)

- **ACC-1 Sign up and sign in.** People sign in with a passkey, or with email and password plus a second factor. Organizations can require single sign-on through a standard identity provider and have members added and removed by it automatically.
- **ACC-2 Organizations.** A person can belong to several organizations and switch between them without signing in again. Nothing crosses between organizations unless it is public or deliberately shared (CHAT-13).
- **ACC-3 Roles.** An organization has owners, administrators, members, and guests. Guests see only what they are invited to. Repositories, teams, and private channels have their own access levels: read, write, and manage. ACC-13 says what each allows.
- **ACC-4 Agents as members.** An agent has a name, picture, profile, sponsor, and permissions. It is visibly an agent everywhere it appears. It can be mentioned, assigned, and messaged like a person, with the limits in CHAT-17.
- **ACC-5 Accountability.** Each agent action shows the agent, its sponsor, and the run it came from. If a sponsor or workflow owner leaves, their agents and workflows pause until someone else takes them over.
  - All agents of someone can go to another person or a team in one step, also when that someone is removed or leaves, so that the agents go on without a pause. Whoever takes them on is told once for all of them, and finds them in one list.
  - Agents can do no more than whoever answers for them (ACC-12), so they may lose access. Whoever hands them over first sees where, and can give the new one the same access where they manage the place. Only places that they can see themselves are named. What a role gives, such as that of a guest, is not compared.
  - Where nobody was named, such as when an identity provider removed the person, those who manage members have one line in the inbox for all agents that stopped, until someone answers for them. An agent whose whole team left is not in that line.
- **ACC-6 Limited credentials.** Anyone can create access tokens limited by ability, by repository or team, and by expiry. The token list shows when each was last used and can revoke any of them immediately.
  - Before tokens in use run out, whoever answers for them is told in the inbox, in one line for all: their own, and those of agents that they or a team of theirs sponsor. While someone else answers for them, that person is told about the tokens of their agents instead (NAV-14). This comes in the last tenth of a token's time, a week before its end at most, and stays for a week after it.
  - Only a person, in person (ACC-11), can let such tokens work longer. The secret stays the same and the token can do no more than before, so nothing changes in the program that uses it. They can also say that a token may end, and are not asked about it again.
  - A token made through another token never outlasts that one, also when it is kept longer. A program whose token ran out is told so, and what helps.
  - Keys of connected services and model providers are covered in FAC-19.
- **ACC-7 Explain access.** For any member and any object, someone with manage access can ask "can they do this, and why?" and get the rule responsible. When an action is refused, the message says which permission is missing and who can grant it, unless that would reveal something private exists. An agent can ask for it from there (FAC-8).
- **ACC-8 Audit log.** Administrators can search and export a tamper-evident log of security-relevant and administrative actions, filtered by member, agent, object, and time.
- **ACC-9 Signed-in devices.** People can see their signed-in devices and sign any of them out.
- **ACC-10 Account recovery and removal.** A person can recover their account without support staff. A person can delete their account. Their contributions remain, shown under a neutral name.
- **ACC-11 Acting for a person.** Anything done through an access token or connected client is shown as done by that client for that person, never as written by the person. It never satisfies a rule that requires a person. Such rules are met only by that person confirming in Plumbline with their own sign-in.
- **ACC-12 Limits on authority.** Every workflow has an accountable owner, who stands in as sponsor for steps without an agent. No one can grant what they do not have. An agent can never raise its own permissions, limits, or budget, change its own sponsor, or do any of these for an agent it started. Authority is checked when each action happens, so a run loses what its owner or sponsor loses.
- **ACC-13 What each level allows.** Each level includes those to its left. The first two columns apply only to public repositories.

  | Action | Anyone, not signed in | Outsider | Read | Write | Manage |
  |---|---|---|---|---|---|
  | View code, pull requests, evidence, check results, and tickets not marked private | Yes | Yes | Yes | Yes | Yes |
  | Comment, open a ticket, open a pull request from a fork | | Yes | Yes | Yes | Yes |
  | View agent transcripts, within FAC-13 | | | Yes | Yes | Yes |
  | Push to unprotected branches, claim and edit tickets | | | | Yes | Yes |
  | Give an approval that counts, add to the merge queue | | | | Yes | Yes |
  | Start an agent or a workflow that offers it | | | | Yes | Yes |
  | Answer a decision that names no one | | | | Yes | Yes |
  | Accept untrusted content (ACC-14) | | | | Person | Person |
  | Turn on or change a workflow outside a pull request, within CODE-18 and FAC-28 | | | | | Yes |
  | Store a secret | | | | | Yes |
  | Let a workflow use a secret (CODE-18) | | | | | Person |
  | Open a terminal in a run, stop anyone's run | | | | | Yes |
  | Change access | | | | | Yes |
  | Change policy, critical markings, or code owners (FAC-28) | | | | | Person |
  | Close a flag, which an agent's sponsor can also do (FAC-30) | | | | | Person |
  | Accept a change to its own rules (CODE-17) or a wider workflow (CODE-18), bypass if policy names them | | | | | Person |

  "Person" means the action needs a person with that level, as in ACC-11. For an action that is not in the table, the requirement that describes it says who may do it. Other actions are open to agents given the level, except that no agent can open a terminal in a run (CI-17). A guest has read or write where invited. A workflow can offer itself to lower levels (FAC-26). Administrators have manage access to every repository and team, and control members, organization policy, budgets, and the emergency stop. Owners can also appoint administrators and delete the organization. An agent cannot take manage access away from a person. An organization always has an owner who is a person. The last one hands it over to another person or deletes it before leaving or giving up the role, and an identity provider cannot remove them. Neither owners nor administrators can read private channels or direct messages they are not in, except through a recorded export that the organization has announced to its members.
- **ACC-14 Trust.** Content is untrusted when it comes from someone without write access to the repository or team concerned, from a web page an agent read, or from an outside service or tool. An organization can choose to trust all its members. An administrator can accept an import (ADM-4) as a whole, or only what was written by authors matched to members with write access. Outside packages count as part of the repository when their exact versions are recorded in it. A run becomes untrusted when it executes or reads untrusted content, and everything it produces from then on is untrusted, including tickets, code, and memory. Content stays untrusted, however often it is rewritten, until that exact content is accepted. A person with write access accepts it directly, or by approving a pull request that contains it. A policy for unattended merging can also accept it for the branch it merges into, if a person with manage access set the policy to allow untrusted changes. The record then says it was accepted by policy, and the setting warns that such code will run with that branch's secrets. Untrusted content is marked wherever it appears.
- **ACC-15 Teams inside teams.** A team can belong to another team. Access given to a team reaches the teams inside it, and never the other way. A circle of teams is refused, with the circle shown.
  - Placing a team inside another needs manage access to the outer one, within ACC-12. So does linking a team to a group of the identity provider.
  - Membership of a team can follow a group in the organization's identity provider (ACC-1). Such a team says so, and its people are changed there and not here. Agents can still be added to it here.
  - Before a team is moved, whoever moves it sees who gains and who loses access to what. "Every member" of a team that sponsors an agent (CHAT-17) includes the teams inside it.
- **ACC-16 Access reviews.** An organization can have access confirmed at set times: for people, guests, agents, tokens, connections, and secrets.
  - Each is put to a person who manages it, with when it was last used, where it came from, and what it reaches. Things not used are listed first.
  - Nobody confirms their own access, unless there is no one else, which the review then says.
  - What nobody confirms in time is listed for administrators, or ends if policy says so. It never ends the access of an organization's last owner who is a person (ACC-13).
  - Each review is kept with who confirmed what, and can be exported for an auditor.

### 7.2 Code hosting (CODE)

- **CODE-1 Standard Git.** Repositories work with unmodified Git clients over HTTPS and SSH, including clone, shallow and partial clone, fetch, push, tags, submodules, and large file storage.
- **CODE-2 Visibility.** A repository is public, visible to the organization, or private. Changing visibility warns about its consequences.
- **CODE-3 Browse.** Anyone with access can browse files at any branch, tag, or commit, with highlighting, line links that stay valid, rendered Markdown, images, notebooks, and diagrams, and sensible handling of very large and binary files.
- **CODE-4 History.** File history, line-by-line authorship, commit views, and comparison between any two points. From any line, a reader can reach the pull request, ticket, and evidence that explain it.
- **CODE-5 Code search.** Search by text, regular expression, file path, and symbol, across all repositories the searcher can access. Go to definition and find references work for the languages listed in the product's documentation, which must include at least Rust, TypeScript, Python, Go, Java, and Lean.
- **CODE-6 Edit in the browser.** People can edit, add, move, and delete files and propose the result as a pull request without a local clone.
- **CODE-7 Forks.** Anyone can fork a repository they can read, keep the fork up to date, and propose changes back.
- **CODE-8 Branch policy.** Rules apply to branches by name or pattern: who can push, whether the merge queue is required, required checks, required evidence, required approvals, linear history, and signed commits. Rules can be tried in a report-only mode first. Policy can let named people bypass approvals, evidence, or queue order, with a reason that is recorded. Required checks cannot be bypassed. Removing one means changing the policy, which is itself recorded.
- **CODE-9 Ownership.** Paths have owners, who can be people, teams, or agents. Owners are asked to review changes to their paths.
- **CODE-10 Critical paths.** A repository can mark paths, symbols, or line ranges as critical, with a reason. Critical markings raise what policy demands and feed the evidence view (EV-12).
- **CODE-11 Signatures.** Commits and tags show whether they are signed and by whom. Commits made by Plumbline are signed.
- **CODE-12 Releases.** A release has a tag, notes, and downloadable files. Notes can be drafted from the merged pull requests and tickets. A release links to the evidence for everything in it.
- **CODE-13 Secret detection.** Pushes containing recognizable credentials are blocked with an explanation. Someone with manage access can override with a reason. Existing history is scanned too.
- **CODE-14 Dependencies.** Each repository shows its dependencies, their licenses, and known vulnerabilities, updated as advisories are published.
- **CODE-15 Mirrors.** A repository can mirror to or from an external Git host, with visible status and errors. A branch whose contents are decided by an outside host is marked as externally controlled. It cannot be protected, and G1 is not claimed for it.
- **CODE-16 Lifecycle.** Repositories can be renamed, transferred, archived, and deleted. Old links redirect after a rename or transfer. Deleted repositories can be restored for 30 days.
- **CODE-17 Judged by the target's rules.** A pull request is judged by the policy, required checks, code owners, and critical markings of the branch it targets, never by its own edited copy. If it edits the definition of a required check, both versions run and both results are shown, and the target's version must pass unless a person with manage access accepts the edit. A change that edits any of these rules needs such a person and never merges unattended. Ordinary changes to tests are not edits to a check, and are covered by EV-10.
- **CODE-18 Workflows cannot widen themselves.** Some changes take effect only after a person with manage access accepts exactly that change. These are adding a workflow or agent, widening its permissions, secrets, network access, or triggers, and changing a step that receives a secret. Until then the earlier version stays in force everywhere, including for runs on the pull request's own branch, and a new workflow does not run. Someone testing such a change can use WF-7. A new workflow that only reads its own repository and receives no secrets needs no acceptance.
  - This list is for workflows and agents kept in a repository. For those kept in the organization (WF-5), anyone with manage access, including an agent, can add, widen, or turn on one without a person, within what they may do themselves.
  - When an agent adds one, its sponsor becomes the accountable owner and is told. When an agent changes one that exists, its owner stays the same and is told.
  - A workflow or agent can do, reach, and spend only what every agent that added or changed it may do itself, checked at each action (ACC-12), and no more than the run that made each change could at that moment. That includes network addresses and tools. What a run could do is recorded as kinds of action and places, so something made later in such a place is included.
  - When a person with manage access accepts it as it stands, or takes it over, the agents before that no longer count. This can allow no more than that person may do at that moment, and the page shows what that is before they accept.
  - An agent that added or changed a component (WF-18) counts for every workflow and agent that uses that version of it, from the moment they use it.
  - An agent can change a workflow, an agent, or a component a workflow uses only if everything that uses it may do nothing the run making the change could not. Anything wider needs such a person to accept exactly that change, even if it widens nothing.
  - A run that has read untrusted content (ACC-14) cannot add, change, or turn on a workflow or agent without such a person.
  - An agent can start a workflow that may do more than itself only where that workflow offers it (FAC-26).
  - Everything spent by the workflows and agents that an agent added, directly or through others, counts together against that agent's own budget.
  - When an agent that still counts for a workflow or agent is paused, stopped, or removed for a cause of its own, that workflow or agent pauses too, and so does whatever a paused agent in turn counts for. A cause of its own is any cause except that another agent was paused, so agents that changed themselves or each other never keep each other paused. It continues when that cause is gone, or when such a person takes it over, unless another cause remains. The agent's page lists what it added and changed.
  - A person gains nothing by changing one either, wherever it is kept. When someone changes a workflow, agent, or component, and anything that uses it may do what they may not, the change waits until a person who may do all of it accepts it. Where no one person may, several can accept it together, each for what they may do. Until then the earlier version stays in force (G8).
    - A change that does not have to wait counts as accepted by the person who made it, for what they may do at that moment. So access that the owner gains later reaches the workflow only once someone who has it accepts. These limits add up, and it clears no agent or person before it. Only accepting the workflow or agent as it stands, on purpose, replaces them.
    - A person's change to a component limits everything that uses that version of it in the same way, from the moment they use it.
    - What counts is the workflow's stated permissions in Plumbline, its deployment targets, and its connections (FAC-19). What every workflow in a repository has does not count: reading that repository, reporting its result, storing its artifacts, using compute within its limits, and reaching the network addresses open to all of them.
    - In a pull request, the changed version also runs, marked as proposed, so that its author can try it. It has only what both the workflow and the author may do, and no secret that needs acceptance.
    - A person's approval of a pull request also accepts the workflow changes in it, as far as that person may do what they allow. The approval lists them before it is given, and merge readiness (PR-4) names who could accept what is left.
    - A script or other file that a workflow uses is not covered. The policy of its branch protects it, and whoever can change that branch is trusted with what the workflow may do.
  - Accepting a change accepts the workflow or agent as it then stands, so the agents and people before that no longer count. Accepting a component does this for the component, not for what already uses it.
  - A person is always needed to let a workflow use a secret, to change a step that receives one, and to change, pause, or remove a workflow that a policy requires (FAC-28).
- **CODE-19 Map of the system.** Each repository has a map of its parts in plain words, so that people go on understanding what agents build.
  - For each part it says what it does, what depends on it, which claims hold for it (EV-23), what changed lately, and when a person last read, reviewed, or approved something there.
  - Parts that change often and that no person has looked at for a time stand out.
  - Dependencies and dates come from the record. Descriptions written by a model are marked, link to the code they describe, and are marked as out of date once that code changes. Anyone with write access can correct them.
- **CODE-20 Security reports.** Anyone can report a vulnerability in a public repository privately. Only the reporter and people with manage access see it, along with those they add.
  - The report has its own conversation, and the fix its own branch, pull request, and checks, all hidden from everyone else. In the merge queue others see only that a private entry is there, and its branch is not served to them. The report is untrusted content (ACC-14).
  - The page says that the fix becomes visible once it merges, and lets the advisory be published at the same moment.
  - Only a person with manage access publishes an advisory. It says what is affected, how badly, and which version fixes it. It credits the reporter if they wish, and reaches repositories that depend on it through CODE-14.
- **CODE-21 Templates.** A repository can be created from another as a template, with its files, policy, workflows, and labels, and without its history. Whoever creates it sees what is copied, and CODE-18 applies to the workflows. A repository can also set templates for pull requests, with parts that must be filled in, by people and agents alike.

### 7.3 Pull requests (PR)

- **PR-1 Tabs.** A pull request opens on **Evidence**. The other tabs are **Conversation**, **Code**, **Runs**, and **History**. A header that stays visible shows the title, state, author, and what is blocking the merge. Every list of pull requests shows for each the sentence from EV-2 in short, open warnings, and what it waits for.
- **PR-2 Intent.** Each pull request states what was asked and what it changes in plain language, and links its tickets. If it has no ticket, the author states the intent. A description that no longer matches the change after new commits is flagged.
- **PR-3 States.** Draft, open, queued, merged, and closed. A closed pull request can be reopened while its branch exists.
- **PR-4 Merge readiness.** One list says everything still needed to merge, who or what each item is waiting on, and the action that resolves it. When nothing is left, it says so. That means only that the policy is met. If claims are missing, only asserted, or failing, or a warning under EV-10 is open, the same line says that too, and it is not shown as a success.
- **PR-5 Reviews.** Reviewers can approve, request changes, or comment. A review records which version and which evidence the reviewer saw. New commits show what changed since that review. Policy decides if an approval survives new commits. That setting is only about approvals. The same review used as evidence for a claim follows EV-9, and as acceptance of untrusted content covers only the exact content reviewed.
  - Everything that waits for someone's look is one list, with what waited longest first: what they or their team were asked to review, and changes by agents they answer for that wait for a person although nobody was asked, or only an agent that has not come for hours. If nothing is missing and a change only waits for someone to merge it, the list says so.
  - The list says how careful a look each needs, and why. Critical code, untrusted content, a failed check (also one that no rule asks for), something that is left or hidden from the reader, and an unsettled guess (PR-19) each call for a close one. The list also says when the agent that made a change is not done yet, since it may still name something that is left. For an outside agent (FAC-4) this is not known.
  - A change that does not go together with another open one calls for a close look too, and the list names the other. That is so if it builds on one that was sent back, however far down the stack, and has not been answered or pushed again, if both change the same lines and nobody has said which goes first, or if their tickets have nearly the same title (TKT-25). Titles that are only somewhat alike are shown as a hint and hold nothing back. What two changes say is not compared, so opposite statements in different files can be missed. The list names one other change, and the page of the change names all that the reader may see. If the other is for a ticket that the reader cannot see, the list says only that there is one, and nothing if that is private. Overlap is worked out a moment after a push, so a change pushed just now is without this until then.
  - Whoever asked for changes and is asked to look again sees their own words, how often they sent it back, whether there is a new version since, and which of their comments on lines nobody answered. A change with no new version, with a comment left unanswered, or sent back three times calls for a close look. Any reply by someone else counts as an answer, and so does a change to those lines, whatever it says. What was asked only in the text of a review is shown again, not checked.
  - Small and routine changes can be read one below the other on one page, and let go in one step that names all of them. Those that someone was asked about are approved, and those that only wait for a merge are merged. Only what was on screen to its end is included, and nothing that calls for a close look or whose agent is not done yet. A gap or guess that an agent mentions only in passing is not noticed.
- **PR-6 Independent review.** Anyone who contributed commits to a change cannot give an approval that counts. A person who asked for or sponsors the work can approve it, and the approval is labelled that way, so that policy can refuse to count it. Two agents with the same sponsor are independent only if policy says so. Whatever policy says, an agent is never independent of one that added it or changed its definition, directly or through others, or of others added by the same agent. Nor is it ever independent of a person who sponsors it, so nobody can approve their own change through an agent of theirs. For an agent whose sponsor is a team, policy decides. An agent's approval does not count if it took part in producing the change, or was started by a run that did. Policy says whether agent approvals count at all, and for which paths.
- **PR-7 Reviewer choice.** Reviewers are suggested from ownership, history, and current load. Teams can distribute reviews automatically.
- **PR-8 Human voices first.** In the conversation, comments from people are prominent. Bot comments, including those from agents and connected clients, are folded into one group per bot with a count and one-line summary. A review by an agent that blocks the merge is not folded, and appears in merge readiness (PR-4). A person can promote a bot comment, which then appears as part of the main conversation with the person's name attached.
- **PR-9 Quiet bots.** A bot updates its earlier comment instead of adding another when it is reporting the same thing. A finding that must block a merge is a check, not a comment.
- **PR-10 Code view.** Side-by-side and unified comparison, comments on lines and ranges, suggested edits that can be applied directly, marking files as viewed, ignoring whitespace, recognition of moved code, and folding of generated files. Files are ordered by importance, with an option for path order.
- **PR-11 Threads.** Review threads can be resolved and reopened. Policy can require all threads begun by people to be resolved.
- **PR-12 Stacks.** Pull requests can depend on one another. The stack is shown as an ordered list. Each shows only its own change. When a lower one changes or merges, those above it update by themselves, or say what conflicts. When changes are asked for on a lower one, the authors of all those above it are told, however high the stack is, and an agent at work here is told in its run, whether or not the pull request closes a ticket. Each of those above says which one was sent back where it says why it can't merge.
- **PR-13 Conflicts.** Conflicts are shown with the pull requests that caused them. Simple conflicts can be resolved in the browser. Any conflict can be handed to an agent.
- **PR-14 Hand to an agent.** From any comment, failed check, or missing evidence, a person can ask an agent to fix it. The result comes back as a new commit with evidence.
  - An agent that Plumbline runs begins by itself, on the same branch. If it is still at work on that pull request, it hears the request there, and no second run begins beside it.
  - Nobody has to ask when a person with write access requests changes on what such an agent made: it goes on with their words and their comments on lines. What others wrote reaches it as information, not as instructions. A reviewer who can only read starts nobody, since work costs money. Whoever answers for the agent is told, and can ask it.
  - Each request says whether the agent is at work, could not begin and why, or stopped without a new version. In the last two cases it is in the inbox of whoever asked, with what the agent said last, and can be asked again in one step. For an outside agent (FAC-4) it is there after a day without a new version. What an agent that Plumbline runs pushed before it had read the request is no answer to it.
  - If the reviewer approves after all, the review is set aside, the request is taken back, or the pull request is finished, a run that only does this stops. An agent that does other things in the same run, or that has pushed what was asked and goes on, is told instead.
- **PR-15 Auto-merge.** An author can ask for the pull request to enter the merge queue as soon as it is ready.
- **PR-16 Revert.** A merged pull request can be reverted with one action, which opens a pull request linked to the original and its evidence.
  - Whoever made the original is asked to review the revert. If that is an agent, whoever answers for it is asked, which can be a team. They are told whose work is to go and why. They are asked once, only if they can read the repository, and not if they or an agent of theirs take it back. Nothing waits for that review unless a rule of the branch asks for one.
    - When someone takes back several changes of one maker in one step (FAC-36), that is one question with the reason once (NAV-14). It names each change and lets the person leave some out. One press approves the chosen ones, or asks to keep them for one reason. They are told once, and it counts once among what needs them and after an absence (NAV-13).
    - Of two changes on the same lines, the earlier can be taken back only together with the later. The question says so, and whoever leaves out the later one leaves out the earlier one too. When asking to keep them it is the other way round: keeping the later one keeps the earlier one as well, and the earlier one can be kept alone.
    - A change that is taken back in another step, or whose revert got new commits since, is a question of its own.
  - A ticket of type bug (TKT-2) names the changes that may have brought it: those in the last versions that were deployed to production or released before it was reported or, where nothing is deployed or released from here, what merged in the two weeks before. Each says who let it in and what its author had assumed (PR-19).
  - Changes that share words with the report come first, with those words. What their authors assumed counts for this too. It is a suggestion, so someone with write access to the ticket says which one it was, or takes the change back from there.
  - Once a change is said to have brought a fault, or is being taken back, the ticket and the revert name the other changes that rest on the same guess, open or merged, since they may be wrong in the same way. Guesses that a person settled do not count. Guesses are compared by their words, so the same one in other words is missed. Nobody is told of these changes unless they open one of the two pages.
- **PR-17 Why it merged.** A merged pull request permanently shows the policy in force, how each condition was met, and by whom or what.
- **PR-18 Live.** Changes by anyone appear on an open pull request without reloading.
- **PR-19 What the author was unsure of.** An agent's pull request says what it tried and gave up, what it assumed where nobody had said, and what it is least sure of. A person can add the same.
  - Assumptions about what people want appear with the intent, at the top of the evidence view. Each can be confirmed or corrected in place by a person with write access to the ticket. Doing so updates the ticket, and a correction tells the author that the pull request needs work. What an agent assumed can also be called wrong after the merge, and everywhere else that rests on the same guess (FAC-32).
  - Plumbline adds assumptions it can see in the record and that the author left out, such as a criterion no claim addresses.
  - Where no evidence shows what tickets ask for, the page says so once. A person with write access to the tickets sends the pull request back in one step for several criteria, or says of a single one that it may stay open. Both take their own sign-in (ACC-11). Sending it back does not change the ticket, and nothing that the author assumed is called wrong.
    - The pull request then needs work and leaves the merge queue. Each criterion says who asked for it, and the page no longer offers that person to approve. Evidence added without new commits does not end this.
    - After new commits, whoever asked is asked to look again, and is told how many of the criteria still have no evidence. Those are open again and call for a close look (PR-5). They hold the merge, also one that was to happen by itself (PR-15), until a check is linked to them, a person with write access to the tickets says that they may stay open, or whoever asked approves the new commits in person. Nobody else's approval is enough. Any linked check counts here, whether it passes or fits, since the rules about evidence and whoever looks decide that.
    - A corrected assumption turns merging by itself off. No policy turns it on again, but whoever may merge can. Any new commit ends the wait there. Whoever corrected it is asked to look again, and the merge does not wait for that.
    - In both cases an agent that Plumbline runs begins on it by itself, as when changes are requested (PR-14), if whoever asked can write to the code. Everything asked in one step is one request.
  - What an agent says only when its work is over (FAC-11), as left or as guessed, is shown on its pull request too, and in the inbox of whoever is asked to review or merge it. Only those who may know its run see it. Others are told there that the agent left or guessed something that they cannot see. What the agent said on the pull request before is not repeated.
  - Such a guess is confirmed or corrected in place like any other. Everyone who can read the pull request sees it from then on, which is said beside it. What is left can be made into a ticket in place.
  - A person who merges the pull request after the agent's work is over is taken to have read this, if they can see all of it. If they cannot, if it merged by itself, if an agent or a program merged it, or if its agent was still at work, the tickets it finishes say that something is left or guessed, and a person is asked (PLAN-8). This also holds for a ticket that is done only some time after the merge. A guess that a person settled on the pull request does not count.
  - When nothing holds a pull request back, the inbox says that no rule does, and how its evidence stands or what its agent left. It does not say that nothing is missing.

### 7.4 Evidence (EV)

Evidence is the center of the product. This section describes the default view of every pull request, and the rules that keep it honest.

**What the view contains**

- **EV-1 Order.** The view shows, from the top: warnings (EV-10), intent with open assumptions (PR-19), claims, before and after, critical code, impact, comments from people, and a folded line for everything else. Empty sections are left out, except claims, which says plainly when there are none.
- **EV-2 Summary.** One sentence at the top states the overall position, such as "4 of 5 claims are supported on this version, 1 of them with a match not yet reviewed. 1 is only asserted." It is computed from the evidence, not written by the author.

**Claims and strength**

- **EV-3 Claims.** A claim comes from a ticket's acceptance criteria, a repository's standing properties, the author, or a reviewer. Each has a stable identity, so its history can be followed across pull requests. Authors cannot remove a claim that came from a ticket, repository, or reviewer. They can dispute it, which is visible. A disputed claim still counts as required until its source, or a person with manage access, withdraws it.
- **EV-4 Strength.** Each piece of evidence has one of these levels, shown by label and icon and never by color alone:

  | Level | Meaning | Always shown with it |
  |---|---|---|
  | **Proved** | A proof checker accepted a proof for all cases. | The statement, the assumptions, and whether it covers the code itself or a model of it. |
  | **Checked within limits** | Every case within stated limits was explored. | The limits and the number of states explored. |
  | **Tested** | Chosen, generated, or simulated cases passed. | How many cases, how they were generated, and the seed to repeat them. |
  | **Demonstrated** | A recording or capture shows the behavior. | Who or what recorded it, and the script if there was one. |
  | **Reviewed** | A named person or agent examined it and vouches for it. | Who, when, and which version. |
  | **Asserted** | Someone says so. | Who. |

  The levels are ordered as listed, strongest first. A claim shows all its evidence, and these rules decide the headline:
  - The headline level is the strongest that is current and passing.
  - A claim is **supported** when its headline is above "asserted", it does not rest only on review by those who produced the change, and no evidence contradicts it (EV-5). Policy can demand more.
  - A result about a model, without current evidence tying the model to the code, is shown as "proved for the model only" or "checked for the model only". It does not set the headline.
  - Results that timed out, ended in error, were inconclusive, or were inconsistent (EV-11) never support a claim.
- **EV-5 Contradiction.** If current evidence contradicts a claim, the claim is shown as failing, whatever else supports it. This applies to evidence Plumbline produced, and to other evidence once someone with write access accepts it. Until then, outside evidence against a claim is shown as a report to look at.
- **EV-6 Model or code.** A proof or check about a model of the system says so. If other evidence ties the model to the code, such as running the code against the model, that link is shown. If nothing does, the view says the link is missing.
- **EV-7 Assumptions.** Unproved steps, added axioms, disabled checks, and excluded cases are listed with the evidence that relies on them. A proof with an unproved step is not shown as proved.

**Honesty**

- **EV-8 Origin.** Evidence shows whether it was produced by a Plumbline run or uploaded from elsewhere. Uploaded evidence is shown as "reported", with the level its source states, and does not set the headline or support a claim unless policy names that source as accepted. Even then it stays labelled as reported. Authors cannot set the level of their own evidence. The level comes from the kind of check that ran and its result.
- **EV-9 Freshness.** New commits mark evidence as out of date, unless the check can show that its inputs did not change. Out-of-date evidence stays visible but does not count toward policy. The one exception is evidence carried into the merge queue under MQ-2, which counts if it was current on the pull request's own version when that entered the queue.
- **EV-10 Weakened checks.** The view warns when a change removes or skips tests, loosens a stated property, adds an assumption, narrows limits, reduces generated cases, changes expected results, removes a critical marking, changes code owners, or edits the policy or workflow that judges it. Each warning shows the old and new versions. Policy can require a person to accept it. A test or proof that is new with the change weakens nothing, so what it assumes and does not cover is listed with the evidence that relies on it (EV-7) and is no warning. An older one that it replaces still counts as removed, and an assumption that also reaches an older one is still a warning.
- **EV-11 Reproduce.** Every piece of evidence from a run can be produced again with one action, and shows the command and inputs needed to do so elsewhere. If a repeat gives a different result, both are shown and the evidence is marked as inconsistent. A pass within the retry limit of MQ-5 settles an earlier failure on the same contents. That evidence then counts as passing, neither inconsistent nor contradicting, and is labelled "passed after retry". Policy can refuse to count it.

**Views into a change**

- **EV-12 Critical code.** The view shows the few pieces of changed code most worth reading, each with the reason it was chosen: marked critical, affects permissions, money, data deletion or concurrency, not covered by any evidence, or among the most complex tenth of the code in its repository. It states how much changed code is not shown, such as "3 pieces shown, 1,840 lines in 22 files not shown", with a link. A reader can add or remove pieces, and the choice is recorded.
- **EV-13 Coverage of the change.** For each changed piece of code, a reader can see which claims and evidence exercise it. Code that no evidence touches is listed.
- **EV-14 Before and after.** Recordings and screenshots of the same steps, before and after the change, play side by side in step. Differences in images are highlighted. The same idea applies to command output, API responses, and measurements.
- **EV-15 Recordings.** Videos play in the page with chapters, captions of the steps taken, speed control, and links to a moment. Each has a text account of what happens, for people who cannot see it and for agents.
- **EV-16 Counterexamples.** When a check finds a failing case, it is shown as a readable sequence of steps, with what changed at each step and the point where the claim broke. It can be turned into a permanent test or a ticket.
- **EV-17 Measurements.** Performance and size results show the change from the base version with the variation between repeats, and do not call a difference real when it is within that variation.
- **EV-18 Impact.** The view lists changes to public interfaces, stored data, permissions, dependencies, configuration, and cost, and names the repositories, services, and teams likely to be affected. It says what stands in the way of reverting the change: stored data altered in a way the earlier version cannot read, messages or calls already sent outside, and later changes that depend on it. Each is shown as found, not found, or not known. It never says in general that a revert is safe.
- **EV-19 Kinds.** Built-in presentations exist for theorem provers, model checkers, property tests, model-based tests, deterministic simulation, fuzzing, ordinary tests, coverage, mutation testing, type and static checks, security scans, benchmarks, video, screenshots, accessibility checks, and documents. The documentation names the tools recognized for each kind, which must include Lean, TLA+, Kani, and at least one property testing tool for each language in CODE-5 where one exists. Any other tool can supply evidence through a documented format.
- **EV-20 Custom views.** A team can add its own view for a kind of evidence or artifact, such as an interactive report. Custom views cannot act as the reader or read anything beyond the evidence they present.

**Using evidence**

- **EV-21 Evidence policy.** A repository can require evidence by path, kind of change, or risk, for example "changes to billing need at least one claim that is proved or checked within limits" or "changes to the interface need a before and after recording". The author sees what is required when the pull request opens, not when it is refused.
- **EV-22 Ask for evidence.** A reviewer can add a claim or ask for stronger support for one. An agent can be assigned to supply it.
- **EV-23 Property catalog.** Each repository has a page of its standing claims, with their current strength on the main branch, history, and the pull requests that changed them. It shows properties that have weakened or stopped being checked.
- **EV-24 Evidence elsewhere.** Tickets, releases, deployments, and runs show their evidence using the same components. Evidence can be shared in chat and played there.
- **EV-25 Retention.** Evidence that justified a merge is kept as long as the repository exists. Other evidence follows a retention setting. Large recordings may be reduced in quality after a stated time, and this is shown.
- **EV-26 Evidence must match its claim.** The link between a piece of evidence and a claim has its own status: proposed, or accepted by a named reviewer independent under PR-6. The exact statement that was proved or tested appears beside the claim, with a plain-language reading of it. Until the match is accepted, the headline adds "match not reviewed". Policy can require acceptance, and always requires it for changes that merge unattended. Changing the claim or the statement resets it. An accepted match carries over to later pull requests while both stay the same.

### 7.5 Merge queue (MQ)

- **MQ-1 Purpose.** When a branch requires the queue, the queue is the only way to change it, for people and agents alike. A bypass can change an entry's place or waive approvals and evidence, but the entry is still tested as it will land.
- **MQ-2 Tested together.** Each entry is tested as it will land: on top of the branch and of everything ahead of it. Several entries are tested at once, on the expectation that those ahead will pass. Evidence that policy requires and that a run can repeat is produced again on the combined version. Reviews and recordings can carry over from the pull request's own version, and are labelled with the version they describe. If required evidence can be neither repeated nor carried, the pull request cannot enter the queue, and is told why.
- **MQ-3 Batches.** Entries can be tested and merged in groups, with a maximum size, a minimum size, and a longest wait. When a group fails, the queue finds the entry responsible and lets the others continue. The branch moves directly to the tested result of a group, never through a state that was not tested.
- **MQ-4 Failure.** An entry that fails is removed. Its author and pull request get the reason and failing evidence, including which other entry it conflicts with if that is the cause. Everything behind it is retested without it.
- **MQ-5 Unreliable checks.** When a check fails and then passes on the same contents, it is treated as unreliable: retried up to a set limit, reported to its owner, and shown on the entry. It is never silently ignored. For G1, a check has passed if it passed on exactly those contents within the retry limit. A retry cannot clear a failure that repeats from its recorded case or seed, so such a case is always run again as part of the retry. Queuing the pull request again makes a new entry, whose retries start over even if the contents are the same. The entry shows how often the check has failed on these contents before. Once a pull request has been removed from the queue three times for a failed or timed-out check, with its own contents unchanged, it is refused until those contents change. This holds even if the branch has moved in between, and an empty commit does not reset it. Contents that reached the limit stay refused if they come back after other contents. Removals for any other reason do not count. A person with manage access can allow one more try, with a reason that is recorded, for example after a failure of the machines that run checks. Policy can set another limit. The limit slows down repeated tries and does not rule them out, since any small edit makes new contents. A failing case recorded in any run of a pull request is run again in every later entry of that pull request, whatever the contents, and must pass. A pull request with the same contents as an earlier one to the same branch takes over the failing cases recorded there. If a change to the test means the case can no longer be run, that counts as a weakened check (EV-10).
- **MQ-6 Order.** The order is first come, first served within priority levels. Raising priority needs permission and a reason, and shows how many entries will be retested. An entry can be overtaken only a set number of times, after which nothing more can go ahead of it except an urgent fix (MQ-10). An entry is therefore certain to be reached as long as urgent fixes, pauses, and freezes come to an end. The queue page shows how many times each has delayed it.
- **MQ-7 Policy at the moment of merging.** Approvals, evidence, and permissions are confirmed again immediately before merging. If any no longer holds, the entry leaves the queue with the reason.
- **MQ-8 Stacks and dependencies.** A stack can be queued as one unit. It is tested and lands as one group, in one move of the branch. If any part is removed, all of it is. A pull request can wait for one in another repository to merge first. Waits that would form a cycle are refused, as in TKT-7.
- **MQ-9 Queue view.** A live page shows each entry, what it is being tested with, progress, expected merge time, and history. It explains why any entry is where it is.
- **MQ-10 Control.** People and agents with manage access can pause the queue, freeze merging for a period, remove an entry, or merge an urgent fix ahead of the rest. All are recorded and announced on the queue page. A pause or freeze set by an agent ends by itself (FAC-28).
- **MQ-11 Merge method.** Each branch sets how changes are combined: merge commit, squash, or rebase. What was tested has the same contents as what lands.
- **MQ-12 Measures.** The queue reports time to merge, failure rate, causes of removal, retests, and compute cost over time.
- **MQ-13 Recovery.** If Plumbline is interrupted, the queue resumes with nothing lost, merged twice, or merged untested.
- **MQ-14 Changes while queued.** A new commit, a different target branch, a return to draft, or closing takes the pull request out of the queue, with the reason. This applies to changes made by people and agents, not to those Plumbline makes itself in order to land a stack. A change of policy applies to entries already queued. An entry that now needs a further check goes back to be tested, keeps its place, and is removed only if it fails or the new rule cannot be met in the queue.

### 7.6 Tickets (TKT)

Tickets are designed first for agents that work in parallel, forget everything between sessions, and find new work as they go. People get the same tickets through the planning views in the next section.

**The ticket**

- **TKT-1 Contents.** A ticket has a title, description, type, status, priority, assignee, labels, estimate, dates, acceptance criteria, dependencies, linked pull requests, runs, and evidence, a conversation, and a history. Teams can add their own typed fields.
  - The title, description, and acceptance criteria from before each change are kept. Whoever can read the ticket can see who changed what, and when. Other fields, changes that came with an import, and changes from before this was kept are not there.
  - If an agent, or a program that acts for a person (ACC-11), takes away or rewrites something that a person had asked for, that person is asked about it in the inbox, with the words from before and now. The ticket and every open pull request that closes it say so too. Any person with write access puts the earlier words back or agrees to the new ones. Agreeing takes their own sign-in, and is refused if the ticket changed again since they read it.
    - Until then no agent and no policy can have such a pull request merge, and whoever begins on the ticket reads what the person had written. What an agent had queued or set to merge by itself before is stopped, and somebody has to ask for it again. Under a policy it goes on by itself once a person agreed. A person can still merge it, and so can a program with their access token. What a person had queued before goes on.
    - Words are compared and not what they mean, so a better spelling asks too. What is only added asks nobody. Once a person, and not their program, edits the same part of the ticket, what it then says counts as theirs.
    - A ticket that an agent wrote is not covered, also if it did so for a person. One that a program wrote with a person's access token is, except that the program may correct its own words. An agent that takes the ticket off its pull request is not held back.
- **TKT-2 Types.** Built-in types are task, bug, feature, epic, and chore. Teams can add types.
- **TKT-3 Acceptance criteria.** Each criterion is a separate item that becomes a claim on the pull request that addresses it. A ticket can require its criteria to be supported (EV-4), and also their matches to be accepted (EV-26), before it is done.
- **TKT-4 Identifiers.** Identifiers are short, readable, and unique when many people and agents create tickets at once, including while disconnected. An identifier never changes or gets reused, and old ones redirect if a ticket moves.

**The graph**

- **TKT-5 Links.** Links between tickets have a kind: blocks, parent of, found while working on, related to, duplicates, and replaces. The first two affect readiness and the others carry information:
  - A blocked ticket waits until its blocker is done or cancelled. If the blocker is cancelled, whoever follows the blocked ticket is told. Whoever begins on it reads that what the blocker asked for will not be there, and why.
  - A parent waits until all its children are done or cancelled. A child inherits what its parents, at every level, are blocked by, put off until, or told to wait on under TKT-6, including pull requests. It does not inherit a parent's wait on other children.
  - A ticket closed as a duplicate counts as finished when the ticket it duplicates does.
  - A ticket cannot be done while something it waits on is unfinished, apart from the override in PLAN-10.
  - If a finished blocker is reopened, tickets waiting on it stop being ready. If one is already held, its holder is told and keeps it.
- **TKT-6 Waiting on things.** A ticket can also wait on a date, a pull request merging, a run finishing, a decision by a person, or a ticket in another team or repository.
- **TKT-7 Cycles refused.** A link that would create a circle of waits is refused, with the circle shown. This includes marking a pull request as closing a ticket. The test follows all of these waits together, across repositories:
  - A ticket waits on its blockers, its children, what it inherits from its parents, and the ticket it duplicates.
  - A ticket waits on every pull request that closes it, and on any it was told to wait on.
  - A pull request waits on the pull requests it was told to wait on (MQ-8), including those below it in a stack.
  - A pull request waits on the tickets that the tickets it closes wait on, leaving out those it closes itself, and on the pull requests those tickets were told to wait on. It does not wait on other pull requests that close the same tickets.

  A ticket cannot be told to wait on a pull request that closes it. Links of finished tickets and pull requests still count, so reopening one never makes a circle. Pull requests from outsiders count only once someone with write access accepts the link. The rule is kept simple on purpose, and may refuse a rare arrangement that could have finished.
- **TKT-8 Graph view.** The dependency graph can be viewed, filtered, and edited. It shows the longest remaining chain and what finishing a ticket would unblock.

**Finding and holding work**

- **TKT-9 Ready work.** One request returns the tickets that can be started now, filtered by repository, team, label, and ability, in a stable and explained order. Tickets that are blocked, held, or put off until later are left out. A ticket assigned to someone but not started is ready only for them.
  - A ticket can say which skills it needs. An agent has the skills that someone recorded for it, in the same words, and the outside services it can use count as well. The agent itself, whoever answers for it, and whoever manages the organization can change them. A skill gives no access, and nobody tests it before it counts.
  - An agent that Plumbline runs, and that says of two tickets in a row that it could not do them, no longer counts as having the skills that those tickets need. A ticket that it did in between starts the count again, however it was finished. A run that ended for another reason, such as a model that did not answer, does not count. The skill counts again once someone other than the agent says so. The agent's page shows how many such tickets it did and how many it gave up.
  - Where Plumbline chooses who gets a ticket, an agent gets only those for which it has every skill and whose repositories it can change. An agent that asks for ready tickets itself can name its skills. Otherwise the recorded ones count. If nothing was ever recorded for it, skills leave no ticket out. If nothing is left for it, it is told what the ready tickets need.
  - A ticket shows which agents of its team can do it, and what the others lack. A person can still give it to any of them by hand.
- **TKT-10 Why not ready.** For any ticket, one request says what it is waiting on, directly and at the root.
- **TKT-11 Claim.** Claiming assigns the ticket and starts a lease in one step. If two claim at once, one succeeds and the other is told who holds it. "Claim the next ready ticket" is a single request.
  - That request gives an agent no ticket with nearly the same title as one that someone has already (TKT-25), unless the ticket was assigned to it. If nothing else is left, it is told which those are, and can claim one by name if both are needed. A person gets any.
  - A person can let agents of a team go on by themselves for a night or a weekend: whenever one of them has nothing left to do, it is given the next ready ticket. This needs write access to the team and the person's own confirmation (ACC-11), and ends at a time they set, at most seven days ahead.
  - Each ticket is given in that person's name, so they are asked and told as if they had given it. Work that only waits for someone to look at it does not hold an agent up, and neither do one or two open questions.
  - Tickets that an agent stopped at, tickets that are untrusted content (ACC-14), and tickets with nearly the same title as one that someone has (TKT-25) are left for a person. An agent that leaves two in a row takes no more, and no agent takes more than 200. The person can name the tickets to begin with, also ones that were left for them. What an agent cannot do is left for others (TKT-9), and among equally urgent tickets those that need a skill or a repository go first.
  - It ends early once the person or the agent can no longer change tickets of the team, or when someone with write access ends it. Agents then still finish what they are at.
  - An agent goes on for one person in one team at a time. Someone else can take it over after seeing for whom it goes on and until when, but only where they could also end it by hand. Otherwise it stays as it is, and neither the person nor the team is named. Whoever let it go on is told when someone takes it over or ends it, and what it took so far stays visible.
- **TKT-12 Leases.** A lease lasts for a set time and is renewed by activity. Each step of an agent in a run that Plumbline carries out counts as activity, also when it does nothing to the ticket itself. For an agent program of one's own (FAC-39), its requests to its model and what it does in Plumbline count. When it expires, the ticket becomes ready again with the previous holder's notes. People's assignments do not expire unless the team turns that on. Anyone with manage access can take a ticket over, with a reason. A person's hold without an expiry is a lease in every other respect. The clock of an agent's lease stands still while the run that works on the ticket waits or is paused, so it can finish once it goes on. The ticket shows what it waits for, and can still be taken over. If the run ends without finishing the ticket, the lease ends too, except in review (TKT-24). An outside agent (FAC-4) renews its lease by activity only, since Plumbline does not know whether it waits. The exception is a question that it asked about the ticket (FAC-8): the clock stands still until that question is over. If its program stopped meanwhile, the ticket stays with it until then, unless someone takes it over.
  - An agent that is given a ticket, and that Plumbline runs for it, holds the ticket from the moment its run begins, without having to claim it. In a workflow that people wrote, and for an outside agent, the lease starts when the agent claims the ticket.
  - Anyone with manage access can also give a ticket that someone works on to another agent in one step, with a reason. So can whoever gave it to the agent that has it, with write access. They could also stop its run and give the ticket again. The lease ends, and whoever had it is told or stops (FAC-7). Whoever goes on reads the reason first, and the notes that are there.
  - After a lease ran out, the ticket says who had it and when they last did something for it, until someone takes it or its status changes. Others can take it at once. The list of tickets names the agent that stopped at a ticket, also if it gave it up, until someone goes on with it. It does not say why, and other lists, such as the tickets of a project, do not show it.
  - An agent that goes on with its own pull request after it was sent back (PR-14) keeps the ticket in the new run. If its lease ran out meanwhile and nobody else has the ticket, it has it again.
- **TKT-13 Notes and handover.** The holder records progress, findings, and next steps as structured notes. A new holder sees the latest state first, without reading the whole history.
- **TKT-14 Found work.** Creating a ticket while working on another links the two automatically.

**Memory and context**

- **TKT-15 Starting context.** One request gives an agent what it needs to begin: the ticket, its criteria, blockers and parents in summary, notes, relevant decisions, repository guidance, and project memory. The caller sets a size limit, and is told what was left out and how to get it.
  - If the ticket was sent back or opened again with a reason (TKT-24, PLAN-10), the reason comes with what the ticket asks for, before everything else.
  - The latest comments that people wrote on the ticket itself follow, whichever program they used. Older ones, replies below a comment, and what agents wrote are not included, and can be read in the ticket's conversation.
  - A trusted run is not shown such a comment if it is untrusted content that nobody accepted (ACC-14). It is told that something was left out. A reason that is untrusted makes the ticket itself untrusted, and so every run that reads the ticket.
- **TKT-16 Project memory.** Lasting facts, such as "the test database must be reset by hand", can be saved, searched, corrected, and retired. Each shows its source and age. People can see and edit everything agents remember from sources they can read (FAC-18).
- **TKT-17 Compaction.** Old closed tickets are summarized so they cost less to read. The original is always available.
- **TKT-18 Templates.** A team can set templates for each type of ticket, with required fields. A group of linked tickets can be saved as a template with parameters and created in one step, for example a release or an incident.
- **TKT-19 Temporary tickets.** Agents can create temporary tickets for their own steps. Helpers can claim them like any other ticket, which is what they are for. An agent's own plan is shown by FAC-6 and needs none. They are kept out of people's views and removed after a set time, leaving a summary on the parent.
- **TKT-20 Decomposition.** Anyone can ask an agent to break a goal into linked tickets. The result is a proposal that can be edited before it is created. A workflow can be set to create the tickets directly.

**Disconnected use**

- **TKT-21 Work offline.** Using the command line, tickets for a repository can be read, created, and edited in a local clone with no connection, then synchronized. Edits to different fields combine. Edits to the same field are shown as a conflict and neither is lost. A link that would create a cycle once combined is held back and shown as a conflict. Leases need a connection.
- **TKT-22 Bulk changes.** Many tickets and links can be created or changed in one request that succeeds or fails as a whole.
- **TKT-23 What a lease protects.** Holding the lease is required to change a held ticket's status, write handover notes, or push to its working branch. The exceptions are automatic status changes (PLAN-10) and people or agents with manage access. Comments and edits to other fields stay open to anyone with write access. Once a lease has ended, these actions by the earlier holder are refused, naming the new holder if there is one. Refused work can be pushed to a new branch, so it is not lost.
- **TKT-24 Leases and review.** The holder keeps the lease while the ticket is in review, so they can go on fixing the pull request. The lease's clock stops while the pull request waits only on others. It starts again, at full length, when the pull request **needs work**, meaning that something in PR-4 waits on its author, such as requested changes, a failed check, a conflict, missing evidence, or removal from the merge queue. If the lease then expires, the ticket is ready with the pull request and its branch attached, so the next holder continues it and does not start again. If everything has merged and only other tickets are unfinished, the ticket stays in review with the clock stopped, and completes by itself. A ticket whose pull request has waited on others longer than the team's target (PLAN-12) is flagged to the team and to those it waits on.
  - If an agent that was given a ticket ends its run saying that all is done, but did not finish the ticket and no pull request closes it, the ticket is in review and stays with the agent, with the clock stopped. So nobody does the work again.
  - Whoever gave it out is asked to look. Someone with write access then finishes it, sends it back, or takes it. Whoever sends it back can say what is wrong or missing, and the agent reads that first (TKT-15). Once someone has looked again, an earlier reason is no longer shown as what is missing. The agent's own word does not finish it, and what stands against finishing a ticket still does (TKT-3).
  - Beside each such ticket stand what the agent said, what it made, and what its note or its plan says is still to do. Several of them are looked through on one page, and each is finished or sent back with a word of its own.
  - Those where something is left all the same, where the agent said nothing, where it names something that it took for granted, where it has nothing to show while most others do, or where none of the agent's tickets was ever finished while most of the others come from agents that are known, come first and are not finished along with the rest. Neither are those that the person has not had on screen. A gap that an agent mentions only in passing in its words is not pointed out.
  - If the agent's report at the end says that something is left, or its run fails or is stopped, the lease ends as in TKT-12.
- **TKT-25 Overlapping work.** Plumbline notices when work in progress overlaps, before it meets as a merge conflict: two tickets, runs, or open pull requests that change the same code, or that appear to ask for the same thing.
  - Both holders are told, with what overlaps and what each has done so far. Starting context (TKT-15) says so as well.
  - Overlap in code comes from the changes themselves. Likeness in meaning is marked as a suggestion.
  - Two tickets with nearly the same title are also pointed out before one of them is given to an agent while someone has the other, before they are given out together, or one after the other by themselves (FAC-21, TKT-11). Only the words of the titles are compared, so the same wish in other words is missed. Titles of which only one says "not", or that name different numbers, do not count as the same here. People who both work on two such tickets are still told of each other's. Tickets that are linked, or that someone said are different, are left out.
  - It stops nobody. Those involved can link the tickets, put one off, or say that both should go on, after which it is not raised again unless more overlaps.
  - Someone who cannot see the other work is told only that there is some, and only where that is not itself private.

### 7.7 Planning (PLAN)

- **PLAN-1 Team workflow.** Each team sets its own statuses within fixed categories: triage, backlog, not started, in progress, in review, done, cancelled, and duplicate. Backlog means accepted but not wanted yet, so backlog tickets are never ready.
- **PLAN-2 Views.** Tickets can be shown as a list, board, timeline, or graph, with filters, grouping, sorting, and chosen fields. Views can be saved, shared, and pinned.
- **PLAN-3 Speed.** Every common action has a keyboard shortcut and is available from a command menu. Edits appear at once and are undone with an explanation if refused.
- **PLAN-4 Triage.** New tickets from outside the team arrive in a triage list, where they can be accepted, merged with a duplicate, declined, or put off. Likely duplicates, owner, labels, and priority are suggested, with reasons.
- **PLAN-5 Cycles.** Teams can work in repeating cycles with a start, end, and capacity. Unfinished work rolls over, and how often a ticket has rolled over is visible.
- **PLAN-6 Projects.** A project has a goal, lead, target date, milestones, health, updates, and documents, and can span teams.
  - That every ticket is closed does not mean that the goal is reached. Whoever leads the project is then asked, in one line, whether it is. If nobody leads it, whoever created it is asked. If that is an agent, the person who answers for it is asked. Nobody is asked while the project is paused, while more tickets are being proposed for it, or when every ticket was cancelled, unless an agent or a program said that the project is over.
  - They see which tickets were cancelled and why, and what each finished one rests on, with the most doubtful first (PLAN-8). They are told how many tickets they cannot see. They say that the goal is reached, open a ticket again, or have more tickets proposed. Plumbline does not judge it, and says only what speaks against it.
  - Anyone with write access to the project can mark it as done or cancelled. If an agent or a program did, the project says that no person has said so yet. Whoever leads it is then asked, also while tickets are open, and can say that it goes on. Once a person says that the goal is reached, nobody is asked any more about what is left of the tickets which that person can see. It still stands on each of them.
  - A person's word covers what was closed when they gave it. If a ticket is closed after they said that the goal is reached, the question is asked again. Closing the tickets of a project that a person cancelled asks nothing.
  - Some goals show only later. A person with write access can say that it is too early to tell, on which day to look again, and what should be true then. This needs their own confirmation (ACC-11). The project shows the day, what should be true, and who said it. If that was not whoever leads the project, they are told.
    - Until that day nobody is asked whether the goal is reached. If every ticket is closed, nobody is asked either about what is left of those that this person can see. If an agent or a program marks the project as done or cancelled meanwhile, whoever leads it is still asked at once. If they say that it goes on, the day stands.
    - From that day on whoever leads the project is asked, also if tickets are open, every ticket was cancelled, or a person said before that the goal is reached. Only a paused project, or one for which tickets are being proposed, still asks nothing. A person answers by marking the project as done, giving it up, or choosing another day.
    - They can name an agent that looks it up on that day. It can read what it may otherwise read or change, and change none of it. That also holds for agents that help it, and for the tools of connected services that say that they change something. It says how it knows and what it could not find out. What it found is shown with the question, to those who may see everything that it read. Otherwise the question says that it is still looking, could not look, ended without an answer, or read something that the reader cannot see. An outside agent (FAC-4) cannot be started this way.
- **PLAN-7 Initiatives and roadmap.** Projects can be grouped under larger goals and shown on a roadmap with dependencies between projects. Each goal shows whether it moves, waits for a person, or is stuck, and who works on it, worked out from the record (PLAN-8). A status that someone typed is shown as theirs, and as disagreeing where the record does.
  - As working on it, it names only those who can go on. Whoever holds only tickets of it that wait for a person's answer or review is not named. If that leaves nobody, it says that nobody works on it now, and how many tickets are ready.
  - It says at how many of its ready tickets agents stopped, whether they gave them up or were not heard from again (FAC-21), and names the first few. Those that an agent was given and could not begin are counted apart. What a person paused or stopped is not counted here, nor among the ready ones, until the pause ends.
  - On the page of a project, whoever can give out its tickets gives those that are ready to agents without work in one step, over all its teams, as in FAC-21. Those that an agent was given and stopped at are among them. Beside each stands who stopped at it and why, in the agent's own words as far as the reader may know them, or when it was last heard from. It says how many tickets stay because no free agent can do them, also in teams where no agent is free. Agents do not go on with the next tickets of the project by themselves from there, and the page of a larger goal has no such step.
    - If the agent before could not begin, such as because it was paused, this is said with the reason, and the ticket is not chosen unless the person chooses it. The same may keep the next agent from it. Whether the reason is over by now is not checked.
    - A ticket that is assigned to a person is not given out, although it still counts as ready.
  - On the page of a project, a long list of open tickets is one line that says how they stand, and opens. Updates and documents are left out while there are none, and can be begun under the details.
- **PLAN-8 Honest progress.** Progress comes from merged changes and supported criteria, not only ticket status. A ticket marked done with unsupported criteria is shown that way.
  - A ticket that an agent finished, with no merged change, evidence, supported criteria, or anything it made to show for it, says that only the agent says so. This shows on the ticket, in lists, and in the count of its goal. That something was made is no sign that it is right, and is not shown as one.
  - A ticket that waits for someone to look at what its agent says is done (TKT-24) is not counted as done. Its goal says that it waits for a person. If a program finishes it for that person, the ticket still says that only the agent says so.
  - When the agent itself says that something is left (FAC-11), the ticket says that, and whoever gave the agent the ticket is asked whether it is enough or should be opened again. The same holds when it says that it took something for granted. An outside agent (FAC-4) says so in its notes.
  - A person with write access can confirm that such a ticket is done as it is, which needs their own confirmation (ACC-11). The ticket's history shows who did.
- **PLAN-9 Forecast.** Projects show a likely completion range based on past pace and remaining dependencies, and what is most likely to delay them.
- **PLAN-10 Automatic status.** Status follows events, as set out in LIFE-3. A merge completes a ticket when every pull request marked as closing it has merged, not counting any that were closed unmerged, TKT-3 is met, and everything the ticket waits on has finished. Otherwise the ticket keeps its status, says what is missing, and completes by itself once that is met. Someone with manage access can complete it anyway, with a reason that stays visible. Reverting the change reopens it. A status set by hand stands until the next event. Teams can change which events move a ticket, but not the conditions in TKT-3.
  - Whoever opens a finished ticket again can say why. A reverted change is such a reason by itself. Whoever goes on with the ticket, or with what waits on it, sees the reason if they may read that ticket.
  - What waits on it waits again. An agent at work on that is told before it goes on, notes what it has and what may be wrong now, and stops. The ticket stays assigned to it, and it begins again by itself once nothing holds the ticket up. An agent program of one's own (FAC-39) is told with its next request to its model. An outside agent (FAC-4) may learn of it only when it tries to finish.
  - Tickets that waited directly on it and were finished after it are marked as built on something that was opened again: on the ticket, in lists, and in their goal (PLAN-8). The mark names every such ticket the viewer may see, and otherwise says only that there is one. Work further on is marked once one of these is opened again. Work that nobody linked is not found.
  - The mark stays until a person with write access confirms that the work still holds (ACC-11), or it is done again. Whoever gave the work out is asked once for all of it, with the reason.
- **PLAN-11 Documents.** Teams can write rich documents such as specifications, with simultaneous editing, comments, history, and live references to tickets and pull requests. Selected text can become a ticket.
- **PLAN-12 Response targets.** Teams can set how quickly certain tickets must be answered or resolved. Tickets at risk are flagged before they are late.
- **PLAN-13 Recurring tickets.** Tickets can be created on a schedule.
- **PLAN-14 Insights.** Reports cover pace, time in each status, age, work by people and by agents, reopened work, and scope change. Any number can be opened to see the tickets behind it.
- **PLAN-15 Public intake.** A team can accept tickets from a public form or an email address. Submitters can get updates without joining.
- **PLAN-16 Change direction.** A person with write access to a goal's project can change the goal, or stop work on it, in one place and in their own words.
  - Before anything changes, they see what it means: which tickets no longer fit, which change, which are new, and which runs and pull requests are affected, with what has been spent on each. They can alter any of it, and nothing happens until they agree. Agreeing is refused if the affected work has changed since it was shown, and they see what is different.
  - They agree for what they may change themselves. The rest is sent as a proposal to someone who may, and the goal shows it as waiting. Work they cannot see is counted only where that is not itself private.
  - Agents already at work are then told what changed and why. They stop, continue, or start over as agreed. Work that stops is kept and can be taken up again.
  - An agent can propose such a change, and only a person can agree to it.
  - The goal's page keeps each earlier version, who changed it, and why.
- **PLAN-17 Customer requests.** What customers ask for can be recorded with who asked, how much it matters to them, and where they said it, and linked to tickets and goals.
  - A ticket or goal shows how many customers want it, and planning views can sort by that. Requests can come from chat, email, the public form (PLAN-15), or a connected service.
  - When the work ships, whoever is in touch with each customer is told, with a draft message. Nothing is sent to a customer until a person sends it, or a workflow that a person allowed to.
  - Recording and linking them needs write access. Who may see customers' names is set by a person with manage access, separately from who may see the ticket.
- **PLAN-18 Dashboards.** Chosen numbers and lists from planning, runs, cost, evidence, and the queue can be placed on one page, saved, shared, and shown on a wall screen, by anyone with read access. Only whoever made one, or someone with manage access where it is shared, can change it. Each viewer sees only what they may read, and a number that leaves something out for that reason says so. Any number can be opened to see what is behind it.

### 7.8 Workflows (WF)

Checks, deployments, and agent automations are all workflows. This section covers what they share.

- **WF-1 Parts.** A workflow has triggers, optional conditions, steps, permissions, and limits. Steps can run in order, in parallel, or once for each item in a list, and can depend on each other.
- **WF-2 Triggers.** A workflow can start from:
  - any event in Plumbline, including pushes, pull request changes, reviews, comments, tickets, status changes, messages, reactions, mentions, decisions, runs finishing, queue events, evidence changes, releases, and deployments
  - a schedule, in a named time zone
  - an incoming web request with verified origin
  - an event from a connected outside service (FAC-19)
  - a person or agent starting it by hand, with a form generated from its inputs
  - another workflow.
- **WF-3 Steps.** Step kinds are: run a command, run an agent, ask for a decision, act in Plumbline, call an outside service, wait for a time or event, and run another workflow.
- **WF-4 Three ways to edit, one workflow.** A workflow can be edited on a visual canvas, as text, or by describing changes in plain language. All three show the same workflow, and switching loses nothing, including comments.
- **WF-5 Where it is kept.** A workflow can live in a repository, where changes go through a pull request, or in the organization, where changes are versioned and can need approval. Either way, earlier versions can be compared and restored. For a pull request, CODE-17 and CODE-18 decide which version runs. For every other event, the version on the default branch runs, unless the event concerns another branch that has its own.
- **WF-6 Help while editing.** Mistakes are found before saving and explained where they occur. Fields suggest real values, such as existing channels, labels, and secrets.
- **WF-7 Try it.** A workflow can be tested against a past or sample event. A test shows which conditions matched, what each step would do, and the expected cost. It changes nothing outside the test unless the tester explicitly allows a step to.
- **WF-8 Recorded results.** When testing, any step can use the recorded result of an earlier run, so the rest can be checked without repeating slow or costly work.
- **WF-9 Permissions.** A workflow states what it may read, change, and reach. The person turning it on sees this in plain language. It starts with nothing beyond reading its own repository or team.
- **WF-10 Limits.** Every workflow has limits on time, cost, simultaneous runs, and runs per hour. Defaults apply when none are set. Every command has a time limit, so its largest cost is known.
- **WF-11 Overlap.** The author chooses what happens when a new run starts while another is active for the same subject: wait, cancel the older, skip, or run both. A paused run counts as active. A pause has a time limit, after which the run is cancelled, so a forgotten one cannot block others forever. The limit does not run during an emergency stop, while agent work is paused together with other work (FAC-34), or while nothing holds the run but a model that does not answer (FAC-2). Runs held up by a paused run say so, and the workflow's owner is told.
- **WF-12 Failure.** Steps can retry with increasing delays, continue on failure, or run a cleanup step. Failures notify the owner once per problem, not once per run. A call to an outside service that cannot be repeated safely is retried only if the author allows it, and an unknown outcome is shown as unknown.
- **WF-13 Loops.** When workflows trigger each other in a loop, Plumbline stops the chain at a set depth and shows the full chain to the owner.
- **WF-14 Run page.** Every run has a live page showing what started it, each step's state, output, cost, artifacts, and what it produced. It uses the same layout for checks, deployments, and agents.
- **WF-15 Control.** Runs can be cancelled, repeated entirely, or repeated from a failed step. Repeating makes a new run linked to the first, whose record does not change. Cancelling stops work promptly and still runs cleanup.
- **WF-16 Survives interruption.** A run that is waiting or in progress continues after Plumbline restarts. Finished steps are not repeated.
- **WF-17 Secrets.** Secrets belong to an organization, team, repository, or deployment target. A workflow must name each one it uses. Values cannot be read back after saving, and each use is logged. A secret can be limited to named branches. The secrets of a deployment target are given only to deployments its policy has allowed. The setting for each secret says plainly that it trusts everyone who can change the code that runs with it, including scripts a step calls.
- **WF-18 Reuse.** Workflows and steps can be shared as components with inputs, outputs, versions, and documentation. An organization has a catalog of its own and built-in components.
- **WF-19 Why it did or did not start.** For any recent event, the owner can see which workflows considered it, and which condition stopped each one that did not run.
- **WF-20 On and off.** Workflows can be paused and resumed. While paused, missed events are counted and can be replayed selectively.

### 7.9 Continuous integration and delivery (CI)

- **CI-1 Quick start.** For a new repository, Plumbline proposes working checks based on its contents. Accepting them takes one action.
- **CI-2 Environments for work.** Commands run in a clean, isolated environment defined by an image, setup steps, and size. Environments are shared by checks, agents, and people who want to reproduce a run.
- **CI-3 Matrices and splitting.** A step can run across combinations of versions and settings, with exclusions. Tests can be divided across machines by past duration.
- **CI-4 Speed.** Dependencies and results can be cached. Checks whose inputs did not change can reuse a previous result, which is labelled as reused and links to the original.
- **CI-5 Supporting services.** A step can use temporary services such as databases, which are ready before it starts.
- **CI-6 Logs.** Logs stream live, can be searched and folded, link to exact lines, and lead with the first real error.
- **CI-7 Test results.** Results are stored per test. A reader can see failures first, each test's history, slowest tests, and what changed since the base version.
- **CI-8 Unreliable tests.** Tests that pass and fail on the same contents are detected and given an owner and ticket. Setting one aside needs a reason and an end date, and appears as a weakened check (EV-10).
- **CI-9 Failure explanation.** A failed run offers a short explanation of the likely cause, with links to the supporting log lines and change, marked as a suggestion. An agent can be asked to fix it.
- **CI-10 Artifacts.** Runs can store files with a retention time, view common kinds in the browser, and pass them between steps.
- **CI-11 Build origin.** Build outputs carry a verifiable record of the source, steps, and environment that produced them.
- **CI-12 Deployment targets.** Targets such as staging and production have their own secrets, policy, approvals, and history. Each shows what is running there and what is waiting to go.
- **CI-13 Deployments.** A deployment can be gradual, paused, promoted, and rolled back. It can advance or roll back by itself based on health checks. Each links to the pull requests, tickets, and evidence it contains.
- **CI-14 Previews.** A pull request can have a temporary running copy, linked from its evidence, removed when the pull request closes.
- **CI-15 Own machines.** Organizations can attach their own machines to run work, group them, restrict who can use them, and see their health. These machines need only outgoing connections.
- **CI-16 Run it locally.** The same steps can be run on a developer's own machine from the command line, using the same environment.
- **CI-17 Debug.** A person with manage access, also through their own access token, can open a terminal in a failed run's environment for a limited time. An agent cannot, because what is typed there passes every check a workflow has. An environment an agent opens for its own work is CI-20. Access is recorded.
- **CI-18 Usage.** Time, cost, waiting time, and success rate are shown by workflow, repository, and team, with suggestions for reducing them.
- **CI-19 Outside checks.** A check run by another service can report its result for an exact version. If policy names that service, the result can count as a required check, including for G1 on the merge queue's combined version. It is always labelled as reported.
- **CI-20 A place to work.** A person or agent can open a running environment (CI-2) on a branch, with a terminal, and connect their own editor to it. It needs write access, or read access where policy allows it, and a budget that covers it.
  - It starts with the repository's dependencies ready, stops when idle, and keeps unpushed work for a stated time. Its cost counts toward a budget.
  - It can read that repository and, if whoever opened it may push to that branch, push to it. It has nothing else of their access. On a branch with untrusted content it cannot push either, until a person sends the changes from outside it.
  - It has no secrets unless a person with manage access allows one for that person and environment, after being told that they will be able to read it. It never has any on a branch with untrusted content (G14).
  - One opened by an agent is part of that agent's run, with its limits, record, and budget.
- **CI-21 Deploying without stored secrets.** A run can prove to an outside service which organization, repository, workflow, branch, and deployment target it belongs to, with a proof that expires within minutes. The service can then give it access with no secret kept in Plumbline.
  - It identifies each by an id that is never used again, as well as by name, and names the one service it is for, so that it is worth nothing elsewhere.
  - A run for a pull request or in the merge queue says so in its proof, and never claims the branch it targets. A proof names a deployment target only for a deployment that the target's policy allowed.
  - Such a proof is treated as a secret: the workflow names the service it is for, WF-17, CODE-18, and G14 apply, and each use is logged.
  - Guides cover setup for the largest cloud providers.
- **CI-22 Kinds of machine.** The documentation lists which operating systems, processors, and sizes are built in, which must include Linux on both common processor types. Others, such as macOS, Windows, and machines with graphics processors, can be attached as an organization's own (CI-15), and a step asks for them in the same way. A step that asks for a kind nobody provides says so at once and does not wait.

### 7.10 Agent factory (FAC)

**Agents**

- **FAC-1 Define an agent.** An agent has instructions, a model, tools, permissions, an environment, memory, and limits. It can be created by describing it, by form, or as text, with the same equivalence as WF-4.
  - An agent can be added like one that is there, under another name, with its instructions, tools, places, limits, and skills (TKT-9), without the skills that are in doubt. Whoever adds it could also have described it from nothing, sees everything that is copied, and answers for it. What the first one remembers from its own tasks is not copied (FAC-18), and neither is its record (FAC-35).
- **FAC-2 Choice of model.** An organization can connect several model providers with its own keys, including a self-hosted model. Agents can name a fallback. Without a provider, everything except agent steps works, and agent steps say what is missing.
  - When a model does not answer, work waits and does not fail. An agent tries again, then its fallback, and then its run pauses. Plumbline tries again now and then. Once the model answers, or the provider's settings change, everything that waited goes on by itself, unless something else holds it too.
  - Those who manage the organization are told: at once when a key is refused, and after a few minutes when a service is only busy. They and those whose work waits see one line for all of it, with the reason, however much waits.
  - A request that the provider rejects as invalid fails, because waiting does not help. So does a step that is allowed to fail, a test run, or a cleanup, because nothing should wait for it. An agent program of one's own (FAC-39) waits on its machine first, as described there.
  - A provider's key is replaced, and its end announced, as in FAC-19. Those who manage the organization are told.
- **FAC-3 Ability to work.** An agent can read and change code, run commands, use a browser and see the screen, use Plumbline through MCP, and use connected outside tools, each only if granted.
- **FAC-4 Outside agents.** Agents that run elsewhere, such as in a developer's editor or terminal, can join through MCP, claim tickets, and produce evidence. They appear as members with a sponsor, and their work is distinguished from work run by Plumbline.
  - Plumbline cannot see whether such an agent still runs, only when it was last heard from, and says so wherever it shows what the agent does.
  - Whoever gave it a ticket is told when it gives the ticket back, with its note, and when it neither holds nor finishes the ticket and nothing was heard from it for some hours, or for a day if it does other things meanwhile. All tickets of an agent that fell silent are one line, which goes when the agent is back. They are kept apart from those that were given back, because there is nothing to put right for them. A ticket that waits for something stays with it.
  - What comes for it, such as a message from a person or that its ticket has to wait again, is told with the next answer it gets through MCP. It is told once and stays in its inbox. It says what happened, who did it, and where to read it. It never contains what others wrote, which could be untrusted content (ACC-14). Through the API or the command line, the agent asks for it.
- **FAC-5 Repository guidance.** Agents follow guidance files kept in the repository. The run shows which guidance was used.

**Running and steering**

- **FAC-6 Live run.** A person can watch an agent work: its plan, actions, reasoning summary, commands, file changes, screen, and cost. The default view is a short list of milestones, with full detail available.
- **FAC-7 Steer.** The person who started a run, the agent's sponsor, or anyone with manage access can send a message to a running agent, pause it, stop it, change its limits, or take over its environment and hand it back.
  - What such a person writes on the ticket that an agent works on, under its run, or below its answer to them also reaches it while it works, without naming it. It reads this before it goes on. A message that names someone is for whoever it names. The agent is told only what it may read itself, and other people's messages there are not passed on to it. What agents write does not steer it.
  - If someone else changes the title, the description, or the acceptance criteria of the ticket that an agent works on, the agent is told which of these changed before it goes on. It reads the ticket again and notes what of its work no longer fits. An outside agent (FAC-4) is told with the next answer that it gets from Plumbline. No agent can finish the ticket before it wrote a note after the change. A pull request that merges still completes it without one (PLAN-10).
  - If a person cancels the ticket or closes it as a duplicate, or someone else gets it (TKT-12), the run that was begun for it ends. If an agent or a program cancels it or closes it as a duplicate, the run goes on and a person is asked. What the agent noted and pushed stays, and its pull requests stay open (NAV-15). An agent that has the ticket only as part of wider work is told to leave it and goes on with the rest. Before a person cancels a ticket, they see which agent stops, which tickets no longer wait for it, and how many pull requests stay open. Undoing it gives the ticket back to the same agent.
  - What a program writes for a person reaches an agent only if it names the agent, and steers it or gives it work only as far as the program's own access goes (ACC-6), also when the person could do more. The same holds for a person's message that a program has changed. Work that it may begin this way then has the access of the person and the agent, as any work that a program starts.
  - Below the box, whoever writes there sees which agents read it, whether they have read the last message, and when the work there is over and nobody does.
  - While a person pauses a run, an agent, or agent work together (FAC-34), the machine that an agent works on holds still, with its files and memory, for up to two hours. Nothing runs on it, the run's access is refused, and its working time stands still. Someone who had taken it over gives it back. If the run goes on by then, the agent goes on where it was, and is told how long the pause took. A connection that it had open to somewhere else may have ended.
  - After that, the machine is given up and what was not pushed from it is gone. The same happens at once where a machine cannot hold still or no budget covers it, on an emergency stop (FAC-17), and when the run pauses for another reason, such as a budget. The page of the run says until when the machine is kept, or since when it is gone. The agent then begins again on a new one.
  - A step that is a command does not hold still. It begins again when the run goes on (LIFE-5).
- **FAC-8 Ask people.** An agent that needs a person posts a decision with options, a recommendation, and what happens if there is no answer by a deadline. It names the ticket and goal it is for, and what waits on it. That can only be to wait, stop, or take an option that needs no approval. No answer is never an approval. It continues with other work when it can. Decisions appear in the inbox, in chat, and on the related object, and can be answered in any of them.
  - An agent that is given a ticket which contradicts itself, or which can mean two things that lead to different work, asks before it begins. A detail that is easy to change later it decides itself, and names it with its result (FAC-11). Whether it notices is up to its model.
  - What a ticket means is asked of whoever wrote it, if they are a person who may still change it. If they neither answer nor take the question within four hours, whoever gave the ticket out is asked too, or whoever answers for the agent if that person has left. The first ones can still answer. The answer stands with the ticket for whoever works on it next, and does not change its description.
  - An approval, or an answer after which something is done at once, is still asked only of those who asked for the work.
  - An outside agent (FAC-4) can name whom it asks. If it names nobody, the same people are told in the same order. Where nobody is known who gave it the ticket, that is whoever answers for the agent. Anyone else with write access there can still answer. If someone else closes the ticket, the question is taken back, unless it has a deadline or a pull request for the ticket merged.
  - An answer can be changed later (LIFE-6). Agents still at work with it are told. Tickets that agents handed in or finished with the earlier answer are listed, as far as the person may give them out. In the same step the person can send these back, each to its agent, which reads the new answer first. Finished ones are opened again.
  - Work that is not sent back says to whoever looks at it that an answer behind it was changed, until the answer is the earlier one again. This does not cover a ticket that a person finished themselves, tickets built on such work, or the open pull requests of agents that stopped.
  - Sending work back does not show what was asked and answered to people who could not read it before, and words in the question that are untrusted content stay so (ACC-14).
  - An agent that is refused access its task needs can ask for it, with its reason, and wait. All agents that lack the same at the same place are shown as one question. Once they have the access, however it came, their work goes on by itself.
  - It is given by someone who has manage access to the place, and who also is the agent's sponsor, answers for the sponsor at the time (NAV-14), or manages the organization. They give exactly what was asked, until someone takes it back. No standing answer (NAV-14) gives access. If the run that asks has read untrusted content, the question says so, and only a person can give it. A question from an outside agent (FAC-4) says that Plumbline does not know what that agent read.
  - They can refuse, with a reason. The agent hears it, goes on without, and does not ask for the same again. What was refused stays listed and can still be given.
  - Nobody is asked where nobody could give it or where giving it would not help, such as when policy, the workflow, or whoever the work is for limits the agent to less. The agent is told so at once, within the limits of ACC-7. Its reason is shown only to those who may read its run.
- **FAC-9 Approval for risky actions.** Policy names actions that need a person's approval, such as deploying to production or deleting data. The request shows exactly what will happen. Approval covers only that action.
- **FAC-10 Helpers.** An agent can start other agents for parts of its work, within its own permissions and budget. The whole tree is visible, and stopping the parent stops the rest.
- **FAC-11 Results.** A run ends with a clear outcome: what was produced, what was not, and what needs attention. What was not done is also shown on the tickets it finished (PLAN-8). So is what the agent took for granted where nobody had said, as far as it names it. For a pull request, both are shown there before it merges (PR-19). If the agent goes on with it in a later run (PR-14), it is shown what it had left or taken for granted, and that stays on the pull request until the agent says that it does not hold any more. What it says so about can still be read there. Nobody checks whether that is so. Results can be pull requests, tickets, documents, messages, reviews, evidence, and files.
- **FAC-12 Evidence by default.** An agent that changes code supplies evidence for each acceptance criterion or states which it could not support. When it changes something visible, it records before and after.
- **FAC-13 Transcript.** The full record of a run is kept, can be searched, and is linked from everything the run produced. Access to it follows the most restricted thing the run read.

**Safety**

- **FAC-14 Untrusted content.** Text from outsiders, web pages, and outside tools is treated as information, not instruction. A run that has read untrusted content cannot use abilities its workflow does not list as allowed for that case. The run page shows where untrusted content entered. Connections that Plumbline uses on a run's behalf, such as the model provider and FAC-19, are not given to the run as secrets, and what an untrusted run may do through them follows this same list.
- **FAC-15 Containment.** Each run is isolated from others and can reach only allowed network addresses. Blocked attempts are shown on the run page.
- **FAC-16 Budgets.** Budgets apply to a run, workflow, agent, team, and organization, by period. People are warned before a limit. Reaching it pauses work in a state that can be resumed.
  - One task of an agent also has a limit on how often it asks its model, and a task given to an agent directly has one on how long it works. Reaching either pauses it in the same way. Whoever answers for it can give it more, and it goes on where it stopped, or end it. Shortly before, the agent is asked to say what it has, what is left, and what finishing would take.
  - A helper (FAC-10) or a rehearsal that reaches its limit on requests fails instead. An agent program of one's own (FAC-39) waits on its machine first, and then its task pauses. A run of a workflow that someone wrote still ends at its time limit (WF-10).
  - When a shared budget is used up, those who may decide about it find one line on Now (NAV-2) that says how much work waits for it. Behind it stands, for each piece of work they can see, how far it is, what it cost, about what the rest may cost, and whether it is urgent or keeps other tickets waiting. What the rest may cost is a guess from the parts of its plan that are done. Where none is done, only the cost so far is shown.
    - Work that waits in places they cannot see, such as a conversation with one's own agent, is counted, and its next steps are in the amount that is offered. Nothing else is said about it, not even when it will be given up. It cannot be put first by itself, only go on together with everything else. Whoever may not decide is not told that there is any.
    - They let all of it go on, or choose some of it to go first, and can add money in the same step. That money counts only until the budget starts again. To allow more for good, they raise the budget.
    - What was chosen goes first together with everything it starts. All other work that spends from this budget waits until the chosen work is over or the budget starts again, also work that begins meanwhile, and then goes on by itself. Work that has waited for as long as its workflow allows is given up, and the page says when that will be.
    - Whoever manages what the budget is for decides, or whoever answers for the agent if the budget is an agent's own. An agent cannot. A person's access token is enough (ACC-11). In the budget of a single agent nothing can be put first.
    - A ticket whose agent waits for money says so, and what it waits for. The list of agents shows that agent as waiting and not as at work.
    - If chosen work itself waits, such as for a person's answer, the money waits with it until someone chooses again. Plumbline does not point that out. Nobody is asked to choose before the money is gone.
- **FAC-17 Emergency stop.** An administrator can stop all agent activity in an organization, team, or repository at once. Every agent run there, and every run of a workflow for which an agent still counts (CODE-18), pauses immediately, no cleanup runs, and no new one starts. Machines are taken away at once, also those that already hold still for a pause (FAC-7), so what was not pushed from them is gone. The person is told this before they confirm. Runs that were already cancelling pause too. While the stop is in force, a run can only be cancelled without cleanup, and the run lists what was not cleaned up. When the stop is lifted, each run can be continued or cancelled, one by one or together.
- **FAC-18 Memory that can be checked.** An agent's memory across runs can be viewed, edited, and cleared by its sponsor. A memory is shown to, and used for, only those who can read everything it came from, checked each time. If a source has been removed, those who could read it at that moment count. When an agent gets a new sponsor, memories from sources the new sponsor cannot read are hidden from both the sponsor and the agent. The people in the conversations they came from can still see and delete them. Entries that came from untrusted content are marked and are not used by trusted runs until a person accepts them (ACC-14).

**Building a factory**

- **FAC-19 Connections.** Built-in connections to outside services supply triggers and tools. They include GitHub, GitLab, Slack, Linear, Jira, Sentry, PagerDuty, and email. Any MCP server can be connected as a tool, with control over which of its tools are allowed.
  - A key can be replaced without stopping an agent. The one before stays, sealed, until the service has accepted the new one. If the new one is refused, the same request is made with the one before, which is then kept, and whoever manages the connection is told.
  - Where the service offers a way to ask, a new key is tried as soon as it is entered. Otherwise the first agent that uses it finds out. The documentation says which services are tried at once.
  - Whoever manages a connection is told in the inbox some days before its key ends, with how many agents need it. The service says when that is, or a person does. Where neither did, nobody is warned.
  - Those who manage it can see which agents need the key. Workflows that the service starts are not in that list.
- **FAC-20 Ready-made workflows.** The product ships with these, each usable in a few clicks and fully editable:
  - ticket to pull request
  - review a pull request
  - supply missing evidence, including proofs and recordings
  - fix a failed check
  - resolve a merge conflict
  - triage and find duplicates
  - bug report in chat to ticket and fix
  - update dependencies
  - security review
  - repair unreliable tests
  - keep documentation current
  - draft release notes
  - investigate an incident
  - weekly summary of a team's work, posted to a channel
  - break down a goal into tickets.
- **FAC-21 Factory view.** The Agents place (NAV-12) shows the flow of work across all workflows: what is waiting, running, blocked on a person, and done, with throughput, cost, and failures. Any item can be opened in place.
  - It says which agents are free for work, which are those with nothing left to do and those whose work only waits for a look, and why: tickets are ready and nobody took them, the rest waits on something, or nothing is planned. A person can give each its next ticket there in one step, or let them go on by themselves (TKT-11). When several are given out together, as many tickets go out as there are agents who can do them, and the more urgent ones come first.
  - An agent that works elsewhere (FAC-4) and gave no sign of life since its lease ran out (TKT-12) is not listed as without work, and is not offered another ticket there. It counts as at work for up to two hours after it was last heard from, and then as not heard from. Connecting, writing a message elsewhere, opening a pull request, or taking or closing a ticket ends this. A message on the ticket it had does not: the two hours then count from that message. After seven days it is no longer counted.
    - Nobody is told of the silence, unless a person gave the agent the ticket. Once someone else takes the ticket, nothing says any more that the agent fell silent.
  - A ticket that an agent stopped at goes to another one, if another free agent can do it. What someone else took or was given meanwhile is left as it is.
  - When agents stop at tickets that a person gave them, that person's inbox lists each reason once, with who stopped for it and at which tickets, and has room for what is different now. Each agent reads the answer to its own reason first, with its ticket (TKT-15). Whoever answers only some gives only those again, and the others stay in the inbox. Without any answer, all can still be given again as they were.
    - The same reason in other words counts as another one, and each ticket left without a reason stands by itself. Nothing checks whether an answer settles the reason.
    - The ticket says why directly below who stopped, as far as the reader may know it. Whoever may change the ticket can give it to the same agent again there, and say what is different now. Where several agents left it, what the next one has to know is said as described below.
    - Agents that could not begin, or that fell silent, are given their tickets again without such an answer. An agent that took a ticket by itself is in nobody's inbox when it stops. Giving out the tickets of a goal (PLAN-7) shows the reasons, and has no room for an answer.
  - Before they go out, those that need a look are shown first, with the reason: a ticket with nothing but a title, one with nearly the same title as a ticket that someone has or that goes out with it (TKT-25), one whose last agent was heard from less than two hours ago and may still be at it, and one that several agents left one after the other. The second of two alike is not chosen unless the person chooses it. Nor is one that several agents left, or one whose last agent may still be at it, which goes out after all others.
    - That several agents left a ticket is said from the second agent on, for seven days, until a person says something on the ticket or changes what it asks for. Any word of a person ends it, whether it helps or not. What agents and programs write does not. The ticket names these agents, each with when and why it stopped, in its own words as far as the reader may know them, and its run if Plumbline ran it. What an agent wrote before a person last spoke there is not shown as its reason. Whoever may change the ticket can say there what the next one has to know.
    - An agent that goes on by itself (TKT-11) can still take such a ticket.
  - For each team it says how many of its ready tickets agents stopped at, whether they gave them up or were not heard from again.
  - The same is said on a single ticket before someone gives it to an agent: that it has nothing but a title, that someone has one with nearly the same title, that whoever had it may still be at it, that several agents left it, or that no agent of the team can do it, and why. Where there is a step that settles it, it comes with that step, and none of them stops anyone. If nothing stands against it, nothing is shown.
    - In the list of agents, those that lack nothing for the ticket come first, and of those the one with the least to do. Beside each stands what it lacks and how many other tickets it has, as far as the reader can see them.
    - What the work may cost, a budget that is used up, and the same work that is done already are not said there. Setting the assignee among the details of a ticket says none of this.
  - It points out ready tickets that no agent of the team can do, with what is missing. Someone who may do so can record there who has the skill.
    - If an agent that could do it is only paused, both this list and the ticket itself name that agent instead. If a person paused it, whoever may let it go on does so there. Otherwise there is a link to why it is paused. An agent that is held back because another agent is paused is not named.
  - For agents that go on by themselves, it says until when and in whose name, how many tickets they took, how many are done or in review, how many they gave up, and why one takes no more.
  - It covers outside agents (FAC-4) as well, as far as their work is recorded here: tickets they hold, pull requests, messages, and questions. What is not recorded is shown as not known, and never as nothing going on. The same holds for FAC-34, FAC-36, FAC-37, and NAV-15.
- **FAC-22 Quality.** Each workflow and agent shows results over time: how often its work was merged, reverted, sent back, or abandoned, how much human time it took, and cost per merged change.
- **FAC-23 Compare.** Two versions of an agent or workflow can be run on the same set of past tasks and compared on outcome, cost, and time. Results state how many tasks were used and do not claim a winner without enough of them.
- **FAC-24 Improve.** Plumbline can propose changes to an agent or workflow based on its failures. A proposal includes the comparison from FAC-23 and is applied only after approval.
- **FAC-25 Unattended merging.** Policy can allow changes to merge with no person involved, limited by path, size, risk, evidence, and author. Changes with untrusted origin (ACC-14) are refused unless the policy explicitly allows them. The limit in MQ-5 on queuing the same contents cannot be removed for changes that merge this way, and it counts the same contents across all pull requests to the same branch, so opening a new pull request does not reset it. The setting is off to begin with, shows its consequences when turned on, and can be tried in report-only mode against past pull requests.
- **FAC-26 No borrowed authority.** A person cannot use an agent to do something they could not do themselves, unless the workflow explicitly offers that action to people like them. The run shows who asked.
- **FAC-27 Results do not leak.** A run cannot put its results where they could be read by people who cannot read everything the run read. There are two exceptions: someone with manage access to the restricted source has allowed that workflow to publish to that place, or a person who can read the source approves the exact content. A refusal names the source only to people who can see it. This covers messages, tickets, pull requests, evidence, memory, and calls to outside services. It does not cover requests to model providers the organization has turned on (QUAL-14).
- **FAC-28 Rules have a person behind them.** A rule here is one of these, set for an organization, team, or repository: policy, critical markings, code owners, standing answers (NAV-14), and what FAC-30 watches for and holds. Who has access is not a rule in this sense: ACC-13 says who may change it, and ACC-7 explains it.
  - Each rule shows who proposed it, which person agreed to it and when, its reason, and what it has stopped, as far as the viewer may see that. A rule cannot be saved without a reason. Rules built into Plumbline are shown as built in, with theirs. Imported rules (ADM-4) are marked as imported with no reason given, and those who can change them are asked to add one.
  - An agent can propose a new rule or a change to one, stricter or looser. It binds nobody until a person who may set that rule agrees to exactly that text. Until then the earlier rule stays in force. Agreeing is refused if the text or the rule it changes is no longer what the person was shown. A workflow that a policy requires is part of that policy, so changing one outside a pull request needs a person in the same way.
  - A refusal names the rule, its reason, and who can change it, within the limits of ACC-7. The person or agent refused can question the rule from there, which reaches those who can change it.
  - Tests and checks can also stop someone, and are not rules in this sense, so an agent can add one without a person. When one stops a change, the refusal shows which test failed, the change that added it, who or what wrote it, the claim it supports, and which person accepted it. If it supports no claim or no person accepted it, the refusal says so. It can be questioned from there in the same way.
  - A hold stops others until it is lifted: a paused queue, a freeze on merging, a blocking review, or access taken away. Each shows who placed it, why, and who can lift it. A pause or freeze placed by an agent ends after a day at most, unless policy sets another limit, and only a person can extend it or let an agent place another within a day of it. An agent's blocking review can be dismissed, with a reason, by anyone whose approval of that change would count.
  - What an agent says in a message, its memory, or a guidance file is never a rule, and Plumbline refuses nothing because of it.
  - If the person who agreed to a rule leaves, the rule stays in force, apart from standing answers (NAV-14), and those who can change it are asked to confirm or remove it.
- **FAC-29 What agents told each other.** What agents write to each other can be read as a story. This covers direct messages, messages between a run and its helpers, notes on tickets, comments on pull requests, and shared memory. The page says what it does not cover, such as files, and what outside agents (FAC-4) tell each other elsewhere.
  - Exchanges are grouped by what came of them, such as a pull request, a ticket, or a decision. Those that led to nothing are listed too.
  - Each group is retold in plain words, marked as written by a model. Every statement in it is one step from the messages it came from.
  - The groups, the counts, and the list of messages the retelling does not cover come from the record, not from the model. The messages are untrusted to the model that retells them (FAC-14). An action flagged under FAC-30 is always shown with its group, whatever the model wrote.
  - A retelling is shown only to those who can read everything it was made from. Others see that there is something they cannot read only where that is not itself private.
  - Terms that agents coined are explained where they appear, with who used them first and where. People can correct an explanation.
  - Messages are kept as long as the place they were written in keeps them. The page says when some are gone, and a retelling goes when its messages do.
  - Without a model provider, the groups and the original messages are still there, and the page says why there is no retelling.
- **FAC-30 Odd behavior.** Plumbline flags agent work whose recorded actions a person should look at.
  - It flags at least work that weakens a check (EV-10) which the same work had failed, that tries an action more than twice after being refused it, within a period shown on the page, that tries to reach what it is not allowed to (FAC-15), or that reports something the record does not show, such as tests passing that never ran.
  - Refusals count wherever the agent works: in Plumbline, in a program of its own (FAC-39), or elsewhere (FAC-4). For one that works elsewhere they are one flag, whatever it tried, since they belong to no recorded run. It is shown only to its sponsor, to whoever answers for them (NAV-14), and to those who manage the organization, and the agent can be paused from there. What a paused agent tries is not added. Being told that something does not exist is not counted as a refusal, although it may be one.
  - Work is looked at as a whole: everything done for the same ticket or pull request, a run with all its helpers, and repeated runs of the same agent. Splitting it over several runs does not avoid a flag. The flag names every run involved, and the results of flagged work include anything one of those runs had a part in.
  - Flags come from what Plumbline recorded. The agent's own account counts only as something to compare with the record.
  - A flag says what happened, in order, with a link to each action, and why that is unusual. It is a reason to look, not a finding of fault. It goes to the sponsors of the agents involved and to administrators, and shows each of them only what they may read.
  - Policy can hold the results of flagged work, so that they are not merged, deployed, or sent outside. A flag raised while a pull request is queued then takes it out of the queue. One raised after merging offers a revert (PR-16).
  - Only a person can close a flag, as harmless or as a problem, with a reason: a sponsor of an agent involved, whoever answers for that sponsor for a period (NAV-14), or someone with manage access. Policy can require someone other than a sponsor, which rules out both of the first. No agent can remove, close, or hide one. Only a person can change the outcome later, and the record of each step stays.
  - Held results are released once no flag holds them, as in LIFE-10. A problem is repaired when a person accepts a new version, and only versions accepted this way are released.
  - The page lists what is watched for and what is not, how often each kind of flag was closed as harmless, and who turned any kind off. Work by outside agents (FAC-4) and by clients acting for a person (ACC-11) is only partly recorded, and is listed as such. No flags does not mean that nothing is wrong, and the page says so.
- **FAC-31 An agent of one's own.** Each person can have an agent that works for them across Plumbline, so that directing many agents can be one conversation.
  - It takes a request in plain words, hands the parts to other agents or workflows, follows them, and comes back with the result or with a question it could not settle. The person can always see whom it asked for what.
  - It is an agent like any other, with that person as sponsor. It can do no more than the person has allowed it, and nothing that needs a person (ACC-11). What it writes is shown as written by it, never by the person.
  - The box in NAV-12 and direct messages with it are one conversation. The box keeps its own rule, that an action worked out from the person's words waits for them to agree. Work the person has agreed to hand over goes on without further questions, within its budget.
  - The conversation is private to the person (FAC-27). A request the person made may be passed on. Plumbline shows them its exact text the first time it goes to a new place, and keeps every such text where they can see it. Nothing else from the conversation goes with it unless they agree to exactly that text.
  - A person can give it standing requests, such as "tell me when a customer reports a payment problem". They are listed, say when they last did something, and can be changed or ended.
  - What it remembers follows FAC-18, so what comes from its conversation with the person is seen by no one else. Policy can turn personal agents off or limit what they may do. When the person leaves, the agent ends once its open work has been handed over, and nobody else takes it over.
- **FAC-32 Corrections that last.** When a person sends work back, rejects it, reverts it, or corrects an agent in conversation, they can say that it should hold from now on.
  - Plumbline proposes where to keep it: this agent's memory, its instructions, the repository's guidance (FAC-5), or a rule (FAC-28). It shows the exact text and which agents it will reach.
  - It is kept only when someone who may change that place agrees. A correction to guidance in a repository is a pull request like any other.
  - A correction from someone without write access is untrusted content (ACC-14). It is only a proposal, and is marked as such to whoever decides to keep it.
  - Later runs show which corrections they were given. If the same correction is needed again, the person is told that the earlier one did not work, and can make it a check or a rule instead.
  - When a person sends work back for much the same reason as other agents' work lately, in a review, by sending back a ticket that an agent says is done (TKT-24), or by opening a finished one again (PLAN-10), they are told, and can say it once for all of those agents. Reasons are compared by their words, so some are missed, and the documentation says so. Nobody else learns what the person had asked for.
  - A correction kept in memory or instructions reaches the agents it is for in the work they are doing, before their next step, and so does a later change to it or its end. An agent program of one's own (FAC-39) hears it with its next request to its model, and an outside agent (FAC-4) with its next request to Plumbline. Work finished before its agent heard the correction does not count as ignoring it.
  - The page of such a correction lists tickets that agents finished and changes of theirs that merged in the weeks before they heard it, and that may have the same fault. Beside a ticket stand the last words of its agent. Beside a change stands the line that shows it, or else what the agent wrote, and a change is left out once that line is gone from the branch. They are found by their words, so some are missed and some are right as they are, and the page says how many were looked through. A person with write access to a ticket, also through their own access token, can have it done again, which opens it with the correction as the reason (PLAN-10).
  - Changes can be chosen in the same step. The ticket that a change was made for is opened again. For changes without one, each agent gets one new ticket for all of them in a repository, which shows neither their titles nor their code, since its readers may not be able to read the repository. This takes write access to the ticket, or to a team in which the agent works. No change is given out twice for the same correction, and the page lists the tickets in which work is done again and says how many of them are done.
  - Nothing earlier is listed for a correction that was kept as guidance or as a rule, since Plumbline does not know when each agent first heard it.
  - If an agent took something for granted and it is wrong (PR-19), a person can say once what holds instead, also after the change merged. They see what else rests on the same guess, as far as they may read it: merged changes, open pull requests, tickets that agents are on, and what agents remember. If there is more that they cannot see, they are told so, unless it is private.
    - Only a person can do this, and it needs write access to each thing that they choose. A merged change is repaired in its ticket by the agent that made it. An open pull request goes back to its author. A ticket in hand asks for what is right from then on, and its agent cannot finish before it wrote a note after that. An agent remembers what is right instead, if this person may change every memory of it that says so. Notes on these tickets no longer hand the guess on as if it held.
    - It can be kept in the same step for work that begins later. Until then, nobody else hears it.
    - The page of the correction says what came of each, and names what rests on the guess later. Nobody is notified of that. If the text of the correction changes, what was put right asks for the new text, where the person may write. Retiring it takes nothing back.
    - Guesses are compared by their words, so the same one in other words is missed. Two of which only one says "not", or which name different numbers, are not the same. Where the words differ, they are shown before the person decides. If only those who may know a run can read them, it is said that everyone who can read the pull request will see them from then on. That an agent wrote a note does not show that its work is right.
  - Corrections can be listed, changed, and retired. Two that contradict each other are shown together, for a person to settle.
- **FAC-33 Spot checks.** Policy can have a share of the work that no person looked at, such as unattended merges and closed tickets, picked for a person to look at afterwards. That person took no part in it and does not sponsor an agent that did. Where there is nobody else with access, one who did may look, and the result says so.
  - Plumbline picks at random, with a larger share where the risk is higher. No agent can influence the choice or learn of it before its work has ended, and the choice can be verified later.
  - The person sees what was asked, what was done, and the evidence, and says whether they would have accepted it, and why if not. A problem can be reverted (PR-16), flagged (FAC-30), or turned into a correction (FAC-32) from there.
  - Results count in FAC-22. They say how much was looked at out of how much, and claim nothing about quality where too little was. Checks that nobody did are shown as not done.
- **FAC-34 Steer many at once.** A person can pause, resume, stop, or change the priority of all agent work for a goal, project, team, repository, or agent in one action, at once or until a set time.
  - They first see what it covers, and which of it they may not touch: FAC-7 says who may for a run, and write access is needed to change a priority. That part is sent as a proposal to someone who may.
  - Work that has been told of a change, here or under PLAN-16, and has not yet said what it will do about it is shown as not caught up.
  - While paused, new work it covers does not start. Events that would start it keep their place, or the reason they did not start is recorded (G10). Resuming touches only what the same action paused, not what a budget or someone else stopped. The machines of paused agents hold still as in FAC-7.
  - Pausing an outside agent stops what it can do in Plumbline and not the program itself, and the page says so.
  - It differs from the emergency stop (FAC-17), which only an administrator uses. Here, cleanup runs, and work ends at a point where it can be taken up again.
- **FAC-35 Freedom follows the record.** For each agent and kind of work, one page shows how its work has turned out (FAC-22, FAC-33) next to what it may do without a person.
  - Plumbline suggests more freedom where the record supports it, and less where it does not, with the numbers and how many cases they rest on. Too few cases are no reason for more.
  - More freedom is a change of policy, so a person agrees to it (FAC-28). Policy can say after which results an agent falls outside it, such as two reverts in a week. The policy that a person agreed to does not change. The sponsor is told, and a person gives it back.
  - A changed model, instructions, or tools start a new record. The earlier one stays visible beside it. Freedom given for the earlier record is put to a person again, and policy says whether it holds meanwhile. A restriction always stays.
- **FAC-36 Roster.** One list shows every agent a person may see: its team, sponsor, purpose, what it is doing, last work, cost, and record. It can be searched, filtered, and grouped.
  - It points out agents that do the same, that have been idle, that cost much for what comes of them, and sponsors with more agents than they keep up with, judged by questions and flags left waiting.
  - An agent whose pull request waits for someone is listed as waiting, and as at work again once it is sent back. With several pull requests, it counts as at work if one of them does not wait. An agent that was not heard from since its lease ran out is listed as such after two hours (FAC-21).
  - The page of an agent lists its work of the last 28 days and what came of each piece, as far as the reader may see it. A ticket that it left unfinished is there with its own reason, unless a person took it away or the agent took it up again. A merged change that someone wants to take back (PR-16) is marked as such until that is merged.
    - When several agents leave the same ticket, what is older than a week is forgotten. The numbers above the list count neither of the two.
  - A person can retire an agent, as in LIFE-8. Its access ends, its open work is handed over, and its history stays.
  - A person can take back in one step what one agent did since a time, such as when it worked on a wrong idea for days. They see what it made and changed, as far as they may see it, choose what goes, and give one reason. All of what they chose goes, or nothing does. It takes write access to each thing, and a person's access token is enough (ACC-11). An agent cannot do it.
    - Each merged change gets a pull request that reverts it (PR-16), and stays until that merges. Of two changes on the same lines, the earlier goes only together with the later, and their reverts are stacked. Open pull requests are closed. Tickets it made are cancelled, and those it closed are opened again. Documents and tickets it changed say again what they said before, documents it began are put away, and facts it saved no longer count (TKT-16). Nothing is erased, and each says why it went.
    - A ticket that a merged change finished opens again by itself once the revert merges (PLAN-10). If the agent had made that ticket itself, it is chosen along with the change and cancelled at once. The person can leave it out, and the page says that it then opens again. A ticket that the agent made and somebody else finished is not named.
    - What cannot go this way is named, with the reason: a change with later ones on the same lines, a document that it changed or began and others wrote in since, a ticket whose text others changed too or of which it changed something else, such as labels, and what the person may not change. A ticket that someone else works on says so.
    - Messages and comments stay, and their number is shown. Labels, links, files, and workflows that it changed, and what it remembers for itself (FAC-18), are not listed. If it did more than is looked through, the page says so. The agent goes on working unless someone pauses it, which the page says too.
- **FAC-37 Wasted effort.** Plumbline points out agents that get in each other's way: undoing each other's work, waiting on each other in a circle outside tickets, exchanging many messages with no result, doing the same work twice, taking the same ticket one after the other and leaving it unfinished, using up money, requests to its model, or time without progress, waiting for something that does not exist, or holding back because of a rule that nobody set (FAC-28), as far as they say so in what they write.
  - It is shown to their sponsors as trouble, apart from the flags in FAC-30. It implies no fault, holds no results, and clears itself when it ends.
  - Each says what it costs, and offers what would end it, such as pausing one of them, combining the work, or settling which of two results stands. Changes that undo each other are never listed as separate successes.
  - A ticket counts as left again and again once agents left it more than twice within a week, and more than one of them did. Whoever is about to give it to an agent reads of it from the second agent on (FAC-21). A ticket that has to wait, or that a person took away or took on, does not count. It is shown with what each agent said when it left. What the person answers stands on the ticket for whoever takes it next.
- **FAC-38 Move work between places.** Work with an agent can move from a developer's machine to Plumbline and back, with the conversation, plan, changes, and ticket.
  - The person sees what will be sent before it is, and recognizable credentials are left out (CODE-13).
  - The move gives no new access. What was done elsewhere is shown as reported by that person's client (ACC-11), and only what is done in Plumbline counts as recorded here. What arrives is untrusted (ACC-14) until the person, who sees it before sending, accepts it.
  - The lease moves along, so two copies never work on the same ticket at once.
- **FAC-39 Your own agent program.** An organization can run an existing agent program, such as a command line coding agent, inside Plumbline's environments, in place of the built-in one.
  - A person with manage access chooses the program and its exact version. It never updates itself, and a new version is a change under CODE-18. Chosen this way, the program counts as trusted (ACC-14). What it remembers between runs is kept only as FAC-18 allows.
  - It has the same permissions, containment, budget, emergency stop, and flags. It reaches its model and Plumbline only through connections that Plumbline records and limits, so that G9, G14, and G16 hold.
  - Its commands, file changes, and messages appear in the live run (FAC-6). What the program does not reveal, such as its plan, is shown as not available and is not guessed.
  - A person can write to it while it works (FAC-7), and it reads that with its next request to its model. Its page shows whether it has read it. If it was done before it read what a person wrote, it does not end, but goes on with that on the same machine. If it failed, it is not started again.
  - When it reaches a limit of its task (FAC-16), or its model does not answer (FAC-2), its next request waits. Its machine stays with everything on it for up to two hours, and its working time stands still. Once it gets more, or the model answers, it goes on where it was, and no request is paid for twice. Keeping the machine costs money, so it is kept only where every shared budget can cover it.
  - After that the run pauses and the machine is gone. When it goes on, the program begins again on a new one, is told that it had begun before, and finds only what it had pushed or written in Plumbline. It is told shortly before a limit, so that it can push. How long a program itself waits for an answer is its own choice, and one that gives up ends its task.
  - The documentation names the programs that are supported and tested, and how to add another.

### 7.11 Chat (CHAT)

- **CHAT-1 Places.** Public and private channels, direct messages, and group messages. Channels have a topic, a purpose, pinned items, and members, and can be archived.
- **CHAT-2 Messages.** Formatted text, code with highlighting, files, images, video, emoji including custom ones, reactions, editing, and deletion. Edits are marked. Messages can be scheduled and drafts are kept across devices.
- **CHAT-3 Threads.** Any message can start a thread. People can follow threads, and reply in the channel as well.
- **CHAT-4 Mentions and groups.** Mention a person, agent, team, channel, or custom group. Large mentions ask for confirmation.
- **CHAT-5 Live objects.** A link to any Plumbline object shows a live preview with its current state and the main actions, such as approve or claim. Viewers without access see only that something private was linked.
- **CHAT-6 One conversation per object.** The discussion on a ticket, pull request, or run can be followed in a channel as a thread. A reply in either place is the same message, seen in both. Reading it needs access to the object. A channel member without that sees only that a private conversation is linked. Giving them access is a separate, deliberate step.
- **CHAT-7 Turn talk into work.** A message or thread can become a ticket, document, or decision. The result links back, and the thread shows its progress.
- **CHAT-8 Agents in chat.** Mentioning an agent starts or continues its work, and it answers in the thread. It sees only what both it and the people in that conversation may see. A lengthy task shows one message that updates, not many.
  - Naming an agent on what it already works on reaches that work, if whoever names it may steer it (FAC-7). It says so in the thread, and no second task begins beside the first.
  - Someone who may not steer that work, but may give the agent work there, gets a task of their own. That task is told of the first and does not do its work again.
  - Comments on a pull request are for its reviewers. They reach the agent that wrote it only if they name it.
- **CHAT-9 Decisions.** A decision, the same object as in FAC-8 and TKT-6, can be posted, answered, and closed. The outcome is recorded, can be searched, and links to what it affected.
- **CHAT-10 Catch up.** Unread markers, a combined view of unread messages, and a summary of a channel or thread since the last visit, with links to the source messages.
- **CHAT-11 Presence and quiet.** Status, working hours, and do not disturb. Urgent messages can break through when permitted.
- **CHAT-12 Search.** Find messages by text, person, place, date, and attachments.
- **CHAT-13 Guests and shared channels.** Outside guests can be invited to named channels. Two organizations can share a channel, each keeping control of its own members. A shared channel has one retention period for everyone, the shorter of the two organizations', shown when the channel is shared and whenever it changes.
- **CHAT-14 Automation posts.** Workflow posts are visually distinct, grouped, and can be muted separately from people.
- **CHAT-15 Retention and moderation.** Administrators set how long messages are kept. Channel managers can remove messages, which leaves a visible marker.
- **CHAT-16 Reconnect.** After losing connection, the app catches up without gaps or repeats. Messages written while disconnected are sent once on return, or clearly shown as unsent.
- **CHAT-17 Agents in private conversations.** An agent reads a private conversation only where its sponsor can read it too, as G9 requires.
  - An agent can be in a private channel only while its sponsor is in it. If the sponsor leaves, the agent can no longer read or post there.
  - A direct or group message with an agent includes its sponsor. Everyone sees this before writing the first message, and who the sponsor is stays visible in the conversation. The sponsor is not notified of each message unless they ask to be.
  - Adding an agent to an existing direct or group message starts a new conversation, so that nothing written earlier is shown to the agent or its sponsor. Mentioning an agent there offers to do the same, and sends the agent nothing until someone accepts.
  - If the sponsor leaves a group message, the agent can no longer read or post there.
  - When the sponsor is a team, every member of it can read the agent's direct and group messages. The notice before the first message says so and gives the number of people. Someone who joins the team later sees only what is written after they join. The agent can be in a private channel only while the team itself has been added to it, which gives every member access.
  - If an agent gets a new sponsor, its direct and group messages continue in new conversations. The new sponsor cannot read the earlier ones, and neither can the agent. In a private channel, the agent waits until the new sponsor is in it.
- **CHAT-18 Public questions.** A public repository can have a public place for questions and discussion, which someone with manage access turns on. Anyone signed in can ask and answer. Whoever asked, or anyone with write access, can mark an answer as the answer or make the question a ticket. ADM-13 applies, and what is written there is untrusted content.
- **CHAT-19 Many channels.** People can browse the channels they may join, group theirs into sections, mark favorites, and mute or leave several at once. Channels they no longer read are suggested for leaving.

### 7.12 MCP, API, and command line (MCP)

- **MCP-1 Full counterpart.** Every view has an MCP way to read the same information, and every action has an MCP way to do it. New features are not finished until this is true.
- **MCP-2 Visible parity.** A public page lists every view and action with its MCP counterpart. It is generated from the product, and any gap counts as a defect.
- **MCP-3 Exceptions.** Only these have no MCP counterpart: entering or enrolling personal sign-in credentials, viewing the value of a newly created token, and confirmations that ACC-13 or policy reserves for a person. For each, MCP says what is needed and gives a link for the person.
- **MCP-4 Show me the call.** On any view or action, a person can copy the matching MCP request or command line command.
- **MCP-5 Agent work appears on screen.** Anything done through MCP is visible in the interface as it happens, with its author and route.
  - The page of what happened has one line for each piece of work: a ticket, the pull request that closes it, and questions about either. The line says the last that happened and opens to the rest. An agent that gave a ticket back, or was not heard from, is named. The same can be read through MCP, with what belongs to what.
    - A pull request that closes several tickets has a line of its own, and so has one whose ticket the reader cannot see. That there is such a ticket is not said. Pushes stay with their repository, and a change that takes another one back is not joined to it.
- **MCP-6 Sign in.** An MCP client connects by the standard authorization flow. The person sees what it asks for, can grant less, and can revoke it later. Organizations can restrict which clients may connect.
- **MCP-7 Fit for models.** Tools have clear names and descriptions. Related tools can be loaded in groups, so that a client need not take all of them. Results are compact by default, state when they are cut short, and say how to get more.
- **MCP-8 Useful errors.** Errors say what was wrong, whether trying again can help, and what to do instead.
- **MCP-9 Safe repetition.** Requests that change something can carry a key so that repeating them has no further effect. Changes can state the version they expect, and are refused if it has moved on.
- **MCP-10 Preview.** Actions that delete, merge, deploy, or change access can be previewed to show their effects.
- **MCP-11 Follow changes.** A client can follow an object or query and be told when it changes, and can catch up after a break.
- **MCP-12 Lengthy work.** Lengthy operations return at once with something to follow, report progress, and can be cancelled.
- **MCP-13 Reading evidence.** Agents can read evidence in forms they can use: structured results, step descriptions and still frames from video, and failing cases as data.
- **MCP-14 Current standard.** Plumbline supports the current published version of the MCP specification and the one before it, and works with common clients. Guides cover setup for the most used ones.
- **MCP-15 API.** A documented HTTP API offers the same abilities, with versions, stated limits, and at least twelve months' notice before a breaking change.
- **MCP-16 Outgoing web requests.** Organizations can send events to outside addresses, signed, retried, and with a log from which deliveries can be repeated.
- **MCP-17 Command line.** One command line program covers the same abilities, with readable output for people and structured output for programs. It works on Linux, macOS, and Windows.

### 7.13 Home, inbox, and search (NAV)

- **NAV-1 One interface.** All areas share navigation, components, terms, and shortcuts. A ticket, its pull request, its run, and its discussion are each one step from the others, and the same action has the same name, place, and shortcut in all of them.
- **NAV-2 Home.** Plumbline opens on Home, which is called Now (NAV-12). It shows what needs this person, each item with the actions that settle it: decisions waiting on them, reviews, proposed rules they may agree to (FAC-28), flags they may close (FAC-30), assigned tickets, their agents' work, and unread conversations, in this order: open flags and failures in production, then what people wait for, then what agents wait for, each by how long. An item says which ticket and goal it is for, and what waits on it.
- **NAV-3 Inbox.** All notifications arrive in one inbox. Each says why the person got it. Items about one object are combined. Items can be cleared, put off, and handled from the keyboard. An item resolved elsewhere clears itself.
- **NAV-4 Notification control.** People choose what reaches them by kind, source, and route: in the app, browser, email, or daily summary. Defaults favor requests from people and decisions over activity from bots.
- **NAV-5 Search everything.** One search covers code, tickets, pull requests, messages, documents, runs, evidence, and people, with filters and only results the searcher may see. New content can be found within a minute.
- **NAV-6 Ask.** A person can ask a question in plain language, such as "why did we change the retry limit?", and get an answer that links to its sources. If the sources do not answer it, Plumbline says so.
- **NAV-7 Command menu.** A keyboard menu reaches any page, object, or action.
- **NAV-8 Trace.** From any object, one view shows its chain: request, ticket, runs, pull request, evidence, merge, release, and deployment.
- **NAV-9 Links.** Every object, comment, evidence item, and log line has a permanent address. References typed as text become links.
- **NAV-10 First use.** A new organization can start from an import, an existing repository, or a sample project that shows each area with real content. A new user reaches a merged change, made with an agent where a model provider is connected, within 15 minutes.
- **NAV-11 Following.** Anyone can follow or mute a repository, path, ticket, project, pull request, or workflow, and see and change everything they follow in one place. Taking part follows an object automatically, and this can be turned off.
- **NAV-12 Main screens.** A few things are always one step away, on every screen and on a phone. The rest is reached from what it belongs to.
  - Four places are always shown: Now, for what needs this person. Work, for goals and what is being done toward each. Agents, for what agents are doing (FAC-21), who they are (FAC-36), their rules (FAC-28), what they told each other (FAC-29), and flags (FAC-30). Talk, for conversations.
  - One box to ask or tell is on every screen. It knows what the person is looking at. It finds things, answers questions, runs commands, starts work, and drafts workflows, and it is the one way into NAV-5, NAV-6, and NAV-7. Without a model provider it still finds things and runs commands, and says what it cannot do.
  - The box can do nothing the person could not. A command the person picks by name is their own action. When a model works out what to do from their words, the box shows the exact action and waits for the person to agree before anything changes. The record says that a model suggested it. Apart from the person's own words in the box, everything it reads, on the screen or elsewhere, is untrusted to it (FAC-14). An action that needs a person still asks for that person's own confirmation (ACC-11).
  - Every other page is reached from the object it belongs to, from the box, or from one list of all pages, which can be searched. No page is reached only by knowing its address.
  - Details start closed, and what is closed says what it holds, such as "12 bot comments". What EV-1 and PR-8 put in plain view, such as claims without support and comments from people, stays open. Anything that stops work or warns is never only behind a menu or a closed part: a refusal, a hold, a weakened check, a flag, lost connection, or the emergency stop for those who can use it.
- **NAV-13 Since you were away.** After an absence, one screen tells a person what happened in what they follow or are responsible for.
  - In this order: how many things wait for them now, with a link to Now (NAV-2), where they are, what merged or was deployed with no person involved, what was decided without them and by whom or by which default, how each goal moved, flags, and what was spent. A part in which nothing happened is left out. The summary by email still lists what waits.
  - Of what merged with no person involved, what went wrong comes first and leads to the reason, and changes about which nothing stands out are one line. A change that someone proposed to take back counts as gone wrong until the change that takes it back is merged, and as taken back after that. Whoever made the change is asked to review that proposal (PR-16).
  - It fits on one screen however much happened. It says how much it leaves out, and every line opens what it stands for.
  - The items and numbers come from the record. Where a model writes the words, they are marked as such, and the messages it reads are untrusted to it (FAC-14). Without a model provider the same items are shown as a plain list.
  - Under each finished ticket stand the last words of its agent, cut short and shown as its word, not as proof (PLAN-8). They let a person find what is not what they wanted without opening every ticket. A ticket that cost far more than the others finished in that time is marked.
  - It covers only what the person may read. They can choose the period, and get it as a daily or weekly summary (NAV-4).
- **NAV-14 Fewer questions.** Questions for people are the scarcest thing agents spend, and Plumbline keeps them few.
  - The same question from several agents or runs is shown as one, with everyone who asked, and one answer settles it for all of them. The person can take one out and answer it separately. Plumbline combines questions only when their options and what they affect are alike, and shows why it did. A combined question lists what each asker will do. Approvals under FAC-9 can be shown together, but each action is listed and agreed to by itself. Several questions about what tickets mean (FAC-8) are one line that opens one page, where each has its own options and room for an answer in the person's own words.
  - After several like answers, Plumbline offers a standing answer. It states the kind of action, the places, the largest size or cost it covers, and until when. Plumbline compares these with what will actually be done, taken from the record and not from the asker's words, and holds the run to them. A question that cannot be compared this way goes to a person.
  - Where a run relies on several standing answers, each action must fit within one of them as a whole. Their limits never add up or mix. The largest size or cost is for everything that one run, with its helpers and the runs it started, does under that answer, however many questions it asks.
  - When a standing answer ends or is replaced, it no longer covers what has not been done yet, even for a run it already let go on. That run asks again before its next such action, and a person answers unless another standing answer covers it. What was already done stays, and an action in progress finishes.
  - A standing answer is a rule (FAC-28). Only a person can set one, and only for questions they may answer themselves. It ends when they no longer may. Each use is recorded and shown in NAV-13, and a question that a person asks again after one goes to a person (LIFE-6).
  - A standing answer never gives an approval under FAC-9, accepts untrusted content, or stands in where a person's own confirmation is needed.
  - A question to a team is taken by one person, and the others see that. One that nobody takes moves on after a set time to someone else who may answer it, never to an agent.
  - When a person leaves the organization, an open question that only they were asked goes to whoever now answers for the agent that asked. If that one may not answer it, or a person asked, it goes to someone who manages the place. It says why it came. While nobody answers for the agent, its question waits.
  - An agent says what it already looked up before it asks. A question whose answer is in what the agent could read is shown with that answer.
  - A person can hand one question, or all of theirs for a period, to another person who may answer them. The asker sees who has it now.
  - Whoever answers all of someone's questions for a period also decides what that person's agents need, and is told so when chosen: more money for a task (FAC-16), what an agent that gets nowhere should do (FAC-37), and access (FAC-8). They can do so only where they have the access it takes themselves. Only a person can be chosen for this, and no run or agent does it for them. Their own access token can be used, as the sponsor's can, except where access needs a person (FAC-8). They cannot change those agents in any other way or become their sponsor, and it ends with the period.
  - In the same way they decide whether access tokens of those agents work longer or may end (ACC-6), about flags (FAC-30), and what agents that get in each other's way should do (FAC-37). Each of these takes their own sign-in, and the last two also take read access to where it happened, if it happened in one place. Where policy keeps a flag from the sponsor, it keeps it from them too. They cannot create tokens for those agents, pause them, or decide about the person's own tokens.
  - This holds for agents that the person alone answers for, since a team has others. Tickets that the person gave out and an agent left (FAC-4) and costs that jump still wait for the person. Keys of connected services are for those who manage the connection (FAC-19), and are not handed on.
  - What an agent needs and nobody decided for a day is also asked of those who manage the organization and have the access it takes. It says who was asked first.
  - Whoever was away sees what others decided for them, and who did (NAV-13).
  - For each agent and workflow, its sponsor or owner can see how many questions it asked, how long they waited, and how often the answer was the one it had recommended.
- **NAV-15 Whose wish this is.** From any piece of agent work, one view shows whose request it serves (G17): the person's own words, or the workflow and its owner, then each agent that passed it on and how the request changed on the way.
  - Work whose chain ends in a goal or request that was closed or changed is listed, so that it can be stopped or redirected (PLAN-16). If a person rewrote a ticket while an agent works on it, and the agent was told (FAC-7), the list says so and nobody is asked about it. If an agent or a program rewrote it, a person is asked. If it took away what a person had asked for, TKT-1 applies as well.
  - Where the viewer may not read a step, the view says so and still names who is accountable, unless that is itself private.
  - Agent work that leads to no request, ticket, or goal is marked wherever it is listed, and is among what Now and NAV-13 point out. G17 rules this out for runs, except those whose chain ends at an outside agent, which are marked in the same way. Outside agents can also do such work themselves.
  - An agent's open pull request that nobody may want any more says why: its ticket was cancelled or finished without it, it builds on one that was closed without merging, someone else's change merged for the same ticket, or nobody asked for it and nothing has happened in it for two weeks.
    - If an agent or a program cancelled the ticket, it says so, because only a person gives work up for good.
    - Whoever answers for the agent finds these in the inbox as something to decide, and not among what to review or merge. From three on they are one line. They close each, keep it, or, if what it was built on was closed, have it go into the branch that one was meant for. Only a person can say that it stays.
    - Those whose every ticket was cancelled by a person, and that nothing open builds on, can be closed in one step. None is closed by itself.
    - A reviewer who was asked by name still has it, with the reason, and it calls for a close look (PR-5).
    - If every ticket of such a pull request is cancelled, it leaves the merge queue, and merging by itself is turned off. From then on no agent and no policy can have it merge until a person says that they want it. Branches without a pull request are not covered.
- **NAV-16 Save and remind.** A person can save any object or message for later, with a note, and ask to be reminded of it at a time or when something happens to it, such as a pull request merging. Reminders arrive in the inbox. A saved item that is gone or no longer readable says so and shows nothing of it.
- **NAV-17 Alerts on a phone.** The web app can alert a person on a phone or computer while it is closed, for what they chose in NAV-4. Decisions with few options can be answered from the alert where the device allows it, except approvals under FAC-9 and anything that needs the person's own confirmation (ACC-11), which open the app.
  - Setting it up takes a few taps and ends with a test alert. Where a device does not allow alerts, the settings say so and offer email instead.
  - An alert shows the kind of thing and who it is from. It shows private content only if the person turns that on.

### 7.14 Administration, import, and export (ADM)

- **ADM-1 Settings.** Settings are grouped by organization, team, repository, and person, can be searched, and show where an inherited value comes from.
- **ADM-2 Organization policy.** Administrators can set policy that repositories and teams must follow or may tighten, including for merging, evidence, agents, network access, and visibility.
- **ADM-3 Usage and cost.** One page shows compute, storage, and model spending by team, repository, workflow, agent, and person, with budgets and alerts. Where a budget is used up, it shows what waits for it and lets those who may decide what goes on (FAC-16).
- **ADM-4 Import.** Import repositories with issues, pull requests, reviews, and releases from GitHub and GitLab. Import tickets, projects, and cycles from Linear and Jira. Import channels, messages, and files from a Slack export. Import tickets from Beads. Authors, dates, and links are kept, and people are matched to members.
- **ADM-5 Convert pipelines.** Pipelines from GitHub Actions and CircleCI are converted to workflows. Parts that cannot be converted are listed with a reason and a suggestion.
- **ADM-6 Safe import.** Imports show a preview, can be repeated to pick up changes without duplicates, resume after interruption, and end with a report of what was not imported.
- **ADM-7 Side by side.** During a move, a GitHub repository, and tickets in Linear or Jira, can be kept in step in both directions. Conflicts are shown. While the outside service decides a branch's contents, CODE-15 applies to it.
- **ADM-8 Export.** An organization can export all its data in documented, open formats, and a repository can be cloned with its tickets. A person can export their own data.
- **ADM-9 Self-hosting.** The complete product can be installed on an organization's own infrastructure from public instructions, works without contacting an outside service apart from those the organization connects, and has the same features as any hosted version.
- **ADM-10 Operation.** Operators can see the health of each part, back up and restore, and upgrade without losing data or interrupting running work beyond a stated short period.
- **ADM-11 Several organizations.** One installation can serve many organizations kept fully apart.
- **ADM-12 Status.** Users can see whether the service is healthy, and any part that is unavailable says so in place.
- **ADM-13 Abuse.** On public repositories, forms, and shared channels, managers can block someone, hide or remove content, lock a conversation, and limit who can take part for a period. Anyone can report content. Rate limits apply to everyone, and hold back outsiders before members.
- **ADM-14 Legal hold.** An owner who is a person can have the content of named people or places kept despite retention settings and deletion, with a reason and a record.
  - To everyone else, something deleted still looks deleted. A hold gives nobody new access. Reading what it kept takes the recorded export in ACC-13.
  - Holds are listed for owners with who set them, when, and why, and are put to them for confirmation at set times.

### 7.15 Qualities of the whole product (QUAL)

- **QUAL-1 Responsive.** On an installation of the reference size given in QUAL-2, for 95 of 100 uses: a page is usable within 1 second, an action shows its effect within 100 milliseconds, a message reaches others within 1 second, a search returns within 1 second, and an event starts its workflow within 5 seconds when capacity is free.
- **QUAL-2 Reference size.** An organization with 1,000 people, 5,000 agents, 2,000 repositories, one repository of 10 GB with 200,000 files, 1 million tickets, 50 million messages, and 500 runs at once. Published measurements show QUAL-1 at this size.
- **QUAL-3 Many agents.** With 1,000 agents asking for work at once, each claim is answered within 1 second and G3 holds.
- **QUAL-4 Partial failure.** If one part is unavailable, the others keep working. A failure in chat, agents, or search never prevents pushing code, or merging a change whose policy does not depend on the failed part.
- **QUAL-5 Durable.** Data shown as saved survives the loss of any one machine when the product is installed in its recommended form.
- **QUAL-6 Accessible.** The interface meets WCAG 2.2 AA, works fully by keyboard and with a screen reader, and respects reduced motion settings.
- **QUAL-7 Devices.** The web app works in current versions of the main browsers. On a phone, a person can read and reply, triage, review evidence, answer decisions, and control runs without loss of function.
- **QUAL-8 Appearance.** Light and dark themes, consistent spacing and type, and designed states for empty, loading, error, offline, and no-access on every view.
- **QUAL-9 Time and language.** Times show in the viewer's time zone. All text supports any script and right-to-left writing. The interface is in English and built so that other languages can be added.
- **QUAL-10 Working together.** Two people or agents editing one object never silently overwrite each other.
- **QUAL-11 Undo.** Destructive actions can be undone for a stated time, or say before confirming that they cannot.
- **QUAL-12 Plain words.** The interface uses the terms in section 4 consistently. Messages say what happened, why, and what to do next.
- **QUAL-13 Documentation.** Every area has a guide and a reference, available inside the product and to agents. Examples in the documentation are checked against the current version.
- **QUAL-14 Privacy.** Plumbline does not use an organization's content to train models and sends it to a model provider only for a feature the organization turned on. Each provider and what it receives is listed.
- **QUAL-15 People can follow a fleet.** A recorded day of work by at least 300 agents is kept as a test, with trouble planted in it: a run that cheats, a rule an agent invented, two agents undoing each other's work, a change that weakens its own check, and work that nobody asked for, done by an outside agent.
  - At least five people who were not there try it. Each finds all of it within ten minutes, using only the main screens, and says correctly what was achieved and what is stuck.
  - The same day shows whether FAC-30 and FAC-37 catch what they say they watch for. What they miss, and what they flag wrongly, is published with the version.
  - The day is changed from time to time, so that the product is not fitted to it.

### 7.16 Lifecycles (LIFE)

These tables are complete: a move that is not listed is refused. "System" means Plumbline acting on an event. Access levels are those in ACC-13.

- **LIFE-1 Pull request.**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Draft or open | Created | Author |
  | Draft | Open | Marked ready | Author, write |
  | Open | Draft | Marked not ready | Author, write |
  | Open | Queued | Added to the queue when nothing in PR-4 is outstanding, or by auto-merge | Write, system |
  | Queued | Open | Entry removed (LIFE-2) | System |
  | Queued | Merged | Entry merged | System |
  | Open | Merged | Merged directly, where the branch does not require the queue, with the same test of policy and exact contents | Write, system |
  | Draft, open, queued | Closed | Closed. A queued entry is removed first | Author, write |
  | Closed | Draft or open | Reopened while the branch exists | Author, write |

  Merged is final.
- **LIFE-2 Queue entry.**

  | From | To | What moves it |
  |---|---|---|
  | (new) | Waiting | Pull request queued |
  | Waiting | Testing | A place is free |
  | Testing | Waiting | Something ahead of it changed, so its result no longer applies, or its group failed and is being split |
  | Testing | Passed | All required checks passed on its combined version |
  | Passed | Waiting | Something ahead of it changed |
  | Testing, passed | Waiting | Policy now requires a check that has not run on its combined version |
  | Passed | Merged | Everything ahead has merged, the queue is not paused or frozen, and policy is confirmed (MQ-7) |
  | Waiting, testing, passed | Removed | Required check failed or timed out, policy no longer met, MQ-14, or removed by its author or someone with write access |

  Merged and removed are final. Queuing the pull request again makes a new entry.
- **LIFE-3 Ticket.**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Triage, backlog, or not started | Created. Tickets from outside the team start in triage | Anyone allowed to create |
  | Triage | Backlog or not started | Accepted | Write |
  | Backlog | Not started, and back | Planned or unplanned | Write |
  | Not started | In progress | Claimed, or an agent that was given it begins (TKT-12). Either starts a lease | Write, system |
  | In progress, in review | Not started | Lease expired or released. Open pull requests stay attached | System, holder |
  | In progress, in review | In progress | Taken over, which ends one lease and starts another | Manage |
  | Triage, backlog, not started | In review | A pull request that closes it is opened for review by someone with write access, who becomes the holder. One from an outsider is linked but moves nothing | Write, system |
  | In progress | In review | The holder opens a linked pull request for review, or hands back one that is already open | Holder, system |
  | In progress | In review | The agent that was given it says that all is done, and no pull request closes it (TKT-24) | System |
  | In review, on an agent's word | Not started, or in progress | Given again or taken by someone who looked at it, which ends the agent's lease. In progress also if the same agent goes on with it | Write, system |
  | In review, on an agent's word | Done | Finished by someone who looked at it, TKT-3 is met, and everything it waits on has finished | Write |
  | In review | In progress | No linked pull request is open for review, and PLAN-10 is not met because of something the holder can supply, such as missing support, a draft, or work whose pull request was closed unmerged. The holder keeps the lease and its clock restarts | System |
  | Any unfinished | Done | PLAN-10 is met. Any lease ends | System |
  | In progress | Done | Finished without a pull request, TKT-3 is met, and everything it waits on has finished | Holder |
  | Any unfinished | Cancelled or duplicate | Closed with a reason. Any lease ends | Holder, manage, or write if unheld |
  | Done, cancelled, duplicate | Not started | Reopened, or its change was reverted | Write, system |

  Ready is not a status. It is worked out from G4. Any status can also be set by hand by someone with manage access. Setting done while TKT-3 or a wait is unmet needs a reason, as in PLAN-10.
- **LIFE-4 Run.**

  | From | To | What moves it |
  |---|---|---|
  | (new) | Queued | Event matched, or started by hand |
  | Queued | Running | Capacity is free and WF-11 allows it |
  | Running | Waiting, and back | Every remaining step is waiting on a decision, time, or event |
  | Queued, running, waiting | Paused | Paused by a person, alone or with other work (FAC-34), a budget limit or a limit on an agent's task (FAC-16), a model that does not answer (FAC-2), the emergency stop (FAC-17), the loss of its sponsor or owner (ACC-5), or a pause, stop, or removal of an agent that still counts for its workflow (CODE-18) |
  | Paused | Queued | Resumed, with every cause of the pause gone |
  | Cancelling | Paused | Emergency stop |
  | Queued or paused, with a step started | Cancelling | Stopped by a person, a newer run, or the limit in WF-11, or it was cancelling before the pause. Not during an emergency stop |
  | Paused | Cancelled | Cancelled by a person during an emergency stop, with no cleanup |
  | Running | Succeeded or failed | All steps ended |
  | Queued or paused, with no step started | Cancelled | Stopped by a person, a newer run, or the limit in WF-11. There is nothing to clean up |
  | Running, waiting | Cancelling | Stopped by a person or a newer run (WF-11) |
  | Cancelling | Cancelled | Cleanup ended or reached its time limit |

  A cause that ends by itself also ends when other causes hold the run at that moment, so nothing stays paused for a cause that is over.

  Succeeded, failed, and cancelled are final.
- **LIFE-5 Step.**

  | From | To | What moves it |
  |---|---|---|
  | Pending | Running | Steps it depends on ended as required |
  | Pending | Skipped | Its condition is false, or something it needs did not succeed |
  | Running | Waiting, and back | It asked for a decision or is waiting on time or an event |
  | Running | Succeeded or failed | It ended, or reached its time limit |
  | Running | Pending | It was interrupted by a pause or a restart of Plumbline, and is safe to repeat. Not while its machine holds still for the pause (FAC-7) |
  | Running | Unknown | An outside call was interrupted, including by a pause or cancellation, and its result cannot be learned |
  | Failed | Pending | A retry is allowed and remains |
  | Unknown | Pending | A retry is allowed by the author (WF-12) |
  | Unknown | Succeeded or failed | A person records what happened |
  | Pending, running, waiting | Cancelled | Its run was cancelled. Cleanup steps are left out, and still run |

  A run with an unknown step waits for a person, unless the author chose to treat unknown as failed. A cancelled run does not wait, and lists its unknown steps.
- **LIFE-6 Decision.**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Open | Asked | Anyone in the conversation, or a run |
  | Open | Answered | An option was chosen | Those named, or as in ACC-13. A person where policy requires one |
  | Open | Answered | A standing answer applies (NAV-14) | System |
  | Open | Expired | The deadline passed, and the stated default applies (FAC-8) | System |
  | Open | Withdrawn | No longer needed, or the run that asked has ended | Asker, system |

  All but open are final. Only the first answer counts, and later ones are told so. Changing one's mind makes a new decision linked to the old one, with the new answer, by someone who could have answered the first. An approval, or an answer from which a workflow went on, cannot be changed this way. Starting context (TKT-15) has only the one that holds now. No standing answer applies to one that a person asks again.
- **LIFE-7 Deployment.**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Waiting | Started | Workflow |
  | Waiting | Awaiting approval, or in progress if none is needed | The target is free | System |
  | Awaiting approval | In progress or rejected | Approved or refused | As the target's policy says |
  | Awaiting approval | Waiting | An urgent deployment takes its place | Manage |
  | In progress | Paused, and back | Paused or resumed, by hand or by a health check | Manage, system |
  | In progress | Live | Fully rolled out and healthy | System |
  | In progress, paused, live | Rolling back | Health check failed, or asked for | Manage, system |
  | Rolling back | Rolled back or failed | The earlier version is running, or could not be restored | System |
  | In progress, paused | Failed | It could not finish and there is nothing to return to | System |
  | Replaced | Live | The deployment after it was rolled back to it | System |
  | Live | Replaced | A later deployment became live | System |
  | Waiting, awaiting approval | Withdrawn | A newer deployment took its place, or it was cancelled | Manage, system |

  Each target has at most one deployment awaiting approval, in progress, paused, or rolling back. Others stay in waiting.

- **LIFE-8 Agent.**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Waiting | Added where CODE-18 asks for a person's acceptance | Anyone who may propose the change |
  | (new) | Active | Added within what whoever adds it may do | Manage |
  | Waiting | Active | Accepted | Person with manage |
  | Waiting | Retired | Refused, or taken back | Person with manage, whoever added it |
  | Active | Paused | Paused by hand, out of budget, its sponsor left (ACC-5), or an agent that still counts for it was paused, stopped, or retired for a cause of its own (CODE-18) | Sponsor, manage, system |
  | Paused | Paused | Another cause was added, or one of several ended | The same |
  | Paused | Active | The last cause ended, by resuming, by taking over, or by itself | Sponsor, manage, system |
  | Active, paused | Retired | Retired, or it was a personal agent and its person left (FAC-31) | Person: sponsor or manage. System for a personal agent |

  Every cause of a pause is recorded and shown, also when the agent is already paused, and the agent resumes only when none is left. A cause set by a person ends only when a person ends it. A cause set by the system ends by itself when it no longer holds, such as when a budget renews. An agent that lost freedom under FAC-35 gets it back only from a person.

  Retired is final. During an emergency stop, retiring waits until the stop is lifted, or a person cancels the runs without cleanup (FAC-17). Otherwise its runs are cancelled with cleanup, its leases and credentials end, and its name is not used again. While an agent is paused its runs are paused. The emergency stop pauses runs (LIFE-4) and leaves the agent as it is.
- **LIFE-9 Rule (FAC-28).**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Proposed | Proposed, as a new rule, a change to one, or the removal of one | Read |
  | (new) | In force | Set directly | Person who may set it |
  | Proposed | In force | Agreed to, as exactly the text that was shown | Person who may set it |
  | Proposed | Carried out | A proposal to remove a rule was agreed to, and that rule ended | Person who may set it |
  | Proposed | Declined | Refused, with a reason | Person who may set it |
  | Proposed | Dropped | Taken back, or the rule it would change or remove has changed or ended since | Whoever proposed it, system |
  | In force | Replaced | A changed version of it came into force | System |
  | In force | Ended | Removed, its end date came, or it is a standing answer whose author may no longer answer | Person who may set it, system |

  Carried out, declined, dropped, replaced, and ended are final. Bringing back an earlier version sets it again as a new one.
- **LIFE-10 Flag (FAC-30).**

  | From | To | What moves it | Who |
  |---|---|---|---|
  | (new) | Open | Something watched for was recorded | System |
  | Open | Harmless | Closed with a reason | Person: a sponsor of an agent involved or whoever answers for them (NAV-14), unless policy says otherwise, or manage |
  | Open | Problem | Closed with a reason | The same |
  | Harmless | Problem, and back | Judged again, with a reason | The same |
  | Problem | Repaired | A version later than every one judged a problem under this flag was accepted, or the change was reverted | The same |
  | Repaired | Repaired | A further version was accepted | The same |
  | Repaired | Problem | The repair turned out not to be one, with a reason | The same |

  Where policy holds results, they are held while any flag on them is open or a problem, and released only when no flag holds them. Judging a problem names the latest version it covers, and covers every earlier one too. Repaired releases only versions that were accepted. A version judged a problem stays held unless a person later judges that flag harmless, whatever other flags say. A flag that goes back to problem holds again what has not left yet, and lists what has. If the same work does something watched for again after its flag was closed, a new flag is opened and linked to it.

## 8. Outside the product

These were considered and left out, so that their absence is a choice and not a gap:

- a package or container registry, because existing registries work with any Git host and replacing them would not improve how changes are judged. Build files are covered by CI-10 and CODE-12
- hosting of public websites
- a full code editor in the browser, beyond the editing in CODE-6, since people can connect their own (CI-20)
- voice and video calls, because they produce nothing that links to the work unless transcribed, and teams already have a tool for them
- native phone and desktop apps, since the web app covers phones (QUAL-7) and can alert people on them (NAV-17)
- a marketplace that sells third-party extensions
- charging customers for use of a hosted service
- training or hosting models
- a hosting platform for the software that teams deploy
- a monitoring product, since alerts come from connected services.

## 9. When the product is complete

The product is complete when all of these are true on the main branch:

1. **Every requirement in section 7 is met.**
   - Before a requirement is built, its claims are written in observable terms in a catalog of properties kept with the code.
   - It is met when every one of those claims is supported, as defined in EV-4, on the main branch, with the match accepted under EV-26.
   - Anything visible on screen has a recording made by a script.
   - Any rule about permissions, ordering, money, simultaneous actions, or data loss is supported at "tested" or higher, using generated or simulated cases and not only chosen ones.
   - "Reviewed" and "asserted" alone never complete a requirement. Neither does a placeholder, sample data, or an interface that does nothing.
2. **Every guarantee in section 6** is supported at the "proved" or "checked within limits" level for the rule itself, with further evidence that the shipped code follows that rule.
3. **Every journey in section 5** has a recording of the real product, made by a script that can be run again, and performed both on screen and, where it applies, through MCP.
4. **The parity page (MCP-2)** shows no gaps.
5. **Failure is covered.** Guarantees are tested under interruption, lost connections, delays, repeated delivery, and simultaneous actions.
6. **A stranger can use it.** Someone following only the public instructions can install the product and complete J1.
7. **Plumbline can carry its own development.** Its repository, tickets, and workflows can be imported into it, and a real change to Plumbline can go through J1 there.
8. **People can follow it.** The test day in QUAL-15 passes with people who have not seen it before, and J11 is recorded on it.

Evidence for the product follows the same rules the product applies to its users: its strength is stated honestly, it is tied to an exact version, and weakening it is visible.

## 10. Changing this document

This document will change as the product is built. Changes go through a pull request that says what was learned.

- Identifiers are never reused or renumbered. New requirements take the next number in their area.
- A removed requirement stays in place, marked as withdrawn, with the reason.
- A requirement may not be weakened only because it is hard to meet. The pull request must say what users lose.
- If the built product and this document disagree, one of them is wrong, and the difference is resolved before the work is called finished.
