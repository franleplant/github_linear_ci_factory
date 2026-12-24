# Architecture

[PRODUCT.md](PRODUCT.md) says what Plumbline does. This says how it is built so that as much of it as possible can be proved, and [docs/PROOF.md](docs/PROOF.md) says how it is proved. [docs/BUILD.md](docs/BUILD.md) splits the work.

## The idea

**An organization is one ordered log, changed by one deterministic program.** A command runs alone against the state at log position *n*, and either commits its events, its changes, and its repeat key together as position *n + 1*, or leaves no trace.

So the guarantees in PRODUCT.md are invariants of a sequential machine:

```text
step(state, now, actor, command) -> refused, or (new state, events)
```

There are no locks, no partial writes, and no races for a proof about a rule to consider. What is left for concurrency is only what crosses commits: work outside the log, lost replies, and time. That part is small and always done the same way.

What this costs: one organization's changes are not parallel. Reads are. Commands that arrive together share one commit to make up for it. What is slow and changes no state, such as keeping a piece of a log, is done before the command waits for its turn (`Command::prepare`), and a command never waits for a database connection behind those who only read.

## Parts

```text
 browser     MCP client     command line     git client        runner
    \            |               |              |                |
     +-----------+-------+-------+              |                |
                         |                      |                |
                   crates/server           git endpoint     takes work, returns results
                         |                      |                |
                  +------+----------------------+----------------+------+
                  | crates/kernel   one log, access, repeat keys, outbox|
                  +------+-----------------------------------------------+
                         |                      ^
      areas: access, tickets, code, pulls,      |  pure rules
      evidence, queue, workflows, agents,   crates/rules
      chat, inbox, find, admin                  ^
                         |                      |  proved, checked, compared
                  crates/store-pg             spec/
                         |
               Postgres      file store (git objects, artifacts, recordings)
```

| Part | What it is | May depend on |
|---|---|---|
| `crates/rules` | The decisions behind guarantees, as total functions with no input, output, or other crates. | nothing |
| `crates/kernel` | The log, access checks, repeat keys, versions, previews, reactions, followers, outbox, operation registry. | rules |
| `crates/identity` | Checking passkeys, passwords, codes, and what identity providers say. Pure functions. | nothing |
| `crates/<area>` | Records, events, and operations of one area. | kernel, rules |
| `crates/objects` | Git's objects, packs, history, comparison, and authorship, as functions. | nothing |
| `crates/signatures` | Reads and makes commit signatures with SSH and GPG keys. | nothing |
| `crates/secrets` | Recognises credentials by their form. | kernel |
| `crates/packages` | Reads lock files, compares versions, and says which advisories are about which. | nothing |
| `crates/security` | Private reports of vulnerabilities, and who can see them and the private copies in which they are fixed. | kernel, code, packages |
| `crates/symbols` | Finds what a file defines, what it asks for from elsewhere, and where a name is used, in seven languages. | nothing |
| `crates/outline` | Tells the parts of a repository, what each uses of the others, and what they say about themselves. | `symbols` |
| `crates/search` | The index for code search, and its query language. | objects |
| `crates/githost` | Serves Git clients. Runs the `git` program. | code, files |
| `crates/tla` | Reads the TLA+ models and says which steps they allow. Knows only the part of TLA+ that they use. | nothing |
| `crates/conformance` | Holds the log of a running server against the TLA+ models of tickets and merge queues. | kernel, tla |
| `crates/app` | The list of areas, and the reactions and followers that connect them. | areas |
| `crates/store-pg` | Postgres behind the kernel's `Store` trait. | kernel |
| `crates/server` | HTTP, MCP, live updates. Generated from the registry. | app, store-pg |
| `crates/sim` | Simulated failures and time, and the models areas are compared with. | app |
| `web` | React and TypeScript. Its client is generated from the registry. | nothing in `crates` |
| `spec` | Lean and TLA+ models and proofs. | nothing |

**Areas do not depend on each other.** When a merge finishes a ticket, `crates/app` connects the two with a reaction: a function that runs inside the same commit. "Merged" and "done" therefore cannot disagree, even after a crash. An area that needs to read another's records does it through a small trait that `crates/app` fills in.

