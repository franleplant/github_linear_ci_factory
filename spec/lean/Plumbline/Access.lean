/-!
# Who may do what (G8, G9, G13, G15, ACC-5, ACC-11 to ACC-14, FAC-10, FAC-26, FAC-27)

`decide` is the single gate. Every route calls it, and the route is not one of
its inputs except where MCP-3 and ACC-11 say so.
-/
namespace Plumbline.Access

/-- ACC-13, columns from left to right. -/
inductive Level where
  | anyone | outsider | read | write | manage
  deriving DecidableEq, Repr

def Level.rank : Level → Nat
  | .anyone => 0 | .outsider => 1 | .read => 2 | .write => 3 | .manage => 4

/-- ACC-13, one for each row. -/
inductive Action where
  | view | comment | viewTranscript | editTickets | approve | startWorkflow | answerDecision
  | acceptUntrusted | changeWorkflow | storeSecret | useSecret | controlRuns | changeAccess
  | changePolicy | closeFlag | acceptRuleChange
  deriving DecidableEq, Repr

def Action.all : List Action :=
  [.view, .comment, .viewTranscript, .editTickets, .approve, .startWorkflow, .answerDecision,
    .acceptUntrusted, .changeWorkflow, .storeSecret, .useSecret, .controlRuns, .changeAccess, .changePolicy,
    .closeFlag, .acceptRuleChange]

theorem Action.mem_all (a : Action) : a ∈ Action.all := by cases a <;> decide

def Action.needs : Action → Level
  | .view => .anyone
  | .comment => .outsider
  | .viewTranscript => .read
  | .editTickets | .approve | .startWorkflow | .answerDecision | .acceptUntrusted => .write
  | .changeWorkflow | .storeSecret | .useSecret | .controlRuns | .changeAccess | .changePolicy | .closeFlag
  | .acceptRuleChange => .manage

/-- The rows marked "Person". -/
def Action.personOnly : Action → Bool
  | .acceptUntrusted | .useSecret | .changePolicy | .closeFlag | .acceptRuleChange => true
  | _ => false

inductive Route where
  | screen | mcp | api | commandLine | search | notification | preview
  deriving DecidableEq, Repr

inductive Actor where
  /-- A person confirming in Plumbline with their own sign-in. -/
  | person
  /-- An agent, or a token or client acting for a person (ACC-11). -/
  | program
  deriving DecidableEq, Repr

structure Request where
  actor : Actor
  /-- Access to the object concerned. `none` when it is private and they were
  not invited: levels `anyone` and `outsider` apply only to public objects. -/
  level : Option Level
  action : Action
  route : Route
  deriving DecidableEq, Repr

def allowed (r : Request) : Bool :=
  match r.level with
  | none => false
  | some l => r.action.needs.rank ≤ l.rank && (!r.action.personOnly || r.actor = .person)

/-- G8, G15: the same request through another route gets the same answer. -/
theorem same_on_every_route (r : Request) (route : Route) :
    allowed { r with route } = allowed r := rfl

