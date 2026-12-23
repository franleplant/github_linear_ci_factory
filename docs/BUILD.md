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
| 12. Inbox, home, search, and trace | `crates/inbox`, `crates/search` | NAV-2 to NAV-6, NAV-8, NAV-11 | Events from 3 to 8 |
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
7. Land it with `scripts/land.sh`.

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
- Tag what is worth a person's time. Each film has to work alone on an empty database, because untagged scripts do not run before it.
- Write captions as short, plain sentences that say who does what and why it matters. A film without them fails.
- Aim for one to two minutes. Split a longer story.
- Watch the film before you share it, and share the film, never the video of a test run.

## Checks and landing

```sh
scripts/check.sh            # everything
scripts/check.sh rust web   # some of it
scripts/land.sh 12          # ask GitHub to check and merge pull request 12
```

`land.sh` keeps the promise Plumbline's own queue makes: main only moves to contents that were tested exactly as they land. Use it for every merge, with no other route to main.

- **It labels the pull request `land`, and GitHub Actions does the rest** (`.github/workflows/land.yml`, `scripts/line.py`). You do not have to wait. You hear from GitHub when it is merged, or from a failed check called `landing` on your commit, whose summary says why not.
- **Its own checks on GitHub have to pass first.** If they fail, push a fix. The label stays, so what you push lands once it passes. Take the label off to stop that.
- **Everyone ready is tested together.** Each becomes one merge commit on top of the one before, every check runs on the last one, and main moves to it in one step.
- **When they fail together,** the first half goes next by itself, and so on until the one at fault is alone. That one gets the failed check `landing` and loses its label.
- **A conflict with main** is told the same way. Merge main, resolve it, and run `land.sh` again. It then gets the label `land-first`: while its new checks run, those that conflict with it wait, unless they lost before too, so that nobody loses again and again.
- **No run on GitHub ends as failed or cancelled,** because GitHub sends an email for each. A failed check shows as a failed job, in a run that counts as successful, so look at the jobs or at `checked` and never at the run. Do not cancel runs or run old ones again: merge main and push instead. Nothing on GitHub comments on a pull request for the same reason. `scripts/workflows_test.py` holds this.
- **A change to `.github/workflows` lands from your machine,** because GitHub lets no workflow change workflows. `land.sh` sees that by itself. Then stay in the same turn until it has ended, because a cloud session that goes quiet is put to sleep. Leave the checkout and the pull request's description alone meanwhile. `LAND_HERE=1` does the same for any pull request, if Actions does not work. How that goes is in `scripts/land.py`.
- **A check is not repeated on files it already passed on.** `kani` and the models and proofs in `spec` are slow and read few files, listed in `reads` in `scripts/check.sh`. If you make one of them read something else, add it there, or a change to it could land unchecked.
- **`postgres` and `e2e` run alone**, because they wait for real time to pass. The rest run side by side. `speed` measures 1,000 claims on main after landing and never stops a merge.

The scripts enter one pinned environment by themselves when Nix is installed, and CI runs the same one. For a shell in it, run `nix develop`. The first time takes about a minute.

| Pinned in | What |
|---|---|
| `flake.nix`, `flake.lock` | Node, Postgres, Java, TLA+ tools, Python, ffmpeg, and the browser that records |
| `rust-toolchain.toml` | Rust |
| `scripts/check.sh` | Kani, which installs its own compiler |
| `spec/check.sh` | Lean |

Add a tool there and not to a setup script of your own. Without Nix, the scripts use what is installed: Rust through rustup, Node 22, Java 21, Postgres 15 or later, and `npx playwright install chromium`.