**A push or a merge never waits for what it can do without (QUAL-4).** A reaction that fails makes the command fail, so it is only for what has to be true together with it: a ticket and its pull request, the access somebody lost, a check that a merge depends on. Everything else that follows, such as telling people or other services, is a follower: `Registry::follower` says which events concern it, and it hears them after the commit, in the order of the log, once each, in commits of its own. If it fails at an event, that event is kept and tried again every minute, together with all that follows about the same object, and the rest goes on. Administrators see what is held up beside the audit log. A test breaks every follower there is and then pushes and merges.

## Rules the structure enforces

1. **Access cannot be forgotten.** Areas have no way to reach storage except `View` and `Tx`, and both check the actor's level on every record. Something the actor cannot see looks the same as something that does not exist. `as_system` is the only way round, takes a written reason, and is for consequences the actor did not choose.
   Ask `tx.allow(Action::…, &place)` for anything in the table of ACC-13: it also knows what needs a person, what being public opens, and who to ask in a refusal. An outsider who may comment on a public thing still cannot save a record, so save it in `as_system` after `allow`.
2. **Everything has one place.** Each record belongs to an organization, team, repository, channel, or member, and access is set only there. A place that nobody described is sealed.
3. **Authority only narrows.** An actor carries every limit it passed through: token, workflow, run, sponsor, and who asked. The result is the least of them, looked up at each command (G9, ACC-12).
4. **Every action and view is a registered operation.** The API, MCP tools, web client, and command line come from the registry. The web app has no other way to talk to the server: one file does it, the page may contact no other server, and `server::http::doors` lists every other route with what an agent uses in its place. So parity (G15) holds by construction, and a test sends random requests for every operation over every route and compares answers and history.
   Content keeps where it came from: store the `Origin` that `tx.origin` gives beside it, and list it in `Record::origins`. The kernel marks a run that reads it while it is untrusted, before the run is given it, and everything that run writes is then untrusted (ACC-14). Only `mark_untrusted`, for code a run executes and pages it reads, is left to the area.
5. **Time and randomness are inputs.** `tx.now()` and `tx.new_id()` are the only sources, and lints refuse the others in product crates. Any run can be repeated exactly from its seed.
6. **Work outside the log goes through the outbox** (below).
7. **The log holds no text people wrote and no secrets**, only references. Deleting a message then does not rewrite history.
8. **Expiry is computed, not swept.** A lease that ran out counts as over at that moment, whether or not anything noticed. A timer only announces it.

## People and organizations

A person can be in several organizations, and an organization's log knows only its own members. So people's accounts are in a log of their own, `accounts`: addresses, passkeys, devices, and a list of where they belong. An operation with `PERSONAL` is about the account of whoever asks and runs there. Every other operation runs in an organization, and neither kind can run in the wrong log.

- **What someone may do is always read in the organization.** The list of where they belong is a copy for switching between organizations. If it is behind, nothing opens that should not.
- **What concerns both goes through the outbox.** Creating or joining an organization, and deleting an account, is asked for in one log and carried to the other by a worker. Carrying it twice changes nothing more.
- **`in_person`** is true only for a signed-in device whose person used their passkey, or password and code, in the last ten minutes. A token never has it, whatever it can do.
- **An identity provider is believed only about its own organization.** It never opens an account by naming an email address, and a device it alone signed in opens nothing else.
- Showing who one is, under `/auth/`, is the only thing the web app does that is not an operation. The steps and what may follow them are decided in `access::account::ways`, so a server cannot skip one.

## Work outside the log

Running a container, calling a model, sending an email, and fetching a mirror cannot be part of a commit. They follow one protocol, in `kernel::outbox`:

1. A command records the wish, in the same commit as its other changes.
2. A worker takes it for a limited time.
3. The worker does it, passing the wish's identifier to services that recognise repeats.
4. The worker returns the result, which is accepted once. A second result is ignored.

If a worker dies, its hold ends and another starts. So the work happens at least once and its effect inside Plumbline exactly once (G11). An outside call that is not safe to repeat is marked so, and after an unclear failure becomes "unknown" and not a retry (WF-12).

A timer is a wish with nothing to do outside: `tx.at` sets it and `Registry::timer` says what happens then. Every server rings timers and runs the registered workers for every organization, so work goes on after a restart without anyone asking.

Large bytes go to the file store first, under the hash of their contents, and the commit then refers to them. A crash in between leaves an unused file, never a missing one.

An operation may use the file store directly, through `view.service::<Files>()`, because something named by its hash is the same whenever it is read. `kernel::service` says what else may be a service. `crates/files` gives a file its place, and so its readers: upload it, then call `files::place` in the command that uses it.

