/-!
# Agents that add and change workflows and agents (ACC-12, CODE-18)

A program is a workflow, an agent, or a component they use, kept in the
organization. An agent can add one or change one without a person. Every agent
that wrote any of it counts for it until a person accepts it: the program may do
only what each of them may at that moment, and only what the run that wrote it
could. Accepting allows no more than the person who accepts could do then.

Each version of a component that something stays on is a program of its own here.
Workflows in a repository, budgets, pausing and secrets are left out. An ability
stands for one kind of action in one place, or one address or tool.
-/
namespace Plumbline.Authors

structure State where
  /-- What a program's own permissions and its accountable owner allow now.
  Nothing for a program that does not exist, or a component by itself. -/
  base : Nat → Nat → Bool
  /-- What the person who last accepted it could do then. Everything if nobody
  had to. -/
  limit : Nat → Nat → Bool
  /-- Which agents count for it, each with what the run that wrote could do. -/
  counts : Nat → List (Nat × (Nat → Bool))
  /-- The components it uses, directly or through others. -/
  uses : Nat → List Nat

/-- What stops a program: its own limits, or those of an agent that counts. An
agent can itself have been written by agents, and in a circle. -/
inductive Barred (s : State) : Nat → Nat → Prop where
  | base {d x} : s.base d x = false → Barred s d x
  | limit {d x} : s.limit d x = false → Barred s d x
  | run {d x a could} : (a, could) ∈ s.counts d → could x = false → Barred s d x
  | author {d x a could} : (a, could) ∈ s.counts d → Barred s a x → Barred s d x

def May (s : State) (d x : Nat) : Prop := ¬Barred s d x

inductive Ev where
  /-- Access changes for any reason: people, teams, owners who gain or lose. -/
  | world (base : Nat → Nat → Bool)
  /-- A run of agent `a`, which `could` do this much, adds or changes `d`, sets
  its permissions to anything, and makes it use these components. -/
  | write (a d : Nat) (could permissions : Nat → Bool) (parts : List Nat)
  /-- A person makes `d` use these components. -/
  | use (d : Nat) (parts : List Nat)
  /-- A person who `could` do this much accepts `d` as it is, or takes it over. -/
  | accept (d : Nat) (could : Nat → Bool)

/-- Changing `d` changes everything that uses it. -/
def touched (s : State) (d e : Nat) : Bool := e = d || (s.uses e).contains d

def takeUp (s : State) (d : Nat) (new : List (Nat × (Nat → Bool))) (parts : List Nat) : State :=
  { s with
    counts := fun e => if touched s d e then new ++ parts.flatMap s.counts ++ s.counts e else s.counts e
    uses := fun e => if touched s d e then parts ++ parts.flatMap s.uses ++ s.uses e else s.uses e }

def after (s : State) : Ev → State
  | .world base => { s with base }
  | .write a d could permissions parts =>
    { takeUp s d [(a, could)] parts with base := fun e => if e = d then permissions else s.base e }
  | .use d parts => takeUp s d [] parts
  | .accept d could =>
    { s with
      counts := fun e => if e = d then [] else s.counts e
      limit := fun e => if e = d then could else s.limit e }

/-- A run is within its agent. It changes something only if everything that uses
it can do nothing that the run could not. That holds for a program that is new. -/
def Allowed (s : State) : Ev → Prop
  | .write a d could _ _ => (∀ x, could x = true → May s a x) ∧
      ∀ e, touched s d e = true → ∀ x, May s e x → could x = true
  | _ => True

inductive Leads : State → List Ev → State → Prop where
  | done {s} : Leads s [] s
  | next {s e es t} : Allowed s e → Leads (after s e) es t → Leads s (e :: es) t

def NotAccepted (d : Nat) (es : List Ev) : Prop := ∀ could, Ev.accept d could ∉ es

