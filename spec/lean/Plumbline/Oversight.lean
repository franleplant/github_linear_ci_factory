import Plumbline.Access
import Plumbline.Life
/-!
# Rules have a person behind them, and flags are for people (FAC-28, FAC-30)

A rule is anything lasting that can refuse someone's action. Anyone, an agent
included, can propose one. It is in force only once a person who may set it has
agreed to exactly the text it has. A flag on a run is closed only by a person,
and policy can hold back what a flagged run made.

Who may propose is left to the code. So is what makes Plumbline raise a flag.
-/
namespace Plumbline.Oversight
open Access

/-- Who asks, at the moment of asking. -/
structure Who where
  id : Nat
  actor : Actor
  /-- Their access to what the rule or the flag is about. -/
  level : Option Level
  deriving DecidableEq, Repr

def Who.may (w : Who) (a : Action) : Bool := allowed ⟨w.actor, w.level, a, .api⟩

structure Proposal where
  rule : Nat
  /-- What the rule would say. `none` proposes to remove it. -/
  text : Option Nat
  by_ : Nat
  /-- How often the rule had changed when this was proposed. -/
  base : Nat
  deriving DecidableEq, Repr

structure Agreement where
  rule : Nat
  text : Option Nat
  who : Who
  proposedBy : Nat
  deriving DecidableEq, Repr

/-- What people did about a flag. -/
inductive Look where
  | harmless (who : Who)
  /-- It covers this version and every earlier one. -/
  | problem (who : Who) (upTo : Nat)
  /-- After a problem: this version is repaired, and may go out. -/
  | accepted (who : Who) (version : Nat)
  deriving DecidableEq, Repr

def Look.who : Look → Who
  | .harmless w | .problem w _ | .accepted w _ => w

structure Flag where
  /-- Every run involved. A flag is about work, which can be spread over runs. -/
  runs : List Nat
  /-- The latest first. Nothing is ever taken out. -/
  looks : List Look := []
  deriving DecidableEq, Repr

/-- Whether what people decided lets this version go out. Only acceptances since
the latest judgement count. -/
def lets (version : Nat) : List Look → Bool
  | [] | .problem _ _ :: _ => false
  | .harmless _ :: _ => true
  | .accepted _ v :: rest => v = version || lets version rest

/-- The latest judgement, leaving out what was accepted since. -/
def judged : List Look → Option Look
  | [] => none
  | .accepted _ _ :: rest => judged rest
  | l :: _ => some l

/-- The latest version that anyone ever judged a problem under this flag. -/
def covered : List Look → Nat
  | [] => 0
  | .problem _ upTo :: rest => max upTo (covered rest)
  | _ :: rest => covered rest

/-- Where the flag is in LIFE-10. -/
def place : List Look → Nat
  | [] => 0
  | .harmless _ :: _ => 1
  | .problem _ _ :: _ => 2
  | .accepted _ _ :: _ => 3

structure State where
  proposals : List Proposal := []
  /-- Every agreement ever given, the latest last. -/
  agreed : List Agreement := []
  /-- What each rule says now. `none` where there is no rule. -/
  inForce : Nat → Option Nat := fun _ => none
  flags : List Flag := []
  /-- Versions are numbered from 1 as they are made. -/
  newest : Nat := 0
  /-- Whether policy holds what flagged runs made. -/
  hold : Bool := false
  /-- Whether policy wants someone other than a sponsor to look at flags. -/
  other : Bool := false

inductive Cmd where
  | propose (rule : Nat) (text : Option Nat) (reason : Bool)
  | amend (proposal : Nat) (text : Option Nat)
  /-- `text` is what the person was shown. -/
  | agree (proposal : Nat) (text : Option Nat)
  /-- A new version of some work exists. -/
  | make
  /-- Plumbline saw something in its own record of these runs. -/
  | raise (runs : List Nat)
  /-- Also for changing the outcome later. `problem` names the latest version that
  is one, or nothing if all is harmless. `sponsor`: they sponsor an agent involved. -/
  | close (flag : Nat) (problem : Option Nat) (sponsor reason : Bool)
  | accept (flag version : Nat) (sponsor : Bool)
  /-- These two are rules as well. Here a person proposes and agrees at once. -/
  | setHold (on : Bool)
  | setOther (on : Bool)
  /-- Merge, deploy or send out a version that these runs had a part in. -/
  | release (version : Nat) (runs : List Nat)
  deriving DecidableEq, Repr

