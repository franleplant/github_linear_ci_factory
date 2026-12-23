# Working in this repository

Plumbline is one product for code, tickets, CI, chat, and agents. Read these before changing anything:

- `PRODUCT.md`: what it does. Requirement ids are permanent. It has its own owner.
- `ARCHITECTURE.md`: how it is built, and the rules the structure enforces.
- `docs/PROOF.md`: what counts as evidence.
- `docs/BUILD.md`: who owns what, how to add an area, how to land.
- `docs/INTERFACE.md`: before building any screen. The visual language and the shared parts.
- `docs/EVIDENCE.md`: before making evidence or reading what a tool wrote.

Rules that are easy to miss:

- Merge only with `scripts/land.sh PULL_REQUEST_NUMBER`. GitHub then tests exactly what lands and merges it. You do not have to wait: it is merged, or a failed check called `landing` says why not.
- A GitHub run never ends as failed or cancelled, so that nobody gets emails. Look at its jobs or at the check `checked`. Do not cancel runs, run old ones again, or comment on pull requests.
- Rules behind a guarantee go in `crates/rules`, once, with a Kani proof.
- Areas read and change state only through `View` and `Tx`. Use `as_system` only for consequences the actor did not choose, and filter what is shown.
- No text people wrote, and no secrets, in events: references only.
- No clock, randomness, threads, or unordered maps in product crates.
- The web app talks to the server only through `web/src/api/client.ts`. After changing an operation, run `cargo xtask generate`.
- New operations are visible to people and agents. Write `TITLE`, `ABOUT`, and refusals in plain words that say what to do next.
- Recordings for people are made with `scripts/record.sh`, at a human pace and with captions, never at test speed. See Recordings in `docs/BUILD.md`.
- Say what a check does not cover. `limits` in a claim is never "none".
- While fixing a failure, run only the stage that failed: `scripts/check.sh rust`, `postgres`, `kani`, `web`, `e2e`, `spec`, `runner`, `evidence`.