## Pages that stay current

All changes of an organization are made one after the other, so a slow command holds up everyone, and none may go through all teams, places, or tickets one by one. Whoever comes first does the work of those who wait, many in one commit. Reading never waits for this: it looks at the last finished state, and the server keeps some of its workers for it (`CHANGES` in `crates/server/src/http.rs`). What nobody waits for, and may be lost when a server stops, goes through `Engine::leave`.

A page never asks whether something changed. While the server works out an answer, the kernel notes which keys it read and which stretches it looked through (`kernel::watch`). After a commit, a server knows which keys were written, so it knows which answers of its open pages can have changed. It works those out again, once for all pages of the same person that ask the same, and sends each page only the answers that are different.

What the server does by itself, such as ringing timers and running workers, uses the same notes (`Engine::watching`). A part that found nothing to do looks again only when something it read was written, or after a second, because time and outside services are not in the notes.

This rests on one rule: an answer depends on nothing but the state of its organization. So a query reads everything through `View`, and does not decide by what time it is where a page has to notice. `useRead` does the rest in the web app. The same goes for what a page asks with `call` while it puts several answers together: when one of them is another one, the page asks for all of them again. A question the server no longer remembers, or that is now refused, is asked again by the page itself, and so are all of them after the connection was gone. A server keeps at most 100 questions for a page and sends answers of up to 256 KB. A longer one is only announced, and the page asks for it.

## Storage

Postgres holds two tables: key and value pairs, and the log. The meaning of keys belongs to the kernel, which also keeps every index in step with its record.

`transact` locks the organization's row before reading. Any server can serve any organization, no server is a leader, and a server that dies loses its lock with its connection. After a commit every server is told which organization to look at again (`Store::listen`), so waiting for a change needs no asking. On each server one reader for each organization passes on what happened to everyone who follows, and decides for each what they can see. The notice is only a hint and can be lost, so whoever waits also looks now and then. Durability and replicas are Postgres's own (QUAL-5).

Each server remembers what it read, so that a command seldom has to ask. Every commit moves the organization's state on by one version and notes which keys it changed. A server that is behind drops exactly those before it answers, or everything if it is too far behind (`store_pg::known`). A command reads its version from the row it has just locked, so nobody can commit between what it remembers and what it decides, and its own changes are remembered only once Postgres has confirmed them. After a connection broke it drops everything, because another machine may have taken over.

A backup is made while servers work: the database at one moment, and the files it refers to. Restoring checks every history from its first entry (ADM-10). Servers of different releases never work at the same time, because an older one would drop what a newer one added to a record. A new one waits until the old ones have stopped.

**What is stored stays readable.** `crates/sim/stored` keeps one record of each form as each release wrote it. In tests, the first record that is stored of a type makes the kernel read all the old ones of that type (`crates/kernel/src/stored.rs`), so an area lists nothing. A test fails, and says what to do, if one cannot be read, has another key, or is missing from an index. A new field gets `#[serde(default)]`. A new index gets `Registry::put_again`, with which servers enter the older records a few at a time while work goes on, all of them or those in an older index. An index that is made differently gets a new name. `scripts/keep_stored.py` adds the forms of a release before it goes out.

A server that is told to stop takes nothing new and finishes what was begun. Everything that works by itself in the background says after each round how it went, and `GET /health` answers with that: 503 only if the server itself cannot work, because one part that fails must not take away the rest (QUAL-4).

The file store is a directory or any S3-compatible service. With the latter, each server keeps the blocks it read lately on its own disk, because reading code asks for many small pieces. Search indexes, usage reports, and similar are built from the log by followers and can be rebuilt from it at any time.

## How each area fits

These are the decisions other parts rely on. Details belong to whoever builds the area.

**Accounts.** People, sign-in, and which organizations they belong to live in a realm of their own, `accounts`, with the same kernel. Passkeys through WebAuthn, single sign-on through OIDC and SAML, provisioning through SCIM. `actor.in_person` is set only by a person confirming with their own sign-in (ACC-11). `actor.untrusted` follows a run that executed or read untrusted content, and marks everything it produces (ACC-14).

