import Lean
import Plumbline
/-!
Fails if anything proved here rests on `sorry`, on an axiom of our own, or on
the compiler (`native_decide`). Prints the name of every theorem, which
`spec/trace.py` compares with `spec/trace.json`.
-/
open Lean Elab Command

run_cmd do
  let env ← getEnv
  let trusted := [``propext, ``Classical.choice, ``Quot.sound]
  let mut names := #[]
  for (name, info) in env.constants.toList do
    let some i := env.getModuleIdxFor? name | continue
    unless (`Plumbline).isPrefixOf env.header.moduleNames[i.toNat]! do continue
    for a in ← liftCoreM (collectAxioms name) do
      unless trusted.contains a do throwError "{name} rests on {a}"
    if info matches .thmInfo _ then
      unless name.isInternalDetail do names := names.push name.toString
  for n in names.qsort (· < ·) do IO.println s!"theorem {n}"