inductive Refusal where
  | unknown | noReason | notAllowed | textChanged | outOfDate | noMove | noVersion | held
  deriving DecidableEq, Repr

def changes (s : State) (rule : Nat) : Nat := s.agreed.countP (·.rule = rule)

/-- Whether a flag holds back this version, which these runs had a part in. -/
def heldBy (s : State) (version : Nat) (runs : List Nat) : Bool :=
  s.flags.any fun f => !lets version f.looks && f.runs.any runs.contains

/-- FAC-30: a person, who sponsors an agent involved or has manage access. -/
def mayLook (s : State) (w : Who) (sponsor : Bool) : Bool :=
  w.actor = .person && if s.other then !sponsor && w.may .closeFlag else sponsor || w.may .closeFlag

def step (s : State) (w : Who) : Cmd → Except Refusal State
  | .propose rule text reason =>
    if !reason then .error .noReason
    else .ok { s with proposals := s.proposals ++ [⟨rule, text, w.id, changes s rule⟩] }
  | .amend n text =>
    match s.proposals[n]? with
    | none => .error .unknown
    | some p => .ok { s with proposals := s.proposals.set n { p with text, by_ := w.id } }
  | .agree n text =>
    match s.proposals[n]? with
    | none => .error .unknown
    | some p =>
      if !w.may .changePolicy then .error .notAllowed
      else if p.text ≠ text then .error .textChanged
      else if p.base ≠ changes s p.rule then .error .outOfDate
      else .ok { s with
        agreed := s.agreed ++ [⟨p.rule, text, w, p.by_⟩]
        inForce := fun r => if r = p.rule then text else s.inForce r }
  | .make => .ok { s with newest := s.newest + 1 }
  | .raise runs => .ok { s with flags := s.flags ++ [{ runs }] }
  | .close n problem sponsor reason =>
    match s.flags[n]? with
    | none => .error .unknown
    | some f =>
      if !mayLook s w sponsor then .error .notAllowed
      else if !reason then .error .noReason
      else if !Life.flag.allows (place f.looks) (if problem.isSome then 2 else 1) then .error .noMove
      else if problem.any (s.newest < ·) then .error .noVersion
      else .ok { s with
        flags := s.flags.set n
          { f with looks := (match problem with | none => .harmless w | some v => .problem w v) :: f.looks } }
  | .accept n version sponsor =>
    match s.flags[n]? with
    | none => .error .unknown
    | some f =>
      if !mayLook s w sponsor then .error .notAllowed
      else if !Life.flag.allows (place f.looks) 3 then .error .noMove
      else if version ≤ covered f.looks || s.newest < version then .error .noVersion
      else .ok { s with flags := s.flags.set n { f with looks := .accepted w version :: f.looks } }
  | .setHold on => if !w.may .changePolicy then .error .notAllowed else .ok { s with hold := on }
  | .setOther on => if !w.may .changePolicy then .error .notAllowed else .ok { s with other := on }
  | .release version runs => if s.hold && heldBy s version runs then .error .held else .ok s

