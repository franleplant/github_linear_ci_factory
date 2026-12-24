/-!
# Pausing agents (LIFE-8, ACC-5, CODE-18)

An agent is paused while it has a cause of its own, or while one has it that
counts for it (CODE-18), directly or through others. An agent that changed
itself counts for itself, and two can count for each other. So a pause that was
only passed on is never a cause.
-/
namespace Plumbline.Pauses

inductive Cause where
  /-- By hand, or a loss of freedom that only a person gives back (FAC-35). -/
  | person (id : Nat)
  /-- Its budget, or its sponsor who left. -/
  | system (what : Nat)
  /-- It is retired or removed, and never comes back. -/
  | retired
  deriving DecidableEq, Repr

structure State where
  /-- Which agents count for each. -/
  counts : Nat → List Nat
  /-- All that hold it, each noted also when it is paused already. -/
  causes : Nat → List Cause

inductive Paused (s : State) : Nat → Prop where
  | own {d c} : c ∈ s.causes d → Paused s d
  | passed {d a} : a ∈ s.counts d → Paused s a → Paused s d

/-- `a` is `d`, or counts for it directly or through others. -/
inductive Behind (s : State) (d : Nat) : Nat → Prop where
  | self : Behind s d d
  | next {a b} : Behind s d a → b ∈ s.counts a → Behind s d b

theorem Behind.front {s : State} {d a b : Nat} (ha : a ∈ s.counts d) (h : Behind s a b) : Behind s d b := by
  induction h with
  | self => exact .next .self ha
  | next _ hb ih => exact .next ih hb

/-- LIFE-8: an agent is paused exactly while someone or something still holds it
or an agent behind it. When all of those are gone it goes on, also where agents
count for themselves or for each other. -/
theorem paused_iff {s : State} {d : Nat} : Paused s d ↔ ∃ a, Behind s d a ∧ s.causes a ≠ [] := by
  constructor
  · intro h
    induction h with
    | own hc => exact ⟨_, .self, List.ne_nil_of_mem hc⟩
    | passed ha _ ih =>
      obtain ⟨b, hb, hc⟩ := ih
      exact ⟨b, hb.front ha, hc⟩
  · rintro ⟨a, hb, hc⟩
    obtain ⟨c, hc⟩ := List.exists_mem_of_ne_nil _ hc
    have : ∀ {b}, Behind s d b → Paused s b → Paused s d := by
      intro b hb
      induction hb with
      | self => exact id
      | next _ hm ih => exact fun h => ih (.passed hm h)
    exact this hb (.own hc)

inductive Ev where
  | hold (d : Nat) (c : Cause)
  /-- `person`: a person lifts it, with their own sign-in. -/
  | lift (d : Nat) (c : Cause) (person : Bool)
  /-- A person takes it over, so the agents before that no longer count. -/
  | takeOver (d : Nat)
  deriving DecidableEq, Repr

def step (s : State) : Ev → State
  | .hold d c => { s with causes := fun e => if e = d then c :: s.causes e else s.causes e }
  | .lift d c person =>
    let may := match c with
      | .person _ => person
      | .system _ => true
      | .retired => false
    if may then { s with causes := fun e => if e = d then (s.causes e).filter (· ≠ c) else s.causes e } else s
  | .takeOver d => { s with counts := fun e => if e = d then [] else s.counts e }

/-- LIFE-8: an agent that a person paused stays paused, whatever the system or
other agents do, until a person lifts it. -/
theorem person_pause_stays {s : State} {d p : Nat} (h : .person p ∈ s.causes d) {es : List Ev}
    (hn : ∀ e ∈ es, ∀ d c, e ≠ .lift d c true) : Paused (es.foldl step s) d := by
  suffices .person p ∈ (es.foldl step s).causes d from .own this
  induction es generalizing s with
  | nil => exact h
  | cons e es ih =>
    refine ih ?_ fun e he => hn e (List.mem_cons_of_mem _ he)
    cases e with
    | hold e c => simp only [step]; split <;> simp [h]
    | lift e c person =>
      have hp : person = false := by
        cases person with
        | false => rfl
        | true => exact absurd rfl (hn _ (List.mem_cons_self ..) e c)
      subst hp
      cases c <;> simp only [step]
      · exact h
      · simp only [ite_true]
        split <;> simp [h]
      · exact h
    | takeOver => exact h

/-- CODE-18: what a retired agent counts for stays paused until a person takes it
over. -/
theorem retired_holds {s : State} {a d : Nat} (h : .retired ∈ s.causes a) (hc : a ∈ s.counts d) {es : List Ev}
    (hn : .takeOver d ∉ es) : Paused (es.foldl step s) d := by
  suffices .retired ∈ (es.foldl step s).causes a ∧ a ∈ (es.foldl step s).counts d from
    .passed this.2 (.own this.1)
  induction es generalizing s with
  | nil => exact ⟨h, hc⟩
  | cons e es ih =>
    simp only [List.mem_cons, not_or] at hn
    have : .retired ∈ (step s e).causes a ∧ a ∈ (step s e).counts d := by
      cases e with
      | hold b c => exact ⟨by simp only [step]; split <;> simp [h], hc⟩
      | lift b c person =>
        cases c <;> cases person <;> simp only [step, Bool.false_eq_true, ite_true, ite_false] <;>
          first
            | exact ⟨h, hc⟩
            | exact ⟨by split <;> simp [h], hc⟩
      | takeOver b =>
        have : d ≠ b := fun he => hn.1 (by rw [he])
        exact ⟨h, by simp [step, this, hc]⟩
    exact ih this.1 this.2 hn.2

/-! ## Why a pause that was passed on is not a cause

Here each agent has a mark, set while one that counts for it is marked. Agent 1
counts for itself. A person paused it and lifted that again. -/

/-- Take the mark off `d` if nothing holds it and nobody who counts is marked. -/
def tryResume (s : State) (marked : Nat → Bool) (d : Nat) : Nat → Bool := fun e =>
  if e = d then !(s.causes d).isEmpty || (s.counts d).any marked else marked e

def lifted : State := { counts := fun d => if d = 1 then [1] else [], causes := fun _ => [] }

theorem marked_forever {marked : Nat → Bool} (h : marked 1 = true) (tries : List Nat) :
    (tries.foldl (tryResume lifted) marked) 1 = true := by
  induction tries generalizing marked with
  | nil => exact h
  | cons d ds ih =>
    refine ih ?_
    simp only [tryResume]
    split
    · rename_i he; subst he; simp [lifted, h]
    · exact h

theorem goes_on : ¬Paused lifted 1 := by
  rw [paused_iff]
  rintro ⟨_, _, h⟩
  exact h rfl

end Plumbline.Pauses
