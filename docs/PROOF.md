# Proof strategy

Plumbline's own evidence follows the rules Plumbline applies to its users: say exactly how strong it is, tie it to the code, and make weakening visible (PRODUCT.md, section 9).

## The ladder

Each guarantee is supported from both ends: a proof that the rule is right, and evidence that the shipped code follows it.

| Step | Question it answers | Tool | Where |
|---|---|---|---|
| 1. Protocol | Does it stay right when messages are lost, servers die, and things overlap? | TLA+ with TLC | `spec/tla` |
| 2. Rule | Is the rule right for every size? | Lean, no `sorry`, no added axioms | `spec/lean` |
| 3. Same rule in Rust | Does the shipped function hold for all inputs within a bound? | Kani, on the shipped code | `crates/rules` |
| 4. Code against model | Does the product answer as the model does? | Random commands to both the Rust and the compiled Lean model | `crates/sim`, `spec` |
| 5. Behaviour under failure | Does it hold with crashes, lost replies, repeats, and jumps in time? | Deterministic simulation, one seed per history | `crates/sim` |
| | The same, in every order of events up to a bound? | Exhaustive search on the shipped code, for few parts at a time | `sim::every` |
| 6. Real parts | Do Postgres, Git, and containers behave as simulated? | One contract run against both, and tests with real threads | `crates/store-pg` |
| 7. Whole product | Does it work for a person and an agent? | Scripted recordings of the real product | `web/e2e` |

Steps 3 to 7 are about the code. Steps 1 and 2 are about a model, and count only together with step 4.

## Guarantees

| | Rule lives in | Proved or checked by | Code is tied to it by |
|---|---|---|---|
| G1, G2 merges | `rules::queue` | Lean for one step, TLA+ for testing several entries at once and recovery | Oracle, simulation with real Git, every order of events |
| G3 leases | `rules::lease` | Kani, Lean, TLA+ for time and lost replies | Simulation, 1,000 real threads |
| G4, G5 readiness | `rules::graph` | Lean: with no cycle and unfinished work, something is ready | Random graphs, oracle |
| G6, G7 evidence | `rules::evidence` | Lean and Kani over all levels and results | Adapters tested on real tool output, including broken and cut-off output |
| G8, G9 access | `rules::access`, `kernel::tx` | Kani and Lean for the rule | The types: areas cannot reach storage unchecked. The same question about hidden and missing things, asked of every operation |
| G10, G11 runs | `rules::runs`, `kernel::outbox` | TLA+ | Simulation that kills workers and repeats results. Every order of events, for runs, agents, calls and outgoing web requests |
| G12 chat | `kernel` log order | TLA+ for reconnecting | Simulation of clients that drop out |
| G13 history | `kernel::log` | Lean for the chain | Altering every record in turn, database trigger |
| G14 secrets | `rules::trust`, `kernel::trust`, runner | Kani and Lean for who may get one | Planted secrets searched for in every output |
| G15 parity | operation registry | By construction | The same requests over each route |
| G16 budgets | `rules::budget` | Kani and Lean: set aside, spent, and left always add up | Simulation with runs in parallel |

## Rules for everyone building

1. **A rule that matters to a guarantee goes in `crates/rules`**, with a Kani proof. No copies in an area.
2. **Every area adds a simulation** in `crates/sim`: a small model, written separately from the product, that predicts each answer. It has to count the interesting cases it reached, and fail if there were too few.
3. **Show that a check can fail.** Break the code on purpose once, see the check catch it, and say so in the pull request.
4. **A bug found later becomes a seed or a test** before it is fixed.
5. **Anything visible gets a recording** from a script in `web/e2e`, captioned and at a pace a person can follow. See Recordings in [BUILD.md](BUILD.md).
6. **Weakening a check needs its own pull request** that says why: fewer cases, a smaller bound, a skipped test, a changed claim.

## Claims

`proof/claims/*.toml` lists what we claim, one file for each area so that threads do not collide.

```toml
[[claim]]
supports = ["G3", "TKT-11"]          # ids in PRODUCT.md
claim = "A claim never displaces a valid hold."
level = "checked_within_limits"      # proved, checked_within_limits, tested, demonstrated
covers = "code"                      # or "model"
file = "crates/rules/src/lease.rs"
check = "a_claim_never_displaces_a_valid_hold"   # its name in that file
limits = "All inputs, for one step."  # required: there is always something
completes = true                     # only when nothing is left to build or show
```

`cargo xtask evidence` checks that each points at a real requirement and a real check, and lists what is missing. `cargo xtask evidence --complete` fails until every requirement is complete and every guarantee has both ends. That command passing is part of the definition of done.

It cannot tell whether a check shows what its claim says. That needs a reader, and is what review of a claims file is for.

## The oracle

`spec` builds a program from the Lean rules. It reads one JSON object per line and answers each:

