# How fast it is

PRODUCT.md says how fast Plumbline has to be (QUAL-1, QUAL-3) and at which size (QUAL-2). This page says what was measured, how, and what was not.

## In short

Measured on 2026-12-24 with the database, the server, and everything that plays people, agents and machines **on one computer** with 4 processors at 2.1 GHz and 16 GB of memory. It held 1,000 people, 5,000 agents, 2,000 repositories, 1 million tickets and 1 million messages. A thousand pages were open and 100 things a second were asked. Each figure is what 95 of 100 stayed below.

| | Goal | Pages and requests | With 500 runs as well |
|---|---|---|---|
| A page shows its content, in a browser | 1 s | see [below](#pages-in-a-browser) | not measured |
| A message is on other people's pages | 1 s | 0.1 to 0.5 s | 0.4 to 0.9 s, **up to 4.6** when the computer is slower |
| A search | 1 s | 0.1 to 0.2 s | 0.2 s |
| An event has its workflow on a machine | 5 s | 0.8 s, with only the runs | 0.8 to 1.4 s, **up to 6.4** |
| An agent claims the next ticket | 1 s | 0.1 to 0.5 s | 0.3 to 0.9 s, **up to 7.5** |
| A ticket is made | | 0.1 to 0.3 s | 0.2 to 0.4 s, up to 4.5 |
| A ticket, or a channel, is read | | 0.04 to 0.1 s | 0.1 to 0.2 s |

The left column was measured for half a minute to two minutes at a time, several times. One run that was much slower is not in the table, but told of [below](#what-made-it-slow). The right one was measured ten times. Six were in the afternoon, when a small test of the processors by themselves gave 1.0 to 1.4 million of its steps in 2 seconds, and gave the figures after "up to" or a little better. Four were around midnight, when the same test gave 2.3 million, with the server of the last five of those, and all four reach the goals. This computer is a rented share of a larger one, and how much of it there is changes. How long a workflow takes to reach a machine when there are only the runs was measured earlier the same day.

**Reached only while the computer gives its full speed:** what changes something, once 500 runs start and work on the same computer while the thousand pages are open. All changes of an organization are made one after the other, and there are nearly as many as this computer finishes. At half the speed there are more, and they wait longer and longer. Reading does not wait for them. What was found and repaired is in [what made it slow](#what-made-it-slow).

**Not shown:**

- 50 million messages. One million was measured, because the disk of the computer holds no more.
- An action shows its effect within 0.1 s, for all actions. Those that wait for the server take longer [under load](#what-someone-does).
- A repository of 10 GB at the same time as everything else. It was [measured by itself](#large-repositories).

## What made it slow

These were found on 2026-12-24 by looking at what the server does under load, and repaired:

- About ninety parts of the server look for work of their own, and each looked again after every change. A single action caused 80 to 98 looks at the database, now 14 to 27. With a thousand pages, 95 of 100 claims took 7.4 s before and 0.4 s after, messages 4.9 s and 0.5 s.
- Each line that a step writes looked up again what everyone who changed its workflow could do then. Where there are 2,600 places, that is long. With only 500 runs, a machine had its step after 0.8 s, and after 4.3 s before.
- Everyone's start page read all runs that go on, to find those that concern its reader.
- To save a workflow, the server looks up what its author may do everywhere, and looked through all their teams again for each place. For someone in 1,000 teams, with 2,600 places, this took 11 s, and nobody else could change anything meanwhile. It now takes 0.25 s. This and the next two took claims with 500 runs from 13 s to between 3 and 4.
- Every change that waited for its turn held a worker of the server, until none was left to read a page. A part of them is now kept for reading. With 500 runs a ticket is read within 0.3 s, and took 8 s before.
- Noting when a token was last used, and when someone was last here, waited its turn like a change. It is now written along with other changes, and nobody waits for it.
- The tool that measures had too few askers of its own, so that slow changes also made reading look slow. It has 1,000 now. Part of the improvement in reading is this.
- A quarter of what the server's processors did was taking and giving back memory, for hundreds of threads at once. The server now uses jemalloc on Linux instead of the system's allocator. With a thousand pages, 95 of 100 reads of a ticket took 0.13 s before and 0.04 s after, and the server holds 1.0 GB instead of 1.7.
- Postgres worked out anew how to answer each question, which often took longer than the answer. It does so once now for each kind of question, and every one of them goes along an index.
- Whoever read something that the server remembers held up all others while it was copied. Now it is shared.
- Saving something new first looked in the database for an old one. What is known to be new is not looked for.
- When one team was added, each of the thousand pages worked out its list of teams again, with two questions to the database for each team in it. That kept messages waiting for up to 5 to 7 s. A list now asks once about everything in it.
- The check of the ticket log asked the database for each ticket by itself, and a run was read twice for each line that its step wrote. Both are done once now. The figures vary too much to show a gain.
- Once, 95 of 100 claims took up to 7.2 s with the pages alone. Postgres had begun to look over its largest table by itself, as it does when a tenth of it changed. It reads 30,000 scattered pages for that, as fast as the disk can, and meanwhile it took 10 ms and not 0.04 to have a change safely on the disk, for which all others wait. With this set off on purpose, 95 of 100 claims took 1.8 and 0.9 s. It now reads a tenth of that, with rests, and they took 0.1 s. That this was all that made it 7 s then is likely, but not shown. For the same reason Postgres now clears old rows out of the large tables more slowly. How long that takes for a table of 10 GB was not measured.
- Tried and not kept: letting 6 or 20 pages read from the database at once, not 16. There was no clear gain. Also carrying out each change once in advance, so that what it needs is in memory at its turn. It halved the trips to the database while others wait, but was twice the work, and everything took longer.

## How much it varies

With everything at once the figures differ a lot from one time to the next, because this computer is at its limit there: once the server falls behind, it does not catch up while the runs go on. A real installation of this size should have more processors, or a machine for the database alone. Neither was measured.

## Pages in a browser

Chrome on the same computer, nothing else to do, 6,000 members, a connection that delays everything by 50 ms. The time until the content is there, in the middle of several visits. This was measured on 2026-12-23.

| First visit | Start page | Channel | Tickets of a team | Ticket |
|---|---|---|---|---|
| 0.81 s | 0.28 s | 0.76 s | 0.51 s | 0.47 s |

This is the middle, and the goal is about 95 of 100. Under load it is slower, and how much was not measured.

## What someone does

From the last click or key until the browser draws the effect, in Chrome on the same computer. The goal is 0.1 s. Middle and longest of 5 tries when little else happens, and of 3 tries while 1,000 other pages were open and 100 things a second were asked. Seconds, on 2026-12-24.

| | Little else happens | Under load |
|---|---|---|
| Send a message | 0.02, 0.04 | 0.04, 0.04 |
| React to it | 0.04, 0.04 | 0.04, 0.04 |
| Comment on a ticket | 0.03, 0.04 | 0.05, **0.13** |
| Change its priority | 0.04, 0.05 | 0.05, 0.10 |
| Clear a notification | 0.02, 0.04 | 0.02, 0.02 |
| Open a menu or a form | 0.03, 0.04 | 0.04, 0.05 |
| Save the form of a ticket | 0.06, 0.07 | 0.07, 0.09 |
| Claim a ticket | 0.05, 0.05 | 0.05, 0.05 |
| Finish it | 0.05, 0.05 | 0.05, 0.05 |
| Make a ticket, until its page is there | **0.14, 0.15** | **0.18, 0.32** |

All but the last show before the server has answered, and are taken back if it refuses. The last one waits for it, because only the server gives a ticket its address, so a distant server adds the time that a request takes there and back. Before claiming, finishing and saving showed at once, they took 0.4 to 0.6 s under load.

What this does not say: claiming shows at once only where the ticket is ready and not assigned to someone else, and finishing only where it waits on nothing and has no criteria or pull requests. Otherwise the server can well refuse, so the page waits for it. The buttons that go on from a claim come with the answer. Few tries were made, so these say little about the slowest 5 of 100. Actions that are not listed were not measured. Most wait for the server, among them most other forms.

## A thousand agents at once

`scripts/check.sh speed` has 1,000 agents claim work in the same moment, on four servers with one database and 1,000 tickets. In the best rounds all have an answer within 1 second, and in others within 1.5. No ticket ever goes to two.

## Large repositories

Made for this: 10.8 GB with 200,000 text files, 1,000 pictures of 4 MB, and 3,000 commits. The server, its database and Git on the same computer as above. Each time was measured once or twice.

| | |
|---|---|
| Push all of it at once | 3 min 9 s |
| Send all of it for a clone, without what the client then does | 35 s |
| Clone without contents, and check out one folder | 8 s |
| Push one small commit | 0.12 s |
| A folder, a file, the history of a file, who wrote each line, 900 commits compared | 0.002 to 0.65 s |
| Search knows all of it after the first push | 6.5 min |
| Search knows a new word after a small push | 0.2 s |

The server used at most 2.7 GB of memory. While a push arrives, it needs twice the size of what is pushed on its disk, and afterwards as well: once in the file store and once as its working copy.

Searches were measured in 54,000 files of real code, the libraries that Plumbline uses, with 200 names from it: 95 of 100 took at most 0.14 s, and none more than 0.21 s. Going from a name to where it is defined and used: 95 of 100 within 0.71 s, and none more than 0.91 s.

In the made-up repository a search for a rare name took 0.9 to 2.1 s. Nearly every file there has every three digits, so the index rules out none, and 5,000 files are read before the answer says that there is more. Real code is not like that, but a large collection of numbers would be.

## What takes long once

- **After an upgrade** that adds something which follows from everything that ever happened, a server reads the whole history once, about 5,000 entries a second. A new index is filled in the same way, 1,000 to 3,000 records a second. Work goes on meanwhile, but can take seconds.
- **After a restart** the first questions are slower, until the server and the database have in memory what is used most.

## Measure it yourself

```
scripts/load.sh          # a small installation, in about three minutes, to see that measuring works
scripts/load.sh large    # the size above. Filling it takes hours, 25 GB of disk, and 12 GB of memory
```

It fills a new database by the operations that people and agents use, so what is measured is what they would have. With `KEEP=DIRECTORY` the filled database stays, and the next measurement begins at once. `crates/load` can also measure an installation that runs elsewhere: `load measure --url ADDRESS`. Fill only an empty one, because the secrets of the people in it are no secrets.

The pages ask what the web app asks for a channel, the tickets of a team, and a ticket, as recorded from a browser, and keep it current in the same way. They draw nothing.
