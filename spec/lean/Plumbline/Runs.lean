/-!
# Events, runs, effects and budgets (G10, G11, G16, WF-13, WF-20, FAC-10, FAC-16)

The sequential rules. Runners that stall and return, repeated delivery, pauses
and cancellation are covered by `tla/Workflows.tla`.
-/
namespace Plumbline.Runs

/-! ## Each event gets one outcome for each workflow (G10) -/

inductive Outcome where
  | run
  | skipped (reason : String)
  deriving DecidableEq, Repr

structure Workflow where
  id : Nat
  matches_ : Nat → Bool
  on : Bool
  /-- Why a run cannot start now, if anything: overlap, a limit, a loop. -/
  blocked : Nat → Option String

/-- `outcomes` holds `(event, workflow, outcome)`. -/
structure Engine where
  outcomes : List (Nat × Nat × Outcome) := []

/-- `wasOn w` says whether `w` was on when the event was accepted. -/
def handle (wasOn : Nat → Bool) (e : Engine) (event : Nat) : List Workflow → Engine
  | [] => e
  | w :: ws =>
    let e := handle wasOn e event ws
    if !w.matches_ event || !wasOn w.id || e.outcomes.any (fun o => o.1 = event && o.2.1 = w.id) then e
    else
      let outcome := if !w.on then .skipped "switched off since" else
        match w.blocked event with
        | some why => .skipped why
        | none => .run
      { outcomes := (event, w.id, outcome) :: e.outcomes }

def outcomesOf (e : Engine) (event w : Nat) : List (Nat × Nat × Outcome) :=
  e.outcomes.filter fun o => o.1 = event && o.2.1 = w

def OneEach (e : Engine) : Prop := ∀ event w, (outcomesOf e event w).length ≤ 1

theorem handle_one {wasOn : Nat → Bool} {e : Engine} {event : Nat} {ws : List Workflow}
    (h : OneEach e) : OneEach (handle wasOn e event ws) := by
  induction ws with
  | nil => exact h
  | cons w ws ih =>
    simp only [handle]
    split
    · exact ih
    · rename_i hc
      simp only [Bool.or_eq_true, not_or] at hc
      intro ev x
      by_cases hx : event = ev ∧ w.id = x
      · obtain ⟨rfl, rfl⟩ := hx
        have : (handle wasOn e event ws).outcomes.filter (fun o => o.1 = event && o.2.1 = w.id) = [] :=
          List.filter_eq_nil_iff.2 fun o ho ht => hc.2 (List.any_eq_true.2 ⟨o, ho, ht⟩)
        simp [outcomesOf, this]
      · have hf : (decide (event = ev) && decide (w.id = x)) = false := by
          simpa [Bool.and_eq_false_iff, Classical.not_and_iff_not_or_not] using hx
        simpa [outcomesOf, List.filter_cons, hf] using ih ev x

theorem handle_keeps {wasOn : Nat → Bool} {e : Engine} {event : Nat} {ws : List Workflow} :
    ∀ o ∈ e.outcomes, o ∈ (handle wasOn e event ws).outcomes := by
  induction ws with
  | nil => exact fun _ h => h
  | cons w ws ih =>
    intro o ho
    simp only [handle]
    split
    · exact ih o ho
    · exact List.mem_cons_of_mem _ (ih o ho)

/-- G10: after an event is handled, every matching workflow that was on when it
was accepted has exactly one outcome, also if the event is delivered again. -/
theorem exactly_one {wasOn : Nat → Bool} {e : Engine} {event : Nat} {ws : List Workflow}
    (h : OneEach e) {w : Workflow} (hw : w ∈ ws) (hm : w.matches_ event = true)
    (hon : wasOn w.id = true) :
    (outcomesOf (handle wasOn e event ws) event w.id).length = 1 := by
  refine Nat.le_antisymm (handle_one h event w.id) ?_
  suffices ∃ o ∈ (handle wasOn e event ws).outcomes, o.1 = event ∧ o.2.1 = w.id by
    obtain ⟨o, ho, h₁, h₂⟩ := this
    exact List.length_pos_of_mem (List.mem_filter.2 ⟨ho, by simp [h₁, h₂]⟩)
  induction ws with
  | nil => simp at hw
  | cons v ws ih =>
    simp only [handle]
    rcases List.mem_cons.1 hw with rfl | hw
    · split
      · rename_i hc
        simp only [hm, hon, Bool.not_true, Bool.false_or] at hc
        obtain ⟨o, ho, h'⟩ := List.any_eq_true.1 hc
        exact ⟨o, ho, by simpa using h'⟩
      · exact ⟨_, List.mem_cons_self, rfl, rfl⟩
    · obtain ⟨o, ho, h'⟩ := ih hw
      split
      · exact ⟨o, ho, h'⟩
      · exact ⟨o, List.mem_cons_of_mem _ ho, h'⟩

/-! ## Effects happen once (G11, MCP-9) -/

/-- An effect carries the key of its run and step. `β` is whatever Plumbline state
the effect changes, and `log` the keys already used, with their replies. -/
structure Store (β ρ : Type) where
  value : β
  log : List ((Nat × Nat) × ρ) := []

def Store.apply {β ρ : Type} (s : Store β ρ) (key : Nat × Nat) (f : β → β × ρ) : Store β ρ × ρ :=
  match s.log.find? (·.1 = key) with
  | some (_, reply) => (s, reply)
  | none => ({ value := (f s.value).1, log := (key, (f s.value).2) :: s.log }, (f s.value).2)