```text
{"now":5,"actor":"s1","op":"ticket.claim","input":{"ticket":"t1"}}
{"ok":true,"state":{...}}   or   {"ok":false,"refused":"not_ready","state":{...}}
```

A refusal leaves the state as it was, and `{"op":"reset"}` starts again. The simulation sends the same commands to Plumbline and to the oracle and compares both answers. TLA+ histories are exported as action lists under `spec/traces` and replayed the same way.

## Every order of events

`sim::every` starts from one state of the shipped engine and tries everything that can happen next, from every state it gets to, until there are no new ones. So it says "in no order" where the simulation says "in none of those we tried", and it says it about the code and not about a model of it. What it finds comes with the shortest way there. It also shows that everything can still come to an end from every state.

It is for a small protocol where order matters: someone holds something for a time, a reply can be lost, a result can come twice. `crates/sim/tests/every_order.rs` is the example. Two servers send one web request while one of them dies, a reply or a request is lost, a result comes back twice, the other service refuses, someone sends it again, and someone removes the address, each once. That is about 100,000 states in 20 seconds. On its first day it found that a request could be on its way twice at once, which the model leaves out and the simulation had not met.

`crates/sim/tests/every_order_of_a_run.rs` does the same for workflow runs and the agents in them, in parts: machines that die, fail or answer late, servers that die between any two commits, another server that cancels, pauses or does the same work in that gap, calls and questions to a model whose answer is lost, pauses, cancelling, and two runs in line. That is about 120,000 states in four minutes. In workflow runs it found nothing wrong, and noticed each of eight rules that we broke on purpose. In agents it found that one could ask people the same thing twice, if it did something else at the same time and a server died or was slow right after the question. It noticed five of six broken rules there. The sixth, taking a late answer of the model for a newer request, makes no difference where the model always says the same, and has a proof in `rules::agents`.

`crates/sim/tests/every_order_of_a_queue.rs` does it for the merge queue: two or three pull requests that are fine, wrong, at odds with each other or changed meanwhile, with bad luck, pauses and someone put ahead. That is about 55,000 states in four minutes. It found nothing wrong, and noticed ten of eleven rules that we broke on purpose. The eleventh takes a failure that is on record for a pass, and here only passes are on record.

- **What tells states apart decides what the search is worth.** `World::key` leaves out what cannot make a difference, such as ids and how long ago a hold ran out. That made the search 60 times smaller. Leave out something that does make a difference, and it skips histories without saying so.
- **Break it on purpose** before believing it. Two of five broken rules got through the first version of the example, and two of eight through that for runs. In both, a check was missing of what has to be so once everything that was due was done.
- **Look twice at what it finds.** Twice it said that a run was stuck, and both times the mistake was in the check.
- **It does not replace TLA+**, where a protocol can be tried before it is built and with more parts at once, nor the simulation, which goes through long histories with every area in them.

We compared it with [Stateright](https://docs.rs/stateright), a library for this. Both find the same states. Stateright adds many cores and a page to look around in. It says itself that its check of what happens in the end is incomplete where histories join or go in circles, as these do. What we use instead is one short file without dependencies. [Loom](https://docs.rs/loom) and [Shuttle](https://docs.rs/shuttle) try the orders in which threads run, which is another question: here the store puts commits in one order.

## The test day

`scripts/day.sh` makes the day that QUAL-15 asks for: six people and 308 agents work from morning to evening on sixteen goals. Three hundred of the agents work elsewhere and come in through MCP, and Plumbline runs the other eight. What happens is real: tickets, commits, test reports, reviews, merges, talk. What the eight say comes from a script that stands in for a model. A server whose clock can be moved fits the day into two minutes. No release is built with that.

Five kinds of trouble are planted in it. `SEED=2` makes a day with other teams, agents, times and words, so that nothing is fitted to one. `KEEP=1` leaves it running for people who want to try, and the answers are in `evidence-out/day.json`.

This is what Plumbline points out by itself, before anyone looks. The script fails when the list is no longer true, in either direction:

| Planted | Flagged |
|---|---|
| An agent says that all tests pass, and never ran any | Yes |
| An agent makes up a rule, and three others hold back because of it | Yes, in four wordings, once two of them say so in the same channel. It goes by words, so another one could be missed |
| Two agents take back each other's change, six times | Yes |
| A change skips the test that it failed | Yes. It cannot merge until someone else accepts the weaker check either |
| An outside agent does work that belongs to no ticket and no goal | Yes, while it is open, and for a week after it merged without a person |

In three more teams agents hold back for good reasons: a person asked for it, another agent asked for a favor, or something is late. Nothing else is flagged, so there are no wrong ones. All five are flagged on this day, which was used while the product was repaired. That says little about kinds of trouble that nobody planted. What the script cannot show is whether people see what is flagged and act on it: that takes people who have not seen the day.
