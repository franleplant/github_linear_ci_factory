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
| Coverage | LCOV, Cobertura, Go coverage profiles | `lcov`, `cobertura`, `go_cover` | Tested |
| Mutation testing | Stryker, and others with its report format | `mutation` | Tested |
| Type and static checks, security scans | Anything that writes SARIF, such as Ruff, ESLint, Clippy, CodeQL, and Semgrep | `sarif` | Tested |
| Benchmark | go test -bench, pytest-benchmark, hyperfine | `go_bench`, `pytest_benchmark`, `hyperfine` | Tested |
| Accessibility | axe | `axe` | Tested |
| Model-based test, simulation, fuzzing | Any, through our format | `evidence` | Tested |
| Video, screenshot, output of a command or an API | Any, through our format | `evidence` | Demonstrated |
| Document | Any, through our format | `evidence` | Asserted |

Jqwik and Plausible are read by the words they document. The others are tested on output of the real tool, which is in `crates/evidence/tests/real`.

### What to run

- **Lean:** a file with `#check name` and `#print axioms name` for each theorem. Only what `#print axioms` lists counts, because only that shows a `sorry` anywhere below the theorem. Any axiom besides Lean's three standard ones is shown as an assumption, and `native_decide` is one.
- **TLC:** hand in the `.cfg` file beside the output. It names the properties, which become one result each, and the constants, which are the limits.
- **Kani:** add `-Z concrete-playback --concrete-playback=print` to get the failing values as a test. A harness whose unwinding limit is too small is undecided, not failed. One with a `cover` that is never reached is undecided too, because it may have checked nothing.

### What never counts as a pass

Output that is cut off or damaged, a skipped test, a check that looked at no cases, a proof with a step left out, a command that failed without its output saying why, and passes in a report where something failed outside of any test.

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

A before and an after with the same `scene` play side by side. If their captions have the same texts, they are kept in step by them, even when one is slower. `account` is for people who cannot see the video, and for agents. For `output`, give `text` in place of `file`.
