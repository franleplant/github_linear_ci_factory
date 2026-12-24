# Executable specification

A machine-checked model of the guarantees in [PRODUCT.md](../PRODUCT.md) (G1 to G16) and its lifecycles (LIFE-1 to
LIFE-7). It specifies the rules. It says nothing about the shipped code until that code is tested against it.

Run everything with `spec/check.sh`. It takes about four minutes after the tools are downloaded, and fails on any broken
property, unfinished proof, or added axiom. [TRACE.md](TRACE.md) lists what checks each guarantee and, just as
important, what is only stated.

## What is used for what

| Tool | Used for | Why |
|---|---|---|
| **Lean 4** (`lean/`) | The rules themselves: what a command does to a state, and what may be shown or allowed. | Proofs hold for any number of tickets, runs, or people, and the same functions run as a program that real code can be compared with. |
| **TLA+** (`tla/`) | What happens between commits: test runs in flight, stalled runners, lost replies, repeated delivery, crashes. | It tries every order of events, and also checks that work finishes in the end. It does this within bounds. |
| **Verus or Kani** | Not used here. | They verify Rust code, so they belong with that code, stating the same rules. |

## What the results mean

- **Proved** (Lean): true for every case of the model, using only Lean's three standard axioms.
- **Checked within limits** (TLA+): true for every order of events in small systems, such as 3 pull requests, with 2,000 to
  270,000 states. `check.py` holds the exact bounds and prints the number of states. Larger systems are not covered.
- **Broken variants**: each TLA+ model is also run with 30 deliberate mistakes in total, such as deciding to merge in one
  step and merging in a later one. The build fails if a mistake is not caught, so no property passes by being empty.
- **The two descriptions agree** (tested): random behaviours of the ticket and merge queue models are replayed in the
  Lean oracle, which must reach the same states and refuse what the model does not allow. Workflows and messages have no
  such link.

## Testing real code against the spec

**The oracle** runs the proved functions. Build it with `lake build` in `lean/`, then run `lean/.lake/build/bin/oracle`.
It reads one JSON object per line and writes one per line. Send the same random commands to it and to the real code, and
compare.

```
{"now":5,"actor":"s1","op":"ticket.claim","input":{"ticket":"t1","lease_ms":1000}}
{"ok":true,"state":[{"id":"t1","status":"in_progress","holder":"s1","claim":1,"expires":1005,"ready":false}]}
{"ok":false,"refused":"held","state":[...]}
```

`now` and `actor` are needed for tickets only. A refusal leaves the state as it was, apart from leases that ran out by
`now`. Bad input gives `{"error": "..."}`.

