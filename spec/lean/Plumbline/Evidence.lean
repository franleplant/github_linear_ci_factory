/-!
# What evidence is allowed to say (G6, G7, EV-3 to EV-11, EV-26, MQ-2, MQ-5)

`headline` and `supported` are the reference for the first line of the
evidence view and for policy.
-/
namespace Plumbline.Evidence

/-- EV-4, weakest first so that a larger number is stronger. -/
inductive Level where
  | asserted | reviewed | demonstrated | tested | checked | proved
  deriving DecidableEq, Repr

def Level.rank : Level → Nat
  | .asserted => 0 | .reviewed => 1 | .demonstrated => 2 | .tested => 3 | .checked => 4 | .proved => 5

inductive Outcome where
  | pass | fail
  /-- Timed out, ended in error, was inconclusive, or was inconsistent. -/
  | none
  deriving DecidableEq, Repr

inductive Origin where
  | plumbline
  /-- Uploaded. `accepted`: policy names its source as accepted (EV-8). -/
  | reported (accepted : Bool)
  deriving DecidableEq, Repr

structure Evidence where
  /-- What the check established, from the kind of check that ran (EV-8). -/
  level : Level
  outcome : Outcome
  origin : Origin
  /-- The version it was produced from, and a digest of the inputs it used. -/
  version : Nat
  inputs : Nat
  /-- It is about a model. `tied`: other current evidence ties the model to
  the code (EV-6). -/
  model : Bool := false
  tied : Bool := false
  /-- Reviews only: the reviewer took part in producing the change. -/
  byProducer : Bool := false
  /-- An independent reviewer accepted that it matches the claim (EV-26). -/
  matched : Bool := false
  /-- Uploaded evidence against a claim that someone with write access accepted. -/
  against : Bool := false
  deriving DecidableEq, Repr

/-- What the reader is looking at. `inputsNow e` is the digest that the same
check would have now, if the check can show it. -/
structure View where
  version : Nat
  inputsNow : Evidence → Option Nat

/-- EV-9 -/
def current (v : View) (e : Evidence) : Bool :=
  e.version = v.version || v.inputsNow e = some e.inputs

/-- G6 -/
theorem current_iff {v : View} {e : Evidence} :
    current v e = true ↔ e.version = v.version ∨ v.inputsNow e = some e.inputs := by
  simp [current]

def originCounts : Origin → Bool
  | .plumbline => true
  | .reported accepted => accepted

/-- Evidence that may set the headline. -/
def counts (v : View) (e : Evidence) : Bool :=
  current v e && e.outcome = .pass && originCounts e.origin && (!e.model || e.tied)

/-- EV-5 -/
def contradicts (v : View) (e : Evidence) : Bool :=
  current v e && e.outcome = .fail && (e.origin = .plumbline || e.against)

def strongest : List Evidence → Option Evidence
  | [] => none
  | e :: es =>
    match strongest es with
    | none => some e
    | some b => if b.level.rank < e.level.rank then some e else some b

inductive Headline where
  | failing
  | noEvidence
  /-- `matchReviewed` false adds "match not reviewed" (EV-26). -/
  | level (l : Level) (matchReviewed : Bool)
  deriving DecidableEq, Repr

def headline (v : View) (es : List Evidence) : Headline :=
  if es.any (contradicts v) then .failing
  else match strongest (es.filter (counts v)) with
    | none => .noEvidence
    | some e => .level e.level (es.any fun x => counts v x && x.level = e.level && x.matched)

/-- EV-4: above "asserted", not resting only on review by those who produced
the change, and not contradicted. -/
def supported (v : View) (es : List Evidence) : Bool :=
  !es.any (contradicts v) &&
    es.any fun e => counts v e && e.level ≠ .asserted && !(e.level = .reviewed && e.byProducer)

theorem strongest_mem {es : List Evidence} {e : Evidence} (h : strongest es = some e) : e ∈ es := by
  induction es generalizing e with
  | nil => simp [strongest] at h
  | cons a es ih =>
    simp only [strongest] at h
    split at h
    · cases h; exact List.mem_cons_self
    · rename_i b hb
      split at h <;> cases h
      · exact List.mem_cons_self
      · exact List.mem_cons_of_mem _ (ih hb)

theorem strongest_max {es : List Evidence} {e : Evidence} (h : strongest es = some e) :
    ∀ x ∈ es, x.level.rank ≤ e.level.rank := by
  induction es generalizing e with
  | nil => simp
  | cons a es ih =>
    intro x hx
    simp only [strongest] at h
    split at h
    · rename_i hn
      cases h
      rcases List.mem_cons.1 hx with rfl | hx
      · exact Nat.le_refl _
      · cases es with
        | nil => simp at hx
        | cons c cs =>
          simp only [strongest] at hn
          split at hn
          · cases hn
          · split at hn <;> cases hn
    · rename_i b hb
      have := ih hb
      split at h <;> cases h <;> rcases List.mem_cons.1 hx with rfl | hx
      · exact Nat.le_refl _
      · have := this x hx; omega
      · omega
      · exact this x hx

