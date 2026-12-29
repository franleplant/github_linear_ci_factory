# Building Plumbline

How the rest is split so that many threads can work at once. Each row is one thread, owns the paths it names, and is finished when its requirements are marked complete in its claims file.

## Order

**Can start now, all at once**

| Thread | Owns | Requirements | Needs from others |
|---|---|---|---|
| 1. Accounts and access | `crates/access`, `kernel/src/access.rs`, `rules/src/{access,trust}.rs`, sign-in | ACC, G8, G9, trust in ACC-14 | nothing |
| 2. Interface | `web/src/{ui,shell}`, command menu, themes, phone, accessibility | NAV-1, NAV-7, NAV-9, QUAL-6 to QUAL-12 | nothing |
| 3. Code hosting | `crates/code`, Git over HTTPS and SSH, file store | CODE | nothing |
| 4. Tickets and planning | `crates/tickets`, `rules/src/{graph,lease,plan,repeat,splice,target,tickets}.rs`, documents | TKT, PLAN, LIFE-3, G3 to G5 | Pull requests, runs, decisions and evidence tell tickets what changed through `tickets::outside` |
| 5. Workflows and runners | `crates/workflows`, `crates/runner`, `rules/src/{runs,budget}.rs` | WF, CI, LIFE-4, LIFE-5, LIFE-7, G10, G11, G14, G16 | Checkout needs thread 3. Start with steps that need no code |
| 6. Chat | `crates/chat` | CHAT, LIFE-6, G12 | nothing |
| 7. MCP, API, and command line | `crates/server`, `crates/cli`, reference documentation | MCP, G15, QUAL-13 | nothing |

**Can start on rules and models now, and on the product when the named thread has landed its records**

| Thread | Owns | Requirements | Waits for |
|---|---|---|---|
| 8. Pull requests | `crates/pulls` | PR, LIFE-1 | 3 |
| 9. Evidence | `crates/evidence`, `rules/src/evidence.rs`, adapters, viewers | EV, G6, G7 | Screens wait for 8. Formats, strength, adapters, and players can start now |
| 10. Merge queue | `crates/queue`, `rules/src/queue.rs` | MQ, LIFE-2, G1, G2 | 5 and 8. The rule and its simulation can start now |
| 11. Agent factory | `crates/agents`, model providers, workflow canvas, ready-made workflows | FAC | 5. Definitions, budgets, and the canvas can start now |

**After most areas have landed**

| Thread | Owns | Requirements | Waits for |
|---|---|---|---|
| 12. Inbox, home, search, and trace | `crates/inbox`, `crates/find` | NAV-2 to NAV-6, NAV-8, NAV-11 | Events from 3 to 8 |
| 13. Import, export, and administration | `crates/admin`, `crates/import` | ADM, NAV-10 | 3, 4, 6, 8 |
| 14. Scale and operation | load tests, live updates, recovery, packaging | QUAL-1 to QUAL-5, ADM-9, ADM-10 | Measuring can start now. Final figures come last |
| 15. Journeys and completeness | `web/e2e/journeys`, claims review | J1 to J10, section 9 | everything |

The spec thread owns `spec/` throughout and serves the others in the order 4, 10, 5, 1, 9.

The rules for the merge queue, leases through review (TKT-24), and run states are the ones most likely to change while the spec is being checked. Threads 4, 5, and 10 should put them in `crates/rules` first and build on them second.

## Working together

- **Shared files.** Adding an area is one line each in `Cargo.toml`, `crates/app/src/lib.rs`, and `web/src/areas.ts`. Lines added at the same place merge by themselves, because `.gitattributes` keeps both.
- **Changing the kernel** affects everyone. Make it a pull request of its own, small, and landed quickly.
- **Needing something from another area:** define a trait in your crate for what you need, use a simple stand-in in tests, and connect it in `crates/app` when the other side lands.
- **Telling people something:** emit an event, and add it to `crates/app/src/inbox.rs`, which says who hears of it and when it is dealt with. Do not send notifications from an area.
- **Land small and often.** An operation with its simulation is a good size. Unfinished screens stay out of `web/src/areas.ts`.
- **PRODUCT.md has its own owner.** If the text and the code cannot both be right, say so there and do not settle it in code.

## Adding an area

1. Copy the shape of `crates/tickets`: records and events in `model.rs`, one type for each operation in `ops.rs`, a `register` function.
2. Put rules that guarantees rest on in `crates/rules`, with Kani proofs.
3. Add a model and a simulation in `crates/sim`.
4. Run `cargo xtask generate`, then build the screen from `web/src/ui` as [INTERFACE.md](INTERFACE.md) says, with a recording in `web/e2e`.
5. Write `docs/guide/<area>.md` with an example of each operation in a `sh` block, and generate again. The examples are run against the product, and a missing one fails the checks. `docs/guide/tickets.md` shows the form.
6. Add `proof/claims/<area>.toml`.
7. When the area is finished, promise its operations with `cargo xtask promise <area>`. From then on a change that breaks programs fails the checks. To end an operation, put it in `docs/api/leaving.json` and keep it for a year.
8. Land it with `scripts/land.sh`.

## Changing what is stored

Tests read records that earlier releases stored, and fail if a change loses them. The message says what to do: usually `#[serde(default)]` on a new field, or `Registry::put_again` for a new index. Never edit or remove lines in `crates/sim/stored`. Before a release, `scripts/keep_stored.py` adds what is new.

## Recordings

People watch these to decide whether to believe us, so they have to be easy to follow. One script is both a fast test and a film:

```ts
import { expect, look, say, test } from "./film";

test("a person …", { tag: "@film" }, async ({ page }) => {
  await say(page, "Sam writes down two pieces of work.");   // before each part
  await page.getByRole("button", { name: "New ticket" }).click();
  await agent.use("tickets_claim_next", { team: "core" });
  await look(page);                                          // after a change nobody clicked for
});
```

```sh
scripts/check.sh e2e                    # every script, full speed
scripts/record.sh e2e/tickets.spec.ts   # the ones tagged @film, at a human pace, as MP4 in evidence-out/films
```

- Take `test` and `expect` from `./film`. Pointer movement, typing speed, and pauses then come by themselves. Do not add waits of your own.
- Begin with `signIn` from `./product`. It signs Sam in with a passkey, as a person does. Sam set this Plumbline up in `setup.spec.ts`, which runs first. Only what a program does goes through a token, with `Agent`.
- Tag what is worth a person's time. Each film has to work alone right after `setup.spec.ts`, because no other script runs before it.
- Write captions as short, plain sentences that say who does what and why it matters. A film without them fails.
- Aim for one to two minutes. Split a longer story.
- The journeys of PRODUCT.md are in `web/e2e/journeys`, with a real runner, real containers and a small shop. `JOURNEYS=1 scripts/record.sh j1` films one. Only the model is a stand-in: what it says is written in the script, and the film says so. They run with `scripts/check.sh journeys`, which only runs when named. `own` is about Plumbline itself: it imports this repository with every commit and pull request, and takes a real change through it. `own.patch` is that change, which went from there into this repository. Where GitHub's newer interface is out of reach, `ours.ts` hands out the same data in its words. With `OWN_KEY`, a key that may read public repositories, GitHub is asked itself.
- `crates/practice` is a model provider with prepared answers, for demos and for trying the product without a key. Its parts are TOML files in `crates/practice/parts`, one for each kind of task, and a test holds them to the operations and the instructions as they are. After changing what an agent is told, `cargo test -p practice` says which part no longer fits. `scripts/demo.py` starts it with a filled demo.
- The test day with 308 agents is in `web/e2e/day` and runs with `scripts/check.sh day`. Name it after changing flags, rules, the lists of agents, or what people see first. `KEEP=1 scripts/day.sh` leaves it open to look at. See The test day in `docs/PROOF.md`.
- `scripts/tour.sh` films the main flows as one video, `evidence-out/tour.mp4`, in about 20 minutes. Its parts are `web/e2e/tour`, each a short version of a journey, and `parts.json` has their order and names. There the captions are below the picture, `begin` says where a part starts, and `quick` marks a wait that is shown faster, which the video says. What follows once a caption can be read runs at one and a half times its speed, which it does not say. It is a demo and no evidence: the journeys are what shows a requirement. After changing a screen that it shows, film it again.
- Watch the film before you share it, and share the film, never the video of a test run.

## Checks and landing

```sh
scripts/check.sh            # everything
scripts/check.sh rust web   # some of it
scripts/land.sh 12          # check what pull request 12 touches, and merge it
scripts/land.sh 12 rust e2e # the same with these checks
scripts/land.sh 12 none     # when you just ran what it needs yourself
```

Everything runs on your own machine. There is no CI at GitHub, no line, and nobody to wait for.

- **`land.sh` brings main in,** runs the checks for what you touched, pushes, and merges. If main moves meanwhile it brings that in too, without checking again. It names the files when there is a conflict: merge main, resolve it, and run it again.
- **`e2e` only runs when you name it.** When you change a screen, run its own scripts first, or name `e2e`.
- **Main can break when two changes meet.** All checks run on main again and again, and what they find is fixed there. That never stops you from merging: when a check fails and main fails it too, name only the other checks.
- **With `REUSE=1` a check is not repeated on files it already passed on.** `kani` and the models and proofs in `spec` are slow and read few files, listed in `reads` in `scripts/check.sh`. If you make one of them read something else, add it there, or a change to it could go unchecked.
- **`postgres` and `e2e` run alone**, because they wait for real time to pass. The rest run side by side. `speed` measures 1,000 claims and only runs when named. `scripts/load.sh` measures everything else, and is no check: run it after changing what is read or written often, and see [MEASUREMENTS.md](MEASUREMENTS.md). So does `install`, which needs Docker: name it after changing `deploy/` or `docs/OPERATE.md`. And `stranger`, which copies the commands out of that page into a fresh clone, attaches a machine and does journey J1 there: about 15 minutes, with Docker and the ports 80, 443 and 2222. And `reader`, which works with the product through Orca, a screen reader, with the keyboard alone, on Linux with Nix: name it after changing how forms, dialogs, conversations or the way between pages work. And `cut-off`, which runs `e2e` on a computer without any network and needs root: name it after adding anything that reaches outside. And `systems`, which tries the command line program and the runner for Windows with Wine and compiles them for macOS: name it after changing `crates/cli` or `crates/runner`. And `model`, which asks a real provider and costs a few cents: name it, with a key in `MODEL_KEY`, after changing `crates/models` or what agents are told. And `day`, the test day with 308 agents. And `journeys`, which needs root, the network and about ten minutes: name it after changing how agents, workflows, pull requests or the queue work together.

The scripts enter one pinned environment by themselves when Nix is installed. For a shell in it, run `nix develop`. The first time takes about a minute.

| Pinned in | What |
|---|---|
| `flake.nix`, `flake.lock` | Node, Postgres, Java, TLA+ tools, Python, ffmpeg, and the browser that records |
| `rust-toolchain.toml` | Rust |
| `scripts/check.sh` | Kani, which installs its own compiler |
| `spec/check.sh` | Lean |

Add a tool there and not to a setup script of your own. Without Nix, the scripts use what is installed: Rust through rustup, Node 22, Java 21, Postgres 15 or later, and `npx playwright install chromium`.