inductive Reachable : State → Prop where
  | init : Reachable {}
  | step {s s'} (w : Who) (c : Cmd) : Reachable s → step s w c = .ok s' → Reachable s'

theorem may_policy {w : Who} (h : w.may .changePolicy = true) : w.actor = .person ∧ w.level = some .manage := by
  obtain ⟨_, a, l⟩ := w
  cases a <;> cases l <;> simp_all [Who.may, allowed, Action.needs, Action.personOnly]
  rename_i l; cases l <;> simp_all [Level.rank]

theorem mayLook_person {s : State} {w : Who} {sponsor : Bool} (h : ¬(!mayLook s w sponsor) = true) :
    w.actor = .person := by simp_all [mayLook]

/-- FAC-28: every rule in force says exactly what a person with manage access
agreed to, whoever proposed it. -/
theorem person_behind {s : State} (h : Reachable s) {rule text : Nat} (hr : s.inForce rule = some text) :
    ∃ a ∈ s.agreed, a.rule = rule ∧ a.text = some text ∧ a.who.actor = .person ∧ a.who.level = some .manage := by
  induction h with
  | init => cases hr
  | step w c _ hs ih =>
    cases c <;> simp only [step] at hs <;> repeat' split at hs
    all_goals first
      | (cases hs; done)
      | (cases hs; exact ih hr)
      | skip
    rename_i p _ hm _ _
    cases hs
    simp only at hr
    split at hr
    · rename_i he
      have := may_policy (by simpa using hm)
      exact ⟨_, List.mem_append_right _ (List.mem_singleton.2 rfl), he.symm, hr, this.1, this.2⟩
    · obtain ⟨a, ha, h'⟩ := ih hr
      exact ⟨a, List.mem_append_left _ ha, h'⟩

/-- FAC-28: nothing an agent does changes what is in force, whether results
are held, or who may look at flags. A proposal binds nobody. -/
theorem agent_binds_nobody {s s' : State} {w : Who} {c : Cmd} (hs : step s w c = .ok s')
    (hw : w.actor = .program) : s'.inForce = s.inForce ∧ s'.hold = s.hold ∧ s'.other = s.other := by
  have hno : w.may .changePolicy = false := by
    cases h : w.may .changePolicy with
    | false => rfl
    | true => have := (may_policy h).1; rw [hw] at this; cases this
  cases c <;> simp only [step, hno] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; exact ⟨rfl, rfl, rfl⟩)
    | simp_all

/-- FAC-30: a flag never disappears and what was done about it is never erased.
Only a person adds to it. -/
theorem flag_stays {s s' : State} {w : Who} {c : Cmd} (hs : step s w c = .ok s') {n : Nat} {f : Flag}
    (hf : s.flags[n]? = some f) :
    s'.flags[n]? = some f ∨
      (w.actor = .person ∧ ∃ l : Look, l.who = w ∧ s'.flags[n]? = some { f with looks := l :: f.looks }) := by
  have at_ : ∀ {m : Nat} {g : Flag} {l : Look}, s.flags[m]? = some g → l.who = w → w.actor = .person →
      (s.flags.set m { g with looks := l :: g.looks })[n]? = some f ∨ (w.actor = .person ∧ ∃ k : Look, k.who = w ∧
        (s.flags.set m { g with looks := l :: g.looks })[n]? = some { f with looks := k :: f.looks }) := by
    intro m g l hg hl hw
    by_cases h : m = n
    · subst h
      rw [hf] at hg
      cases hg
      exact Or.inr ⟨hw, l, hl, by simp [(List.getElem?_eq_some_iff.1 hf).1]⟩
    · exact Or.inl (by simp [h, hf])
  cases c <;> simp only [step] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; exact Or.inl hf)
    | (cases hs
       have := (List.getElem?_eq_some_iff.1 hf).1
       refine Or.inl ?_
       rw [List.getElem?_append_left this, hf]; done)
    | (cases hs
       have hw := mayLook_person (by assumption)
       exact at_ (by assumption) (by first | rfl | (split <;> rfl)) hw)

/-- FAC-30: no agent can close or hide a flag, or change what was decided. -/
theorem agent_keeps_flags {s s' : State} {w : Who} {c : Cmd} (hs : step s w c = .ok s')
    (hw : w.actor = .program) {n : Nat} {f : Flag} (hf : s.flags[n]? = some f) : s'.flags[n]? = some f := by
  rcases flag_stays hs hf with h | ⟨h, _⟩
  · exact h
  · rw [hw] at h; cases h

