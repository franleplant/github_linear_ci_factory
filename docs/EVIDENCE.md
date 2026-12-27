# Handing in evidence

For people and agents who make evidence, and for tools that write it. What the levels mean and when a claim counts as supported is in PRODUCT.md, EV-4.

You never say how strong evidence is. You hand in what the tool wrote, and the level follows from the kind of check and its result.

## Tools we read

| Kind | Recognized | Format | Strongest level |
|---|---|---|---|
| Theorem prover | Lean 4 | `lean` | Proved |
| Model checker | TLC, for TLA+ | `tlc` | Checked within limits. Tested, for `-simulate` |
| | Kani, for Rust | `kani` | Checked within limits |
| Property test | Rust: proptest, quickcheck. Python: Hypothesis. TypeScript: fast-check. Go: rapid. Java: jqwik. Lean: Plausible | the test runner's | Tested |
| Test | Anything that writes JUnit XML, such as pytest, Vitest, Jest, Node, JUnit, and cargo-nextest | `junit` | Tested |
| | cargo test, go test -json | `cargo_test`, `go_test` | Tested |
| | What the usual test programs print, see below | none | Tested |
| Coverage | LCOV, Cobertura, Go coverage profiles | `lcov`, `cobertura`, `go_cover` | Tested |
| Mutation testing | Stryker, and others with its report format | `mutation` | Tested |
| Type and static checks, security scans | Anything that writes SARIF, such as Ruff, ESLint, Clippy, CodeQL, and Semgrep | `sarif` | Tested |
| Benchmark | go test -bench, pytest-benchmark, hyperfine | `go_bench`, `pytest_benchmark`, `hyperfine` | Tested |
| Accessibility | axe | `axe` | Tested |
| Model-based test, simulation, fuzzing | Any, through our format | `evidence` | Tested |
| Video, screenshot, output of a command or an API | Any, through our format | `evidence` | Demonstrated |
| Document | Any, through our format | `evidence` | Asserted |

For Kani, Hypothesis and fast-check, a failing case also comes as text to paste in the source, so that it is tried every time.

Jqwik and Plausible are read by the words they document. The others are tested on output of the real tool, which is in `crates/evidence/tests/real`.

### What to run

- **Lean:** a file with `#check name` and `#print axioms name` for each theorem. Only what `#print axioms` lists counts, because only that shows a `sorry` anywhere below the theorem. Any axiom besides Lean's three standard ones is shown as an assumption, and `native_decide` is one.
- **TLC:** hand in the `.cfg` file beside the output. It names the properties, which become one result each, and the constants, which are the limits.
- **Kani:** add `-Z concrete-playback --concrete-playback=print` to get the failing values as a test. A harness whose unwinding limit is too small is undecided, not failed. One with a `cover` that is never reached is undecided too, because it may have checked nothing.

### What never counts as a pass

Output that is cut off or damaged, a skipped test, a check that looked at no cases, a proof with a step left out, a command that failed without its output saying why, and passes in a report where something failed outside of any test.

### What a test shows about a change

A test can pass and show nothing, because it passes without the change too. If the same test, with the same text, passed on the version before, the page says so by itself. Otherwise the tests are tried without the change: by itself for the changes of agents, once for each version on which nothing happened for two minutes, unless the repository's evidence settings turn that off (`tries_without`), and at any time for whoever can write and asks for it (`evidence.try_without`). The step that ran them runs once more on the code from before, with the test files of the change. It runs as a test, so nothing else starts because of it. A claim that rests only on tests that pass there as well does not count as good until someone accepts the match. Tests that stand between the code go with the code, so nothing is said about them.

### Without any set-up

If a step keeps no report, what its test programs printed is read when it ends: Node's test runner, Vitest, Jest, Mocha, Playwright, pytest, unittest, `go test`, `cargo test`, and RSpec. So the checks of an ordinary repository are evidence from the first run, with the log as their file.

This says less than a report can. Some of these name only files unless they are asked, and then the result stands for the whole file and says how to have each test named: `pytest -v`, `go test -v`, `vitest --reporter=verbose`, `jest --verbose`. A program counts only if it got to its closing lines, and a log over 4 MB is not read. If the command failed and no test did, passes are undecided.

The evidence of a change lists the tests that the change adds or alters, as `tests` in `evidence.view`, also when nobody linked them to a claim.

### From a workflow

A step says which files to keep and how to read them, and then only those count:

```toml
[[steps]]
id = "prove"
image = "ghcr.io/example/tla:1"
run = "tlc -config Till.cfg Till.tla > out/Till.txt; cp Till.cfg out/"
keep = [{ path = "out/*", format = "tlc", about = "model" }]
```

What the step kept is read when it ends, whether it succeeded or failed, and belongs to the commit it ran on. `about = "model"` says that it is not about the code itself. With `tlc`, the `.cfg` files go with the output of the same name. With `evidence`, every file that is not JSON goes with the JSON that names it. A file of any other format is one report.