/-- G7: a level is shown only if current, passing evidence that may count
established that level, for the product and not only for a model. If the
headline does not say "match not reviewed", an independent reviewer accepted
the match for evidence of that level. -/
theorem headline_earned {v : View} {es : List Evidence} {l : Level} {m : Bool}
    (h : headline v es = .level l m) :
    (∃ e ∈ es, e.level = l ∧ current v e = true ∧ e.outcome = .pass ∧
      (e.model = true → e.tied = true) ∧ (e.origin = .plumbline ∨ e.origin = .reported true)) ∧
    (m = true → ∃ e ∈ es, e.level = l ∧ current v e = true ∧ e.matched = true) ∧
    ∀ e ∈ es, contradicts v e = false := by
  simp only [headline] at h
  split at h
  · cases h
  rename_i hno
  split at h
  · cases h
  rename_i e he
  injection h with hl hm
  subst hl
  have hmem := List.mem_filter.1 (strongest_mem he)
  refine ⟨⟨e, hmem.1, rfl, ?_⟩, ?_, ?_⟩
  · have hc := hmem.2
    simp only [counts, Bool.and_eq_true, decide_eq_true_eq] at hc
    refine ⟨hc.1.1.1, hc.1.1.2, ?_, ?_⟩
    · intro hmod; simpa [hmod] using hc.2
    · have := hc.1.2
      cases ho : e.origin with
      | plumbline => exact Or.inl rfl
      | reported a => right; simpa [ho, originCounts] using this
  · intro ht
    rw [ht] at hm
    obtain ⟨x, hx, hp⟩ := List.any_eq_true.1 hm
    simp only [counts, Bool.and_eq_true, decide_eq_true_eq] at hp
    exact ⟨x, hx, hp.1.2, hp.1.1.1.1.1, hp.2⟩
  · intro x hx
    cases hc : contradicts v x with
    | false => rfl
    | true => exact absurd (List.any_eq_true.2 ⟨x, hx, hc⟩) hno

/-- EV-4: nothing stronger that counts is hidden by the headline. -/
theorem headline_strongest {v : View} {es : List Evidence} {l : Level} {m : Bool}
    (h : headline v es = .level l m) : ∀ e ∈ es, counts v e = true → e.level.rank ≤ l.rank := by
  simp only [headline] at h
  split at h
  · cases h
  split at h
  · cases h
  rename_i e he
  injection h with hl _
  subst hl
  exact fun x hx hc => strongest_max he x (List.mem_filter.2 ⟨hx, hc⟩)

/-- EV-5: a contradicted claim is failing and never supported. -/
theorem contradicted {v : View} {es : List Evidence} {e : Evidence} (he : e ∈ es)
    (hc : contradicts v e = true) : headline v es = .failing ∧ supported v es = false := by
  have : es.any (contradicts v) = true := List.any_eq_true.2 ⟨e, he, hc⟩
  simp [headline, supported, this]

/-- EV-9: when a new version changes every input, nothing earlier counts. -/
theorem stale_never_counts {v : View} {es : List Evidence}
    (h : ∀ e ∈ es, e.version ≠ v.version ∧ v.inputsNow e ≠ some e.inputs) :
    supported v es = false ∧ headline v es = .noEvidence := by
  have hcur : ∀ e ∈ es, current v e = false := by
    intro e he
    simp [current, (h e he).1, (h e he).2]
  have hf : es.filter (counts v) = [] :=
    List.filter_eq_nil_iff.2 fun e he => by simp [counts, hcur e he]
  have hc : es.any (contradicts v) = false :=
    List.any_eq_false.2 fun e he => by simp [contradicts, hcur e he]
  refine ⟨?_, by simp [headline, hc, hf, strongest]⟩
  simp only [supported, Bool.and_eq_false_iff, List.any_eq_false]
  exact Or.inr fun e he => by simp [counts, hcur e he]

/-! ## Carrying evidence into the merge queue (EV-9, MQ-2) -/

/-- What an entry needs for one piece of required evidence. -/
def countsInQueue (entered queued : View) (repeatable : Bool) (e : Evidence) : Bool :=
  if repeatable then counts queued e else counts entered e

/-- Evidence that a run can repeat never counts from the pull request's own
version unless it is also current on the combined version. -/
theorem repeatable_not_carried {entered queued : View} {e : Evidence}
    (h : countsInQueue entered queued true e = true) : current queued e = true := by
  simp only [countsInQueue, ite_true, counts, Bool.and_eq_true] at h
  exact h.1.1.1

/-- Carried evidence was current when the pull request entered the queue. -/
theorem carried_was_current {entered queued : View} {e : Evidence}
    (h : countsInQueue entered queued false e = true) : current entered e = true := by
  simp only [countsInQueue, Bool.false_eq_true, ite_false, counts, Bool.and_eq_true] at h
  exact h.1.1.1

end Plumbline.Evidence
