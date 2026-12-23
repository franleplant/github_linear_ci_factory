/-!
# Who added or changed a workflow or agent (ACC-12, CODE-18)

A program is a workflow, an agent, or a component they use. An agent can add or
change one that is kept in the organization without a person. Every agent
that wrote any of it counts for it until a person accepts it: the program may do
only what each of them may at that moment, and only what the run that wrote it
could. Accepting allows no more than the people who accept could do then. A change
made by a person allows no more than they could, on top of all earlier limits.

Each version of a component that something stays on is a program of its own here.
Pull requests, budgets, pausing and secrets are left out. An ability
stands for one kind of action in one place, or one address or tool.
-/
namespace Plumbline.Authors

structure State where
  /-- What a program's own permissions and its accountable owner allow now.
  Nothing for a program that does not exist, or a component by itself. -/
  base : Nat → Nat → Bool
  /-- What the people who last accepted it could do then, and also everyone who
  changed it since. Everything if there was nobody. -/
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
  /-- A person who `could` do this much adds or changes `d` in the same way. A
  change that has to wait is not here until it is accepted, and then it is this
  event by those who accepted, followed by `accept`. -/
  | edit (d : Nat) (could permissions : Nat → Bool) (parts : List Nat)
  /-- People accept `d` as it is, or take it over. Each `could` do this much. -/
  | accept (d : Nat) (each : List (Nat → Bool))

/-- What at least one of them could do. -/
def together (each : List (Nat → Bool)) (x : Nat) : Bool := each.any (· x)

/-- Changing `d` changes everything that uses it. -/
def touched (s : State) (d e : Nat) : Bool := e = d || (s.uses e).contains d

/-- `d` and everything that uses it take up a change: who counts, a limit, and
all that comes with the components that are used now. -/
def takeUp (s : State) (d : Nat) (permissions could : Nat → Bool) (new : List (Nat × (Nat → Bool))) (parts : List Nat) : State :=
  { base := fun e => if e = d then permissions else s.base e
    limit := fun e x => s.limit e x && (!touched s d e || could x && parts.all fun c => s.limit c x)
    counts := fun e => if touched s d e then new ++ parts.flatMap s.counts ++ s.counts e else s.counts e
    uses := fun e => if touched s d e then parts ++ parts.flatMap s.uses ++ s.uses e else s.uses e }

def after (s : State) : Ev → State
  | .world base => { s with base }
  | .write a d could permissions parts =>
    takeUp s d permissions (fun _ => true) [(a, could)] parts
  | .edit d could permissions parts => takeUp s d permissions could [] parts
  | .accept d each =>
    { s with
      counts := fun e => if e = d then [] else s.counts e
      limit := fun e => if e = d then together each else s.limit e }

/-- A run is within its agent. An agent or a person changes something only if
everything that uses it can do nothing that they could not. That holds for a
program that is new. -/
def Allowed (s : State) : Ev → Prop
  | .write a d could _ _ => (∀ x, could x = true → May s a x) ∧
      ∀ e, touched s d e = true → ∀ x, May s e x → could x = true
  | .edit d could _ _ => ∀ e, touched s d e = true → ∀ x, May s e x → could x = true
  | _ => True

inductive Leads : State → List Ev → State → Prop where
  | done {s} : Leads s [] s
  | next {s e es t} : Allowed s e → Leads (after s e) es t → Leads s (e :: es) t

def NotAccepted (d : Nat) (es : List Ev) : Prop := ∀ each, Ev.accept d each ∉ es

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
    | write a c could p parts | edit c could p parts =>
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
theorem within_component {s t : State} {a c d : Nat} {could w p : Nat → Bool} {parts : List Nat}
    {es : List Ev} (hw : (a, could) ∈ s.counts c) (hc : c ∈ parts)
    (h : Leads (after s (.edit d w p parts)) es t) (hn : NotAccepted d es) {x : Nat} (hm : May t d x) :
    May t a x ∧ could x = true := by
  refine within_counted (goes_on_counting h ?_ hn) hm
  simp only [after, takeUp, touched, decide_true, Bool.true_or, ite_true, List.nil_append]
  exact List.mem_append_left _ (List.mem_flatMap.2 ⟨c, hc, hw⟩)