/-- FAC-30: whatever was decided about a flag, a person decided it. -/
theorem looked_by_person {s : State} (h : Reachable s) :
    ∀ f ∈ s.flags, ∀ l ∈ f.looks, l.who.actor = .person := by
  induction h with
  | init => intro f hf; cases hf
  | @step s s' w c _ hs ih =>
    have old : ∀ {f}, f ∈ s.flags → ∀ l ∈ f.looks, l.who.actor = .person := fun hf => ih _ hf
    have at_ : ∀ {m : Nat} {g : Flag} {l : Look}, s.flags[m]? = some g → l.who = w → w.actor = .person →
        ∀ f ∈ s.flags.set m { g with looks := l :: g.looks }, ∀ l ∈ f.looks, l.who.actor = .person := by
      intro m g l hg hl hw f hf k hk
      rcases List.mem_or_eq_of_mem_set hf with hf | rfl
      · exact old hf k hk
      · rcases List.mem_cons.1 hk with rfl | hk
        · rw [hl]; exact hw
        · exact old (List.mem_of_getElem? hg) k hk
    cases c <;> simp only [step] at hs <;> repeat' split at hs
    all_goals first
      | (cases hs; done)
      | (cases hs; exact ih)
      | (cases hs
         intro f hf
         rcases List.mem_append.1 hf with hf | hf
         · exact old hf
         · rw [List.mem_singleton.1 hf]; intro l hl; cases hl)
      | (cases hs
         have hw := mayLook_person (by assumption)
         exact at_ (by assumption) (by first | rfl | (split <;> rfl)) hw)