/-- ACC-13: each level includes those to its left. -/
theorem levels_nest {r : Request} {l l' : Level} (h : r.level = some l) (hl : l.rank ≤ l'.rank)
    (ha : allowed r = true) : allowed { r with level := some l' } = true := by
  simp only [allowed, h, Bool.and_eq_true, decide_eq_true_eq] at ha ⊢
  exact ⟨Nat.le_trans ha.1 hl, ha.2⟩

/-- G8: without access to a private object nothing is allowed, not even
learning what it is. -/
theorem private_is_closed (r : Request) (h : r.level = none) : allowed r = false := by
  simp [allowed, h]

/-- ACC-11: a program never satisfies a rule that requires a person. -/
theorem program_is_not_a_person {r : Request} (h : r.actor = .program)
    (hp : r.action.personOnly = true) : allowed r = false := by
  cases hl : r.level <;> simp [allowed, h, hp, hl]

/-! ## Runs and delegation

Authority is a yes or no for each pair of an action and an object. `now` is
the moment of the action, because permissions change while a run goes on. -/

abbrev Authority := Action → Nat → Bool

def Authority.within (a b : Authority) : Prop := ∀ x o, a x o = true → b x o = true

/-- One run. `parent` is the grant of the agent that started it (FAC-10). -/
structure Run where
  workflow : Nat → Authority
  sponsor : Nat → Authority
  /-- What the person who asked may do, and what the workflow offers to people
  like them (FAC-26). -/
  asker : Nat → Authority
  offered : Nat → Authority

def runMay (r : Run) (now : Nat) : Authority := fun x o =>
  r.workflow now x o && r.sponsor now x o && (r.asker now x o || r.offered now x o)

/-- G9, at the moment of each action, so what the sponsor loses the run loses. -/
theorem run_within (r : Run) (now : Nat) :
    (runMay r now).within (r.workflow now) ∧ (runMay r now).within (r.sponsor now) := by
  constructor <;> intro x o h <;> simp only [runMay, Bool.and_eq_true] at h
  · exact h.1.1
  · exact h.1.2

/-- FAC-26: a person gets nothing through an agent that they could not do
themselves, unless the workflow offers it. -/
theorem no_borrowed_authority (r : Run) (now : Nat) {x : Action} {o : Nat}
    (h : runMay r now x o = true) (hno : r.asker now x o = false) : r.offered now x o = true := by
  simp only [runMay, hno, Bool.false_or, Bool.and_eq_true] at h
  exact h.2

/-- A tree of helpers, each given `grant` by the one that started it. -/
def helperMay (root : Authority) : List Authority → Authority
  | [] => root
  | grant :: rest => fun x o => grant x o && helperMay root rest x o

/-- FAC-10, ACC-12: however long the chain of helpers, none has more authority
than the run at its start. -/
theorem helpers_within (root : Authority) (chain : List Authority) :
    (helperMay root chain).within root := by
  induction chain with
  | nil => exact fun _ _ h => h
  | cons g rest ih =>
    intro x o h
    simp only [helperMay, Bool.and_eq_true] at h
    exact ih x o h.2

/-! ## Trust and secrets (G14, ACC-14) and where results may go (FAC-27) -/

/-- What a run did, in order. `source` is an object it read or executed. -/
inductive Did where
  | took (source : Nat) (trusted : Bool)
  | secret (named : Bool)
  | published (to : Nat)
  deriving DecidableEq, Repr

structure RunState where
  read : List Nat := []
  untrusted : Bool := false

/-- `readers o` are the people who can read `o`. `released` are the pairs of a
source and a place that an exception of FAC-27 allows. -/
structure World where
  people : List Nat
  readers : Nat → Nat → Bool
  released : Nat → Nat → Bool

def mayPublish (w : World) (s : RunState) (to : Nat) : Bool :=
  s.read.all fun src => w.released src to || w.people.all fun p => !w.readers to p || w.readers src p

def act (w : World) (s : RunState) : Did → Option RunState
  | .took src trusted => some { read := src :: s.read, untrusted := s.untrusted || !trusted }
  | .secret named => if named && !s.untrusted then some s else none
  | .published to => if mayPublish w s to then some s else none

def acts (w : World) (s : RunState) : List Did → Option RunState
  | [] => some s
  | d :: ds => (act w s d).bind fun s' => acts w s' ds

theorem untrusted_stays {w : World} {s s' : RunState} {ds : List Did} (h : acts w s ds = some s')
    (hu : s.untrusted = true) : s'.untrusted = true := by
  induction ds generalizing s with
  | nil => simp only [acts, Option.some.injEq] at h; exact h ▸ hu
  | cons d ds ih =>
    simp only [acts, Option.bind_eq_some_iff] at h
    obtain ⟨s₁, h₁, h₂⟩ := h
    refine ih h₂ ?_
    cases d <;> simp only [act] at h₁
    · cases h₁; simp [hu]
    · split at h₁ <;> cases h₁; exact hu
    · split at h₁ <;> cases h₁; exact hu

theorem acts_append {w : World} {s s' : RunState} {a b : List Did} (h : acts w s (a ++ b) = some s') :
    ∃ m, acts w s a = some m ∧ acts w m b = some s' := by
  induction a generalizing s with
  | nil => exact ⟨s, rfl, h⟩
  | cons d a ih =>
    simp only [List.cons_append, acts, Option.bind_eq_some_iff] at h
    obtain ⟨s₁, h₁, h₂⟩ := h
    obtain ⟨m, hm, hb⟩ := ih h₂
    exact ⟨m, by simp [acts, h₁, hm], hb⟩

/-- G14: once a run has taken in untrusted content, no secret is ever given to
it, whatever happened in between. And a step never gets one it did not name. -/
theorem no_secret_after_untrusted {w : World} {s s' : RunState} {before after : List Did}
    {src : Nat} {named : Bool} :
    acts w s (before ++ [.took src false] ++ after ++ [.secret named]) ≠ some s' := by
  intro h
  obtain ⟨m, hm, hs⟩ := acts_append h
  obtain ⟨m₁, hm₁, ha⟩ := acts_append hm
  obtain ⟨m₀, _, ht⟩ := acts_append hm₁
  have hu : m₁.untrusted = true := by
    simp only [acts, act, Option.bind_some, Option.some.injEq] at ht
    simp [← ht]
  have := untrusted_stays ha hu
  simp [acts, act, this] at hs

theorem no_unnamed_secret {w : World} {s : RunState} : act w s (.secret false) = none := by
  simp [act]

/-- FAC-27: whoever can read a result can read everything the run had read, or
an exception allowed that source to go there. -/
theorem results_do_not_leak {w : World} {s s' : RunState} {to : Nat}
    (h : act w s (.published to) = some s') :
    ∀ src ∈ s.read, w.released src to = true ∨
      ∀ p ∈ w.people, w.readers to p = true → w.readers src p = true := by
  simp only [act] at h
  split at h
  · rename_i hp
    simp only [mayPublish, List.all_eq_true, Bool.or_eq_true, Bool.not_eq_true'] at hp
    intro src hsrc
    rcases hp src hsrc with h' | h'
    · exact Or.inl h'
    · refine Or.inr fun p hpp hr => ?_
      rcases h' p hpp with h'' | h''
      · rw [hr] at h''; exact absurd h'' (by simp)
      · exact h''
  · cases h

end Plumbline.Access