/-- Whatever a limit leaves out stays out until people accept. -/
theorem limit_stays {s t : State} {es : List Ev} (h : Leads s es t) {d x : Nat}
    (hl : s.limit d x = false) (hn : NotAccepted d es) : t.limit d x = false := by
  induction h with
  | done => exact hl
  | @next s e es t _ _ ih =>
    refine ih ?_ hn.tail
    cases e with
    | world b => exact hl
    | write | edit => simp [after, takeUp, hl]
    | accept c each =>
      have : d ≠ c := fun he => hn each (by rw [he]; exact List.mem_cons_self ..)
      simpa [after, this] using hl

theorem within_limit {s t : State} {es : List Ev} {d x : Nat} (h : Leads s es t) (hn : NotAccepted d es)
    (hm : May t d x) : s.limit d x = true := by
  cases hl : s.limit d x with
  | true => rfl
  | false => exact absurd (.limit (limit_stays h hl hn)) hm

/-- CODE-18, ACC-12: accepting lends nothing. Until others accept, the program
may do only what at least one of those who accepted could at that moment. -/
theorem within_accepter {s t : State} {d : Nat} {each : List (Nat → Bool)} {es : List Ev}
    (h : Leads (after s (.accept d each)) es t) (hn : NotAccepted d es) {x : Nat}
    (hm : May t d x) : ∃ could ∈ each, could x = true := by
  simpa [after, together] using within_limit h hn hm

/-- CODE-18: after a person changed `d`, then `d` and everything that uses it may
do only what that person could at that moment, whatever others change later,
until people accept. -/
theorem within_editor {s t : State} {d e : Nat} {could p : Nat → Bool} {parts : List Nat} {es : List Ev}
    (h : Leads (after s (.edit d could p parts)) es t) (he : touched s d e = true)
    (hn : NotAccepted e es) {x : Nat} (hm : May t e x) : could x = true := by
  have := within_limit h hn hm
  simp only [after, takeUp, he, Bool.not_true, Bool.false_or, Bool.and_eq_true] at this
  exact this.2.1

/-- WF-18: what limits a component limits whatever is made to use it. -/
theorem within_used {s t : State} {c d : Nat} {could p : Nat → Bool} {parts : List Nat} {es : List Ev}
    (hc : c ∈ parts) (h : Leads (after s (.edit d could p parts)) es t) (hn : NotAccepted d es) {x : Nat}
    (hm : May t d x) : s.limit c x = true := by
  have := within_limit h hn hm
  simp only [after, takeUp, touched, decide_true, Bool.true_or, Bool.not_true, Bool.false_or,
    Bool.and_eq_true, List.all_eq_true] at this
  exact this.2.2 c hc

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
  | limit hl => exact .limit (by simp [after, takeUp, hl])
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
    May (after (after (after before change) (.world gained)) (.accept 2 [fun _ => true])) 2 0 := by
  intro h
  cases h with
  | base h => simp [after, gained] at h
  | limit h => simp [after, together] at h
  | run h _ | author h _ => simp [after] at h

/-- One who could not, cannot. -/
theorem accepted_does_not :
    Barred (after (after (after before change) (.world gained)) (.accept 2 [fun _ => false])) 2 0 :=
  .limit (by simp [after, together])

/-! The same with a person instead of the agent. Then someone who could do it
changes something else in the component. The first change still counts. -/

def edited : State := after (after before (.edit 3 (fun _ => false) (fun _ => false) [])) (.world gained)

theorem later_edit_does_not_lend : Barred (after edited (.edit 3 (fun _ => true) (fun _ => false) [])) 2 0 :=
  .limit (by simp [after, takeUp, touched, edited, before])

end Plumbline.Authors