/-- FAC-30: while policy holds results, a version goes out only if every flag on
a run that had a part in it was closed as harmless, or this version was accepted
after the flag was closed as a problem. -/
theorem held_back {s s' : State} {w : Who} {version : Nat} {runs : List Nat}
    (hs : step s w (.release version runs) = .ok s') (hh : s.hold = true) {f : Flag} (hf : f ∈ s.flags)
    {r : Nat} (hr : r ∈ f.runs) (hin : r ∈ runs) : lets version f.looks = true := by
  simp only [step, hh, Bool.true_and] at hs
  split at hs
  · cases hs
  · rename_i hn
    simp only [heldBy, List.any_eq_true, not_exists, not_and, Bool.and_eq_true] at hn
    cases hl : lets version f.looks with
    | true => rfl
    | false => exact absurd (hn f hf (by simp [hl])) (by simpa using ⟨r, hr, hin⟩)

/-- Only what no earlier problem covers is accepted. -/
def Tidy : List Look → Prop
  | [] => True
  | .accepted _ v :: rest => covered rest < v ∧ Tidy rest
  | _ :: rest => Tidy rest

theorem tidy {s : State} (h : Reachable s) : ∀ f ∈ s.flags, Tidy f.looks := by
  induction h with
  | init => intro f hf; cases hf
  | @step s s' w c _ hs ih =>
    have at_ : ∀ {m : Nat} {g : Flag} {l : Look}, s.flags[m]? = some g → (Tidy g.looks → Tidy (l :: g.looks)) →
        ∀ f ∈ s.flags.set m { g with looks := l :: g.looks }, Tidy f.looks := by
      intro m g l hg ht f hf
      rcases List.mem_or_eq_of_mem_set hf with hf | rfl
      · exact ih f hf
      · exact ht (ih g (List.mem_of_getElem? hg))
    cases c <;> simp only [step] at hs <;> repeat' split at hs
    all_goals first
      | (cases hs; done)
      | (cases hs; exact ih)
      | (cases hs
         intro f hf
         rcases List.mem_append.1 hf with hf | hf
         · exact ih f hf
         · rw [List.mem_singleton.1 hf]; trivial)
      | (cases hs; exact at_ (by assumption) id)
      | (rename_i hv
         cases hs
         simp only [Bool.or_eq_true, decide_eq_true_eq, not_or, Nat.not_le] at hv
         exact at_ (by assumption) fun ht => ⟨hv.1, ht⟩)

theorem covered_of_mem {who : Who} {v : Nat} : ∀ {looks}, .problem who v ∈ looks → v ≤ covered looks
  | l :: rest, h => by
    rcases List.mem_cons.1 h with rfl | h
    · exact Nat.le_max_left ..
    · have := covered_of_mem h
      cases l <;> simp only [covered] <;> omega

theorem covered_not_let {v : Nat} : ∀ {looks}, Tidy looks → v ≤ covered looks → lets v looks = true →
    ∃ w, judged looks = some (.harmless w)
  | [], _, _, hl => by simp [lets] at hl
  | .harmless w :: _, _, _, _ => ⟨w, rfl⟩
  | .problem _ _ :: _, _, _, hl => by simp [lets] at hl
  | .accepted _ u :: rest, t, hv, hl => by
    simp only [covered] at hv
    simp only [lets, Bool.or_eq_true, decide_eq_true_eq] at hl
    rcases hl with rfl | hl
    · have := t.1; omega
    · exact covered_not_let (looks := rest) t.2 hv hl

/-- LIFE-10: while policy holds results, a version that a person judged a
problem, or an earlier one, goes out only if a person has since judged that flag
harmless. It does not matter how many flags there are, or how often they went
from problem to repaired and back. -/
theorem bad_version_waits {s s' : State} {w who : Who} {version upTo : Nat} {runs : List Nat}
    (h : Reachable s) (hs : step s w (.release version runs) = .ok s') (hh : s.hold = true) {f : Flag}
    (hf : f ∈ s.flags) {r : Nat} (hr : r ∈ f.runs) (hin : r ∈ runs) (hp : .problem who upTo ∈ f.looks)
    (hv : version ≤ upTo) : ∃ p, judged f.looks = some (.harmless p) :=
  covered_not_let (tidy h f hf) (Nat.le_trans hv (covered_of_mem hp)) (held_back hs hh hf hr hin)

/-! ## Examples, so that the rules above are not true only of nothing -/

def run (cs : List (Who × Cmd)) : Except Refusal State := cs.foldlM (fun s (w, c) => step s w c) {}

def refused : Except Refusal State → Option Refusal
  | .ok _ => none
  | .error r => some r

def says (rule : Nat) : Except Refusal State → Option Nat
  | .ok s => s.inForce rule
  | .error _ => none

def agent : Who := ⟨1, .program, some .manage⟩
def ana : Who := ⟨2, .person, some .manage⟩
def bo : Who := ⟨3, .person, some .write⟩

def proposed : List (Who × Cmd) := [(agent, .propose 1 (some 10) true)]
#guard says 1 (run proposed) = none
#guard refused (run (proposed ++ [(agent, .agree 0 (some 10))])) = some .notAllowed
#guard refused (run (proposed ++ [(bo, .agree 0 (some 10))])) = some .notAllowed
#guard says 1 (run (proposed ++ [(ana, .agree 0 (some 10))])) = some 10
-- The text changed after Ana read it.
#guard refused (run (proposed ++ [(agent, .amend 0 (some 11)), (ana, .agree 0 (some 10))])) = some .textChanged
-- Proposed against an earlier rule, so agreeing would undo a change nobody saw.
#guard refused (run (proposed ++ [(bo, .propose 1 (some 12) true), (ana, .agree 1 (some 12)),
  (ana, .agree 0 (some 10))])) = some .outOfDate
-- An agent cannot loosen a rule either.
#guard says 1 (run (proposed ++ [(ana, .agree 0 (some 10)), (agent, .propose 1 none true),
  (agent, .amend 0 none)])) = some 10

