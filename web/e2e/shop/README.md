# The shop

A small repository for scripts and films about evidence. It is real: `make.sh` runs Lean, TLC, Kani,
cargo test, coverage and a browser on it, and what they printed is in `evidence/`.

| | |
|---|---|
| `before/` | The main branch. A customer gets a whole order back, or nothing |
| `first/` | What the branch changes at first. A part can be given back, and two clerks at once give back too much |
| `second/` | What it changes after that. The till reads and writes in one step |

`first/` and `second/` hold only the files that differ.
