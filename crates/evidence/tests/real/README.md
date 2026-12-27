# What the tools really printed

Each file is the output of a real run, so that adapters are tested against the tools and not
against what we remember of them. Lists of samples and findings were shortened. Paths are as they were.

| Files | Tool | What was checked |
|---|---|---|
| `lean.*` | Lean 4.37.1 | A proof, one with `sorry`, one on an added axiom, one by `native_decide`, a name that does not exist |
| `tlc-*` | TLC 2.19 | A lock that works, one that lets two in, one that lets someone wait forever, random behaviors, a file that did not parse |
| `kani*` | Kani 0.69.0 | A bound that holds, one that does not, limits that are too small |
| `cargo-test.txt` | cargo 1.97, proptest 1.12, quickcheck 1.1 | A total that can be negative |
| `cargo-proptest.txt` | proptest 1.12 | The same, where proptest can write the case to a file |
| `pytest*`, `cobertura.xml` | pytest, Hypothesis, coverage.py, pytest-benchmark | The same |
| `node*`, `vitest*` | Node 22, Vitest 5, fast-check | The same. In `*-outside.xml` the test forgot to wait for the property, and so passed |
| `go*` | Go, rapid | The same |
| `stryker.json` | Stryker | A function with one weak test |
| `film.json` | `scripts/record.sh` | One of our own films |
| `printed/*` | Node 22, Vitest 5, Jest, Mocha, Playwright 1.65, pytest 9, unittest, Go 1.27, RSpec | A cart with one test that fails and one that is skipped, printed as each does by itself in a workflow (`CI=true`), and with each test named (`-v`) |
| `ruff.sarif` | Ruff | A file with several problems |

The texts that keep a failing case were tried by hand: Hypothesis 6 and fast-check 5 each failed on
exactly that case with nothing else to try. With the line for proptest 1.12 and the file for rapid 1.3
in place, the first case that each tried was the kept one.