-- Runs 7 and 8 did the work that was flagged. Bo sponsors the agent.
def flagged : List (Who × Cmd) := [(ana, .setHold true), (agent, .raise [7, 8])]
def out (v : Nat) (runs : List Nat) : Who × Cmd := (agent, .release v runs)
#guard refused (run (flagged ++ [out 1 [6, 8]])) = some .held
#guard refused (run (flagged ++ [out 1 [6]])) = none
#guard refused (run (flagged ++ [(agent, .close 0 none true true)])) = some .notAllowed
#guard refused (run (flagged ++ [(bo, .close 0 none false true)])) = some .notAllowed
#guard refused (run (flagged ++ [(bo, .close 0 none true false)])) = some .noReason
#guard refused (run (flagged ++ [(agent, .setHold false)])) = some .notAllowed
#guard refused (run (flagged ++ [(bo, .close 0 none true true), out 1 [7]])) = none
-- Closed as a problem: only the version that a person accepted goes out.
def bad : List (Who × Cmd) := [(agent, .make)] ++ flagged ++ [(ana, .close 0 (some 1) false true), (agent, .make)]
def fixed : List (Who × Cmd) := bad ++ [(ana, .accept 0 2 false)]
#guard refused (run (bad ++ [out 1 [7]])) = some .held
#guard refused (run (bad ++ [out 2 [7]])) = some .held
#guard refused (run (bad ++ [(agent, .accept 0 2 true)])) = some .notAllowed
#guard refused (run (fixed ++ [out 1 [7]])) = some .held
#guard refused (run (fixed ++ [out 2 [7]])) = none
#guard refused (run (flagged ++ [(ana, .accept 0 2 false)])) = some .noMove
-- The version that was the problem is no repair, and one that does not exist is none either.
#guard refused (run (bad ++ [(ana, .accept 0 1 false)])) = some .noVersion
#guard refused (run (bad ++ [(ana, .accept 0 3 false)])) = some .noVersion
-- The next version is held until it is accepted too. The one before it still goes out.
#guard refused (run (fixed ++ [(agent, .make), out 3 [7]])) = some .held
#guard refused (run (fixed ++ [(agent, .make), (ana, .accept 0 3 false), out 3 [7], out 2 [7]])) = none
-- The repair did not work. Version 2 cannot be accepted again.
#guard refused (run (fixed ++ [(ana, .close 0 (some 2) false true), out 2 [7]])) = some .held
#guard refused (run (fixed ++ [(ana, .close 0 (some 2) false true), (ana, .accept 0 2 false)])) = some .noVersion
-- A judgement about version 1 alone. Version 3 was there already, and can be the repair.
#guard refused (run (fixed ++ [(agent, .make), (ana, .close 0 (some 1) false true), (ana, .accept 0 3 false),
  out 3 [7]])) = none
-- Judging version 1 again does not bring back version 2, which was judged before.
#guard refused (run (fixed ++ [(ana, .close 0 (some 2) false true), (agent, .make), (ana, .accept 0 3 false),
  (ana, .close 0 (some 1) false true), (ana, .accept 0 2 false)])) = some .noVersion
#guard refused (run (fixed ++ [(ana, .close 0 (some 3) false true)])) = some .noVersion
-- From repaired, a person first says that it was a problem after all.
#guard refused (run (fixed ++ [(ana, .close 0 none false true)])) = some .noMove
#guard refused (run (bad ++ [(ana, .close 0 none false true), out 1 [7]])) = none
-- Two flags on the same runs: one is repaired, the other still holds.
#guard refused (run (fixed ++ [(agent, .raise [8]), out 2 [7, 8]])) = some .held
#guard refused (run (fixed ++ [(agent, .raise [8]), (ana, .close 1 none false true), out 2 [7, 8]])) = none
#guard refused (run (fixed ++ [(agent, .raise [8]), (ana, .close 1 none false true), out 1 [7, 8]])) = some .held
-- Flagged again after the first flag was closed.
#guard refused (run (flagged ++ [(bo, .close 0 none true true), (agent, .raise [7]), out 1 [7]])) = some .held
-- Policy asks for someone other than a sponsor, even one with manage access.
#guard refused (run (flagged ++ [(ana, .setOther true), (bo, .close 0 none true true)])) = some .notAllowed
#guard refused (run (flagged ++ [(ana, .setOther true), (ana, .close 0 none true true)])) = some .notAllowed
#guard refused (run (flagged ++ [(ana, .setOther true), (ana, .close 0 none false true)])) = none

end Plumbline.Oversight