Making evidence again starts its run again, on the same contents.

### Whose word counts

Evidence from a run counts by itself. Anything handed in is shown as reported, and counts only when the repository's evidence settings name who sent it. Naming a source accepts what it says against a claim too: a failure from it makes the claim fail. A failure from anyone else is shown as a report to look at, until someone with write access takes it as true.

A proof or check of a model counts for the product only when another check that ran ties the model to the code. Name that check in `tied_by` when you link the proof to its claim.

Someone who did not make the change, and did not link the check, accepts that the check states what the claim means. They can take that back. On a comparison of two branches nobody can accept anything, because a comparison does not say who made it.

## The evidence format

For any other tool, write one JSON file:

```json
{
  "evidence": 1,
  "tool": "our simulator",
  "version": "2.1",
  "results": [
    {
      "name": "no payment is charged twice",
      "kind": "simulation",
      "ended": "passed",
      "statement": "charges(order) <= 1, after every step",
      "cases": 400,
      "generated": "Random histories with lost replies",
      "seed": "0 to 399",
      "limits": ["60 steps in each history", "One currency"]
    }
  ]
}
```

| Field | |
|---|---|
| `name` | Stays the same from version to version. It is how a result is matched to its claim and to earlier results |
| `kind` | `theorem_prover`, `model_checker`, `property_test`, `model_based_test`, `simulation`, `fuzzing`, `test`, `coverage`, `mutation`, `static_check`, `security_scan`, `benchmark`, `video`, `screenshot`, `output`, `accessibility`, `document` |
| `ended` | `passed`, `failed`, or `undecided`, with the reason in `why` |
| `statement` | Exactly what was checked, in the tool's own language |
| `cases`, `states`, `seed`, `generated`, `limits` | What bounds the result |
| `partial` | `true` if it did not look at every case within its limits |
| `assumes` | `[{ "kind": "unproved_step" or "added_axiom" or "disabled_check" or "excluded_cases", "what": "…" }]` |
| `counterexample` | `{ "steps": [{ "action": "Take", "changes": [{ "name": "holder", "before": "a", "after": "b" }] }], "broke_at": 0, "replay": "…" }` |
| `measured` | `[{ "name": "time", "unit": "ms", "samples": [12.1, 12.4], "base": [11.9, 12.0] }]`, one sample for each repeat |
| `findings` | `[{ "rule": "…", "text": "…", "place": { "path": "a.rs", "line": 3 }, "serious": true }]` |
| `recording` | See below |

`coverage` beside `results` says which lines ran: `[{ "path": "a.rs", "test": "adds", "ran": [[1, 9]], "not_run": [[10, 12]] }]`.

A tool we do not know is taken to have tried cases, never to have proved something or looked at every case.

### Recordings

```json
{
  "name": "undo a ticket, after",
  "kind": "video",
  "ended": "passed",
  "recording": {
    "scene": "undo a ticket",
    "side": "after",
    "file": "after.mp4",
    "length": 42000,
    "chapters": [{ "at": 0, "text": "Sam closes a ticket" }, { "at": 18000, "text": "And takes it back" }],
    "captions": [{ "at": 1200, "text": "Sam presses Close" }],
    "account": "Sam closes a ticket. A message offers to undo it for 30 seconds. Sam presses Undo and the ticket is open again.",
    "script": "web/e2e/tickets.spec.ts"
  }
}
```

A before and an after with the same `scene` play side by side. If their captions have the same texts, they are kept in step by them, even when one is slower. `account` is for people who cannot see the video, and for agents. The server takes a still picture at the end of each caption, for `evidence.pictures`, so captions that say what happens are worth writing. Without captions it goes by chapters, and without those by time. For `output`, give `text` in place of `file`.

`scripts/record.sh` writes such a file beside each film in `evidence-out/films`. With `SIDE=before` it says that the film shows the version before a change.

## Your own view

A repository can show a tool's results, or a kind of evidence, in its own way. Put a page in `.forge/views` on the main branch, named after the tool or the kind: `speed-rs.html` for a tool called `speed.rs`, or `benchmark.html` for every benchmark. The tool wins. In the tool's name, everything but letters and digits becomes `-`. The page is at most 1 MB, with its scripts and styles inside.

It is shown in a frame that has no network, no address, no storage, and no access to the page around it. It says `parent.postMessage("ready", "*")` and then gets one message:

- `evidence`: the result, as `evidence.get` gives it.
- `files`: the files that belong to it, each with `name` and `bytes`. `bytes` is null if all of them together are over 50 MB.
- `dark`: whether the reader uses dark colors.

It can say how tall it wants to be with `parent.postMessage({ height: 400 }, "*")`. There is an example in `web/e2e/shop/before/.forge/views`.