theorem NotAccepted.tail {d : Nat} {e : Ev} {es : List Ev} (h : NotAccepted d (e :: es)) :
    NotAccepted d es := fun c hc => h c (List.mem_cons_of_mem _ hc)

/-- Once an agent counts it goes on counting, whatever happens, until a person
accepts. -/
theorem goes_on_counting {s t : State} {es : List Ev} (h : Leads s es t) {d : Nat}
    {w : Nat × (Nat → Bool)} (hw : w ∈ s.counts d) (hn : NotAccepted d es) : w ∈ t.counts d := by
  induction h with
  | done => exact hw
  | @next s e es t _ _ ih =>
    refine ih ?_ hn.tail
    cases e with
    | world b => exact hw
    | write a c could p parts | use c parts =>
      simp only [after, takeUp]
      split
      · exact List.mem_append_right _ hw
      · exact hw
    | accept c could =>
      have : d ≠ c := fun he => hn could (by rw [he]; exact List.mem_cons_self ..)
      simpa [after, this] using hw

theorem within_counted {t : State} {d a x : Nat} {could : Nat → Bool} (hw : (a, could) ∈ t.counts d)
    (hm : May t d x) : May t a x ∧ could x = true := by
  refine ⟨fun hb => hm (.author hw hb), ?_⟩
  cases hc : could x with
  | true => rfl
  | false => exact absurd (.run hw hc) hm

/-- CODE-18: after an agent wrote `d`, then `d` and everything that uses it may
do only what that agent may at each moment and what the run could, until a person
accepts. Applied again, it holds for what an added agent goes on to add. -/
theorem within_author {s t : State} {a d e : Nat} {could p : Nat → Bool} {parts : List Nat} {es : List Ev}
    (h : Leads (after s (.write a d could p parts)) es t) (he : touched s d e = true)
    (hn : NotAccepted e es) {x : Nat} (hm : May t e x) : May t a x ∧ could x = true :=
  within_counted (goes_on_counting h (by simp [after, takeUp, he]) hn) hm

/-- CODE-18, WF-18: an agent that counts for a component counts for whatever a
person makes use it, from then on. -/
theorem within_component {s t : State} {a c d : Nat} {could : Nat → Bool} {parts : List Nat} {es : List Ev}
    (hw : (a, could) ∈ s.counts c) (hc : c ∈ parts) (h : Leads (after s (.use d parts)) es t)
    (hn : NotAccepted d es) {x : Nat} (hm : May t d x) : May t a x ∧ could x = true := by
  refine within_counted (goes_on_counting h ?_ hn) hm
  simp only [after, takeUp, touched, decide_true, Bool.true_or, ite_true, List.nil_append]
  exact List.mem_append_left _ (List.mem_flatMap.2 ⟨c, hc, hw⟩)

/-- CODE-18, ACC-12: accepting lends nothing. Until someone else accepts, the
program may do no more than the person who accepted could at that moment. -/
theorem within_accepter {s t : State} {d : Nat} {could : Nat → Bool} {es : List Ev}
    (h : Leads (after s (.accept d could)) es t) (hn : NotAccepted d es) {x : Nat}
    (hm : May t d x) : could x = true := by
  have keeps : ∀ {s t : State} {es : List Ev}, Leads s es t → NotAccepted d es → t.limit d = s.limit d := by
    intro s t es h
    induction h with
    | done => intro _; rfl
    | @next s e es t _ _ ih =>
      intro hn
      rw [ih hn.tail]
      cases e with
      | world | write | use => rfl
      | accept c could =>
        have : d ≠ c := fun he => hn could (by rw [he]; exact List.mem_cons_self ..)
        simp [after, this]
  have hl : t.limit d = could := by rw [keeps h hn]; simp [after]
  cases hc : could x with
  | true => rfl
  | false => exact absurd (.limit (by rw [hl]; exact hc)) hm

