/-!
# Whose wish a run serves (G17, NAV-15)

Every run records what started it. Following that leads, in finitely many steps,
to one person: whoever asked, or whoever was accountable at that moment.
-/
namespace Plumbline.Origins

inductive Origin where
  /-- A person's own request. -/
  | asked (person : Nat)
  /-- A workflow, or a standing request (FAC-31), and its accountable owner then. -/
  | owned (source owner : Nat)
  /-- An outside agent (FAC-4), and its sponsor then. Marked as not a person's
  own request. -/
  | outside (agent sponsor : Nat)
  /-- An agent or a workflow in an earlier run passed work on. -/
  | passed (run : Nat)
  deriving DecidableEq, Repr

structure State where
  /-- Only ever added to. -/
  runs : List Origin := []
  isPerson : Nat → Bool
  /-- Who is accountable for a workflow, a standing request, or an outside agent
  now. `none` after they left (ACC-5). -/
  owner : Nat → Option Nat

inductive Cmd where
  | ask (person : Nat)
  | trigger (source : Nat)
  | enter (agent : Nat)
  | pass (run : Nat)
  /-- Someone takes over, or leaves. -/
  | own (source : Nat) (owner : Option Nat)

inductive Refusal where
  | notPerson | noOwner | noRun
  deriving DecidableEq, Repr

def add (s : State) (o : Origin) : State := { s with runs := s.runs ++ [o] }

def step (s : State) : Cmd → Except Refusal State
  | .ask p => if s.isPerson p then .ok (add s (.asked p)) else .error .notPerson
  | .trigger w => match s.owner w with
    | none => .error .noOwner
    | some p => .ok (add s (.owned w p))
  | .enter a => match s.owner a with
    | none => .error .noOwner
    | some p => .ok (add s (.outside a p))
  | .pass r => if r < s.runs.length then .ok (add s (.passed r)) else .error .noRun
  | .own w o =>
    if o.all s.isPerson then .ok { s with owner := fun v => if v = w then o else s.owner v } else .error .notPerson

inductive Reachable : State → Prop where
  | init {isPerson} : Reachable { isPerson, owner := fun _ => none }
  | step {s s'} (c : Cmd) : Reachable s → step s c = .ok s' → Reachable s'

/-- Following what started run `n` leads to `p`. -/
inductive LeadsTo (runs : List Origin) : Nat → Nat → Prop where
  | asked {n p} : runs[n]? = some (.asked p) → LeadsTo runs n p
  | owned {n w p} : runs[n]? = some (.owned w p) → LeadsTo runs n p
  | outside {n a p} : runs[n]? = some (.outside a p) → LeadsTo runs n p
  | passed {n m p} : runs[n]? = some (.passed m) → LeadsTo runs m p → LeadsTo runs n p

/-- What a run leads to does not change when there are more runs. -/
theorem LeadsTo.stays {runs more : List Origin} {n p : Nat} (h : LeadsTo runs n p) :
    LeadsTo (runs ++ more) n p := by
  have at_ : ∀ {n o}, runs[n]? = some o → (runs ++ more)[n]? = some o := fun h => by
    rw [List.getElem?_append_left (List.getElem?_eq_some_iff.1 h).1, h]
  induction h with
  | asked h => exact .asked (at_ h)
  | owned h => exact .owned (at_ h)
  | outside h => exact .outside (at_ h)
  | passed h _ ih => exact .passed (at_ h) ih

theorem LeadsTo.one {runs : List Origin} {n p q : Nat} (h : LeadsTo runs n p) (h' : LeadsTo runs n q) :
    p = q := by
  induction h with
  | asked h | owned h | outside h => cases h' <;> simp_all
  | passed h _ ih => cases h' <;> simp_all

/-- G17: every run leads to a person, however often the work was passed on, and
also after an owner has left. By `LeadsTo.one` there is only one such person. -/
theorem every_run_traced {s : State} (h : Reachable s) :
    ∀ n < s.runs.length, ∃ p, s.isPerson p = true ∧ LeadsTo s.runs n p := by
  suffices (∀ w p, s.owner w = some p → s.isPerson p = true) ∧
      ∀ n < s.runs.length, ∃ p, s.isPerson p = true ∧ LeadsTo s.runs n p from this.2
  induction h with
  | init => exact ⟨by simp, by simp⟩
  | @step s s' c _ hs ih =>
    obtain ⟨io, ir⟩ := ih
    have new : ∀ o, (∃ p, s.isPerson p = true ∧ LeadsTo (s.runs ++ [o]) s.runs.length p) →
        ∀ n < (add s o).runs.length, ∃ p, (add s o).isPerson p = true ∧ LeadsTo (add s o).runs n p := by
      intro o ho n hn
      simp only [add, List.length_append, List.length_singleton] at hn ⊢
      by_cases he : n = s.runs.length
      · subst he; exact ho
      · obtain ⟨p, hp, hl⟩ := ir n (by omega)
        exact ⟨p, hp, hl.stays⟩
    cases c <;> simp only [step] at hs <;> split at hs <;> cases hs
    · rename_i p hp
      exact ⟨io, new _ ⟨p, hp, .asked (by simp)⟩⟩
    · rename_i w _ p hp
      exact ⟨io, new _ ⟨p, io _ _ hp, .owned (w := w) (by simp)⟩⟩
    · rename_i a _ p hp
      exact ⟨io, new _ ⟨p, io _ _ hp, .outside (a := a) (by simp)⟩⟩
    · rename_i r hr
      obtain ⟨p, hp, hl⟩ := ir r hr
      exact ⟨io, new _ ⟨p, hp, .passed (by simp) hl.stays⟩⟩
    · rename_i w o ho
      refine ⟨fun v p hv => ?_, ir⟩
      simp only at hv
      split at hv
      · subst hv; simpa using ho
      · exact io v p hv

/-! ## Examples -/

def run (cs : List Cmd) : Except Refusal State :=
  cs.foldlM step { isPerson := (· < 10), owner := fun _ => none }

def refused : Except Refusal State → Option Refusal
  | .ok _ => none
  | .error r => some r

-- Person 1 owns workflow 20. It starts a run, which passes work on twice. Then they leave.
#guard refused (run [.own 20 (some 1), .trigger 20, .pass 0, .pass 1, .own 20 none, .pass 2]) = none
#guard refused (run [.own 20 (some 1), .own 20 none, .trigger 20]) = some .noOwner
#guard refused (run [.ask 11]) = some .notPerson
#guard refused (run [.own 20 (some 11)]) = some .notPerson
#guard refused (run [.pass 0]) = some .noRun

end Plumbline.Origins