**Code.** Branches and tags are records in the log, not files, so moving a branch is a command like any other. `code::gate::move_ref` is the only way one moves, whether by a push, an edit on screen, a direct merge, or the queue, and `rules::branch` decides. Objects are in packs in the file store, named by their hash and listed in the log. `crates/objects` reads them without side effects, so an operation can browse, compare, and blame, and stays repeatable. `crates/githost` serves unmodified Git clients. The `git` program works on a copy of the repository that each server keeps for itself and can lose at any time: it only follows the log. What is pushed is checked and packed again before it is kept, so a repository never contains an object that refers to something missing. Code search has an index that a worker keeps beside the log. It only says where to look: what is shown is read from the commit, after the access check, and losing it loses nothing. A mirror runs `git` against an address on this machine, and the server passes its requests on to the one host the mirror is for, so no password reaches a file or a command line. Published advisories are fetched whole and compared here, so nobody outside learns which packages are used.

Files that decide how changes are judged are read from the branch being changed: `.forge/owners` or `CODEOWNERS`, `.forge/critical`, and `.forge/workflows/`. The folder's name carries no product name on purpose.

**MCP, API, and command line.** Every operation in the registry is an MCP tool, an HTTP request, and a command, with nothing written for it by hand. Every other route is on one list, `doors()` in `crates/server`, with what an agent uses in its place. A client that follows a view is told when an event touches something the view read, and catches up from a position in the log. An operation that takes longer than a request starts a `work::Work`, answers with it, and does a part at a time from a timer.

**Connected programs.** `crates/connect` keeps which programs a person let act for them, and `crates/server/src/oauth.rs` speaks OAuth 2.1 for them. The page makes the code itself and tells the server only its hash, so no secret passes through an operation or the log. A connection is a client with the limits its person chose, so everything that narrows a token narrows it too (G9). `rules::refresh` decides when a refresh token was copied.

**Outgoing web requests.** `crates/outgoing` is a follower that makes one delivery for each address of each event, so none is forgotten and no command waits for it. It is sent from the outbox, with the authority of whoever set the address up, checked again when it is sent. The signing key of each address is derived from a key that the file store keeps for the server.

**Merge queue.** The queue builds the exact commit that would land, tests it, and moves the branch to that commit and no other. The one function in `rules` that allows a protected branch to move takes the commit, the policy, and the passed checks for that commit. "Branch moved" and "pull request merged" are one commit in the log, so G1 and G2 are invariants of a single step. The fix of a vulnerability is made in a private copy of a repository (`code::fix`), which follows the original's branches and has its rules and a queue of its own. An entry in the original's queue stands for that queue and gives it its turn, so the one gate still sees every move, and a fix lands in both in one commit.

**Evidence.** Adapters turn a tool's output into one format with a strength decided by the kind of check and its result, never by the author (EV-8). Strength, headline, freshness, and support are functions in `rules`. Evidence names the commit and inputs it was produced from.

**Workflows, CI, and agents.** One engine. A run is a state machine in the log that follows LIFE-4 and LIFE-5, kept as records of its own. A step inside Plumbline is a wish in the outbox. A command is held by a machine in the step's record, under the same protocol: for a limited time, with the number of the attempt, so that only the latest attempt can bring a result. Machines ask for work, so they need only outgoing connections (CI-15). Matching events to workflows happens inside the commit that produced the event, so each match gives one run or one recorded reason (G10). Before a model request or command starts, its largest cost is set aside in the log (G16).

**Agents.** The loop that asks a model and does what it wants is a state machine in the log too, so an agent outlives any server. The request to the model is a wish in the outbox, and its answer counts once. What the agent wants done in Plumbline is an operation, run as the agent and in the same commit as the note of what came of it: the same operations, access and refusals as over MCP, with no private route. What was said is only added to. Providers are reached through one trait (`agents::talk::Models`), with the Claude API and the chat completions protocol behind it, and their keys are sealed like secrets.

**Runners.** A separate program that connects outwards, takes steps, and runs each in its own container with only its allowed network addresses. Hosted and self-hosted runners are the same program (CI-15). On macOS, Windows, and where a graphics processor is needed there are no containers: there it runs only commands of workflows that a person allowed to run directly, never about content from outside, and later steps of the run get no secrets (CI-22). Secrets are encrypted at rest and handed only to the step that names them.

**Chat.** Messages are records, and their order is log order, so every reader sees the same one (G12). A client reconnects by asking for what came after its last position. A ticket's, pull request's, or run's discussion is a conversation record that chat and the object both show (CHAT-6). Documents that several people edit at once use a CRDT, with updates ordered by the log.

