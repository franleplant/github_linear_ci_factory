# How fast it is

PRODUCT.md says how fast Plumbline has to be (QUAL-1, QUAL-3) and at which size (QUAL-2). This page says what was measured, how, and what was not.

## In short

Measured on 2026-12-24 with the database, the server, and everything that plays people, agents and machines **on one computer** with 4 processors at 2.1 GHz and 16 GB of memory. It held 1,000 people, 5,000 agents, 2,000 repositories, 1 million tickets and 1 million messages. A thousand pages were open and 100 things a second were asked. Each figure is what 95 of 100 stayed below.

| | Goal | Pages and requests | With 500 runs as well |
|---|---|---|---|
| A page shows its content, in a browser | 1 s | see [below](#pages-in-a-browser) | not measured |
| A message is on other people's pages | 1 s | 0.86 s | **2.0 s** |
| A search | 1 s | 0.27 to 0.39 s | 0.37 to 0.53 s |
| An event has its workflow on a machine | 5 s | 4.3 s, with only the runs | 4.8 s |
| An agent claims the next ticket | 1 s | 0.54 s | 0.93 s |
| A ticket is made | | 0.32 s | 0.53 s |
| A ticket, or a channel, is read | | 0.22 to 0.29 s | 0.35 to 0.37 s |

**Not reached:** messages, once 500 runs work on the same computer. **Not shown:**

- 50 million messages. One million was measured, because the disk of the computer holds no more.
- An action shows its effect within 0.1 s. Making a ticket or posting a message takes longer than that to be saved under this load. Many actions show at once and are taken back if they are refused, but nobody has measured how long that takes on screen.
- One repository of 10 GB with 200,000 files. One of 1.1 GB with as many files was measured.

## How much it varies

The same measurement was made three times with everything at once. Once it gave the figures above, and once better ones, with messages within 0.5 s. Once it gave 5 to 10 seconds for changes and messages: the 500 runs had begun while the thousand pages were still being opened, and the server did not catch up while they ran. So this computer is at its limit there. A real installation of this size should have more processors, or a machine for the database alone. Neither was measured.

## Pages in a browser

Chrome on the same computer, nothing else to do, 6,000 members, a connection that delays everything by 50 ms. The time until the content is there, in the middle of several visits. This was measured on 2026-12-23.

| First visit | Start page | Channel | Tickets of a team | Ticket |
|---|---|---|---|---|
| 0.81 s | 0.28 s | 0.76 s | 0.51 s | 0.47 s |

This is the middle, and the goal is about 95 of 100. Under load it is slower, and how much was not measured.

## A thousand agents at once

`scripts/check.sh speed` has 1,000 agents claim work in the same moment, on four servers with one database and 1,000 tickets. In the best rounds all have an answer within 1 second, and in others within 1.5. No ticket ever goes to two.

## Large repositories

One of 1.1 GB with 200,000 files and 3,000 commits: the first push took 40 s, pages open within 0.4 s, and search knows everything after 7 minutes.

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