theorem write_adds_nothing {s : State} {a d x : Nat} {could p : Nat → Bool} {parts : List Nat}
    (hr : ∀ x, could x = true → May s a x) (h : ∀ e, Barred s e x) (e : Nat) :
    Barred (after s (.write a d could p parts)) e x := by
  have hd : ∀ {e}, touched s d e = true → Barred (after s (.write a d could p parts)) e x := by
    intro e he
    refine .run (a := a) (could := could) (by simp [after, takeUp, he]) ?_
    cases hc : could x with
    | false => rfl
    | true => exact absurd (h a) (hr x hc)
  have same : ∀ {e : Nat} {w : Nat × (Nat → Bool)}, touched s d e = false → w ∈ s.counts e →
      w ∈ (after s (.write a d could p parts)).counts e := by
    intro e w he hw
    simpa [after, takeUp, he] using hw
  induction h e with
  | @base e x hb =>
    cases he : touched s d e with
    | true => exact hd he
    | false =>
      have : e ≠ d := by simp [touched] at he; exact he.1
      exact .base (by simpa [after, takeUp, this] using hb)
  | limit hl => exact .limit (by simpa [after, takeUp] using hl)
  | @run e x b c hw hc =>
    cases he : touched s d e with
    | true => exact hd he
    | false => exact .run (same he hw) hc
  | @author e x b c hw _ ih =>
    cases he : touched s d e with
    | true => exact hd he
    | false => exact .author (same he hw) (ih h hd)

/-- ACC-12: agents adding and changing programs, their own and each other's, in
any order and number, never make anything able to do what nothing could before. -/
theorem nothing_new {s t : State} {es : List Ev} (h : Leads s es t)
    (hw : ∀ e ∈ es, ∃ a d could p parts, e = .write a d could p parts) {x : Nat} (hx : ∀ e, Barred s e x) :
    ∀ e, Barred t e x := by
  induction h with
  | done => exact hx
  | next ha _ ih =>
    refine ih (fun e he => hw e (List.mem_cons_of_mem _ he)) ?_
    obtain ⟨a, d, could, p, parts, rfl⟩ := hw _ (List.mem_cons_self ..)
    exact write_adds_nothing ha.1 hx

/-! ## Why checking only when the change is made is not enough

Workflow 2 uses component 3, and lists an ability that its owner does not have
yet. Agent 1 does not have it either, so it may change the component. Then the
owner gains it. -/

def before : State :=
  { base := fun _ _ => false, limit := fun _ _ => true, counts := fun _ => [],
    uses := fun d => if d = 2 then [3] else [] }
def gained : Nat → Nat → Bool := fun d _ => d = 2
def change : Ev := .write 1 3 (fun _ => false) (fun _ => false) []

theorem change_was_allowed : Allowed before change :=
  ⟨by simp, fun _ _ _ h => absurd (.base rfl) h⟩

/-- With nothing remembered about who made the change, what the agent wrote now
does something the agent may not. -/
theorem checked_once_gains :
    May { before with base := gained } 2 0 ∧ Barred { before with base := gained } 1 0 := by
  refine ⟨fun h => ?_, .base (by simp [gained])⟩
  cases h with
  | base h => simp [gained] at h
  | limit h => simp [before] at h
  | run h _ | author h _ => simp [before] at h

/-- Remembering the agent stops it. -/
theorem remembered_does_not : Barred (after (after before change) (.world gained)) 2 0 :=
  .run (a := 1) (could := fun _ => false) (by simp [after, takeUp, touched, before, change]) rfl

/-- A person who could do it themselves can allow it. -/
theorem accepted_does :
    May (after (after (after before change) (.world gained)) (.accept 2 fun _ => true)) 2 0 := by
  intro h
  cases h with
  | base h => simp [after, gained] at h
  | limit h => simp [after] at h
  | run h _ | author h _ => simp [after] at h

/-- One who could not, cannot. -/
theorem accepted_does_not :
    Barred (after (after (after before change) (.world gained)) (.accept 2 fun _ => false)) 2 0 :=
  .limit (by simp [after])

end Plumbline.Authors