**Search.** A follower of the log (`crates/find`) keeps an index of words in Postgres, behind a small trait with a second implementation in memory that keeps the same contract. What there is to find is written in one place, `crates/app/src/find.rs`: an area adds its kind there. The index only says where to look. Every hit is read again through `View`, as it is now and as whoever asks, before it is shown, so an old index cannot leak anything. It can be rebuilt from the log at any time.

**Answers.** A model never says something by itself (`crates/find/src/ask.rs`). It asks for searches, which are done as whoever asked, and answers in statements that each name the sources they rest on. A statement without one, or with one it was not given, is thrown away. What sources say is never kept, only the searches. A statement is shown only while its reader can read all of its sources.

**Trace.** `crates/app/src/trace.rs` says what comes directly before and after each thing. A trace goes back along what came before and on along what came after, and never turns around, so it holds what belongs to a piece of work and not everything that is connected to it.

**Checking itself.** `crates/conformance` reads the log as a history of `spec/tla/Tickets.tla` and of `spec/tla/MergeQueue.tla`, which are compiled into the server. It works out the answers while nothing waits, and keeps them in one commit with how far it read. It judges and never repairs. See The models in the running product in [docs/PROOF.md](docs/PROOF.md).

**Inbox.** A follower of the log sorts what happened into inboxes, a hundred commands at a time and in one commit with how far it read. So no command waits for its notifications, a refused one tells nobody, and after a crash each thing is still told once. Who hears of an event is written in one place, `crates/app/src/inbox.rs`: an area adds its events there and never writes to an inbox itself. What waits for someone is named, and settled by that name when it is done. An item keeps no text that people wrote, and each line is shown only to who can read its place at that moment.

**Home.** What needs someone is worked out when they ask and stored nowhere, so it is there exactly as long as it needs them. Areas add what can wait for a person in `crates/app/src/home.rs`. The order is a rule in `crates/rules/src/home.rs`.

**Between organizations.** A shared channel belongs to one organization, and the other's members take part as guests of it. No commit spans two organizations.

## Choices

| Choice | Why | Instead of |
|---|---|---|
| Rust for the product | One language from rules to runner, checked by Kani on the shipped code. | |
| Lean for rules, TLA+ for protocols | Lean proves rules for any size. TLA+ finds what goes wrong between commits. | One tool for both |
| Comparing Rust with an executable Lean model | The method [Cedar](https://arxiv.org/abs/2407.01688) uses. It keeps ordinary Rust in the product and still ties it to the proof. | Generating Rust from Lean, or proving all of it in Verus, which would limit what the code can use |
| Key and value pairs in Postgres | The simulated store is 60 lines and passes the same contract, so simulation tells us about production. | SQL per area, which simulation could not run |
| React and TypeScript for the screen | Best accessibility and browser tooling. It holds no rules, so little is lost for proof. | Rust in the browser |
| A Nix flake for tools | Seven toolchains have to agree between many threads and CI. Works in cloud sessions, where devenv's own package cache is blocked. | devenv, or a setup script for each |
| Hand-written MCP over the registry | The [2026-07-28 version](https://modelcontextprotocol.io/specification/2026-07-28/changelog) is stateless, which leaves about 150 lines, called directly in tests. | An SDK |

## What is not proved, and what we trust

Postgres, the operating system, browsers, Git, the Rust and Lean compilers, and container isolation are trusted. The Lean and TLA+ models are models: the link to the shipped code is testing, and evidence always says so (EV-6).

## Known limits today

- 1,000 simultaneous claims against four servers and one Postgres, all sharing 4 cores, are answered within a second in the best rounds (QUAL-3 asks for 1), with little to spare: on a busy machine other rounds take up to 1.5. `scripts/check.sh speed` measures it on main and does not stop a merge. That is with 1,000 tickets, not yet at the reference size.
- What an open page shows about one's own account, such as the list of one's organizations, comes from another log. It is read again on coming back to the page, not at once.
- Answers over 256 KB, and those beyond the 100 questions of one page, are read again by the page itself: the first when they are another one, the others whenever something happens that the person can see, at most twice a second.
- Whether a ticket waits is kept on the ticket and updated in the commit that changes it, which reads every ticket that commit frees. Closing one that thousands wait on is one large commit.
- Connections to Postgres are not encrypted yet, and the server expects a TLS proxy in front.