theorem known_key {β ρ : Type} (s : Store β ρ) {key : Nat × Nat} {g : β → β × ρ}
    {x : (Nat × Nat) × ρ} (h : s.log.find? (·.1 = key) = some x) : s.apply key g = (s, x.2) := by
  simp [Store.apply, h]

theorem apply_logs {β ρ : Type} (s : Store β ρ) (key : Nat × Nat) (f : β → β × ρ) :
    ∃ k, (s.apply key f).1.log.find? (·.1 = key) = some (k, (s.apply key f).2) := by
  cases h : s.log.find? (·.1 = key) with
  | some x => exact ⟨x.1, by simp [known_key s h, h]⟩
  | none => exact ⟨key, by simp [Store.apply, h]⟩

theorem apply_remembers {β ρ : Type} (s : Store β ρ) {key other : Nat × Nat} {f : β → β × ρ}
    {x : (Nat × Nat) × ρ} (h : s.log.find? (·.1 = key) = some x) :
    (s.apply other f).1.log.find? (·.1 = key) = some x := by
  unfold Store.apply
  split
  · exact h
  · rename_i hno
    have : other ≠ key := by
      rintro rfl
      rw [h] at hno
      cases hno
    simp [this, h]

/-- Other effects that happen in between. -/
def Store.applyAll {β ρ : Type} (s : Store β ρ) : List ((Nat × Nat) × (β → β × ρ)) → Store β ρ
  | [] => s
  | e :: es => ((s.apply e.1 e.2).1).applyAll es

/-- G11: trying a step again, at any later time and whatever happened in
between, changes nothing and gets the first reply. -/
theorem retry_changes_nothing {β ρ : Type} (s : Store β ρ) (key : Nat × Nat) (f g : β → β × ρ)
    (between : List ((Nat × Nat) × (β → β × ρ))) :
    let later := (s.apply key f).1.applyAll between
    later.apply key g = (later, (s.apply key f).2) := by
  obtain ⟨k, hk⟩ := apply_logs s key f
  have : ∀ (es : List ((Nat × Nat) × (β → β × ρ))) (t : Store β ρ) (x : (Nat × Nat) × ρ),
      t.log.find? (·.1 = key) = some x → (t.applyAll es).log.find? (·.1 = key) = some x := by
    intro es
    induction es with
    | nil => exact fun _ _ h => h
    | cons e es ih => exact fun t x h => ih _ x (apply_remembers t h)
  exact known_key _ (this between _ _ hk)

/-! ## Budgets (G16, FAC-10, FAC-16) -/

/-- One budget. A run draws on several: its own, its workflow's, its agent's,
its team's, its organization's, and those of the run that started it. -/
structure Budget where
  limit : Nat
  spent : Nat := 0
  /-- Set aside for requests in progress and for cleanup. -/
  aside : Nat := 0
  deriving DecidableEq, Repr

abbrev Books := Nat → Budget

inductive Money where
  /-- Before a request starts: set aside the most it can cost in every budget
  it draws on. -/
  | start (budgets : List Nat) (most : Nat)
  /-- It ended and cost `cost`, never more than was set aside. -/
  | finish (budgets : List Nat) (most cost : Nat)
  deriving DecidableEq, Repr

def fits (b : Budget) (most : Nat) : Bool := b.spent + b.aside + most ≤ b.limit

def pay (books : Books) : Money → Option Books
  | .start on most =>
    if on.all fun i => fits (books i) most then
      some fun i => if i ∈ on then { books i with aside := (books i).aside + most } else books i
    else none
  | .finish on most cost =>
    if cost ≤ most && on.all fun i => most ≤ (books i).aside then
      some fun i => if i ∈ on then
        { books i with aside := (books i).aside - most, spent := (books i).spent + cost } else books i
    else none

def Sound (books : Books) : Prop := ∀ i, (books i).spent + (books i).aside ≤ (books i).limit

/-- G16: no budget is ever exceeded, for any number of runs that share it and
any order of requests. Cleanup is a request that starts with the run. -/
theorem never_over {books books' : Books} (h : Sound books) {m : Money}
    (hp : pay books m = some books') : Sound books' := by
  cases m with
  | start on most =>
    simp only [pay] at hp
    split at hp <;> cases hp
    rename_i hfit
    intro i
    by_cases hi : i ∈ on
    · have := List.all_eq_true.1 hfit i hi
      simp only [fits, decide_eq_true_eq] at this
      simp only [hi, ite_true]
      omega
    · simpa [hi] using h i
  | finish on most cost =>
    simp only [pay] at hp
    split at hp <;> cases hp
    rename_i hok
    simp only [Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true] at hok
    intro i
    by_cases hi : i ∈ on
    · have := hok.2 i hi
      have := h i
      simp only [hi, ite_true]
      omega
    · simpa [hi] using h i

/-! ## Loops (WF-13) -/

/-- `Chain limit depth runs`: a chain of `runs` runs, each started by the event
of the one before it, whose last run has this depth. An event deeper than the
limit starts nothing and is recorded as a loop. -/
inductive Chain (limit : Nat) : Nat → Nat → Prop where
  | first : Chain limit 0 1
  | next {depth runs} : Chain limit depth runs → depth + 1 ≤ limit → Chain limit (depth + 1) (runs + 1)

theorem loops_end {limit depth runs : Nat} (h : Chain limit depth runs) : runs ≤ limit + 1 := by
  suffices runs = depth + 1 ∧ depth ≤ limit by omega
  induction h with
  | first => omega
  | next _ hl ih => omega

end Plumbline.Runs