| `op` | `input` |
|---|---|
| `reset` | `retries` (optional, for merging) |
| `ticket.create`, `ticket.reopen`, `ticket.complete` | `ticket` |
| `ticket.needs_work`, `ticket.waiting` | `ticket`: its pull request waits on the holder, or only on others. It stays in review |
| `ticket.closed_unmerged` | `ticket`: no pull request is open for review, so it goes back to in progress |
| `ticket.link`, `ticket.unlink` | `kind`: `blocks` (`from` waits on `to`), `parent` (`from` is the child), `duplicate` (link only); `from`, `to` |
| `ticket.claim` | `ticket`, `lease_ms` |
| `ticket.renew`, `ticket.release`, `ticket.review`, `ticket.finish` | `ticket`, `claim` |
| `ticket.cancel` | `ticket`, and `claim` from anyone who has claimed it. A number that is not live is refused, even if nobody holds the ticket |
| `ticket.put_off` | `ticket`, `until` |
| `ticket.list` | none |
| `merge.withdraw`, `merge.waive_approval`, `merge.enqueue` | `pr` |
| `merge.push` | `pr`; `files` (optional): a name for what the pull request itself contains now. The same name means the same files, also in another pull request. `first` is what this one began with, and no name means files like no others |
| `merge.remove` | `pr`; `failed` (optional): whether it was for a failed or timed-out check |
| `merge.approve` | `pr`, `version` |
| `merge.require` | `checks`: all required checks |
| `merge.result` | `contents`: list of `pr` and `version` in order; `check`, `pass`, `entry` (which time in the queue, optional) |
| `merge.record_case` | `pr`, `case`: a run found a failing case. From then on `case` must pass, reported with `merge.result` as a `check` of that name. Name cases differently from checks. A pull request with the same files as an earlier one takes over its cases when it is pushed to and when it is queued |
| `merge.retire_case` | `pr`, `case`: it can no longer be run, and that was accepted as a weakened check |
| `merge.limit` | `times` a pull request can be removed for failed checks with the same files before it is refused, or nothing for no limit. It starts at 3. For a pull request that merges unattended, no limit means 3 |
| `merge.allow_try` | `pr`: someone with manage access allows one more try with files that are refused now |
| `merge.unattended` | `pr`, `on`: whether it merges with no person involved. Then failures of the same files in every pull request count. Refused while it is queued |
| `merge.land` | `count`: how many entries from the front |
| `evidence.headline` | `version`; `evidence`: list of `level`, `outcome`, `origin`, `version`, `inputs`, and optional flags |
| `access.allowed` | `action`, `level` (`null` for no access to a private object), `person` |
| `rule.propose` | `rule`, `text` (nothing to remove the rule), `reason` (whether one was given). All `rule` and `flag` requests need `actor`, and take `person` and `level` as above |
| `rule.amend` | `proposal` (its place in the list, from 0), `text` |
| `rule.agree` | `proposal`, `text`: what the person was shown |
| `flag.version` | none. A new version of some work exists. Versions are numbered from 1 in the order they are made |
| `flag.raise` | `runs`: every run involved |
| `flag.close` | `flag` (its place in the list, from 0), `problem`: the latest version that is one, or nothing if all is harmless, `sponsor` (whether they sponsor an agent involved), `reason`. Also to change the outcome later |
| `flag.accept` | `flag`, `version`, `sponsor`: after a problem, a person accepts this version as repaired. Refused as `no_version` if it does not exist or was ever covered by a problem under this flag |
| `flag.hold` | `on`: whether policy holds the results of flagged runs |
| `flag.other` | `on`: whether policy wants someone other than a sponsor to decide about flags |
| `flag.release` | `version`, `runs`: every run that had a part in it, helpers too. Refused as `held` unless each flag on them is harmless, or was a problem and this version was accepted |
| `org.found` | `founder`; `agents`: every member to come who is an agent |
| `org.set` | `member`, `role` (`out`, `member`, `manage`, `owner`), `by` (`person`, `program`, `provider`). Invites, promotes, demotes, removes and leaves. Needs `actor` |
| `org.delete` | `by`. Needs `actor` |
| `life.move` | `table`, `from`, `to` |
| `life.tables` | none |

Ticket refusals are `unknown_ticket`, `exists`, `cycle`, `not_ready`, `held`, `stale_claim`, `waiting`, `final`, and
`bad_input`. The names of actions, levels, and tables are in `lean/Oracle.lean` and `lean/Plumbline/Life.lean`.

**The traces** in `traces/*.jsonl` are behaviours of the TLA+ models for replay against real code. Each line is one
behaviour, whose steps give an action, its arguments, and the state after it. Rewrite them with
`python3 spec/traces.py write` after changing a model. `crates/sim/tests/traces.rs` repeats those of tickets with the
shipped code, `queue_traces.rs` those of the merge queue, and `chat.rs` those of messages.

**A running server** reads what it recorded as a behaviour of `tla/Tickets.tla` and `tla/MergeQueue.tla`, all the time. See The models in the
running product in [docs/PROOF.md](../docs/PROOF.md). It reads the models with `crates/tla`, which knows only the part of
TLA+ that they use. When a model needs something new, `cargo test -p tla` says so. `tla/states.json` holds how many states
TLC and that reader both have to find.

## Changing the spec

- When PRODUCT.md changes a rule, change the model, then `trace.json`, then write `TRACE.md` with `trace.py`.
- When a check fails, first ask which is wrong, the model or the requirement. A gap in the requirements goes back to
  PRODUCT.md with the failing sequence.
- Do not lower a bound or drop a property to make a check pass without saying so in the pull request.
