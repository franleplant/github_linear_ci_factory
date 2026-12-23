/-!
# Moving a protected branch (G1, G2, CODE-8, PR-5, MQ-1 to MQ-7, MQ-14)

The sequential rule: each command is one commit. `land` is the only command
that moves the branch, for the queue and for a direct merge alike. The moves
are kept as a log so that the guarantees can speak about every move ever made.
Interleaving with test runners and crashes is covered by `tla/MergeQueue.tla`.
-/
namespace Plumbline.Merge

/-- A pull request pinned at one version of its head. -/
structure Change where
  pr : Nat
  ver : Nat
  deriving DecidableEq, Repr

/-- Everything on the branch, in order. Two equal lists are the same contents. -/
abbrev Content := List Change

structure Result where
  content : Content
  check : Nat
  pass : Bool
  /-- The time in the queue it was run for. Queueing again starts new attempts
  (LIFE-2). -/
  entry : Nat := 0
  deriving DecidableEq, Repr

/-- One move of the branch, with what was true at that moment. -/
structure Move where
  before : Content
  batch : List Change
  required : List Nat
  results : List Result
  head : Nat → Nat
  approved : Nat → Option Nat
  waived : Nat → Bool

structure State where
  content : Content := []
  required : List Nat := []
  /-- How many times a failed check may be tried again (MQ-5). -/
  retries : Nat := 0
  results : List Result := []
  head : Nat → Nat := fun _ => 1
  approved : Nat → Option Nat := fun _ => none
  /-- A recorded bypass of approval that the policy permits (CODE-8). -/
  waived : Nat → Bool := fun _ => false
  queue : List Change := []
  moves : List Move := []

inductive Cmd where
  | require (checks : List Nat)
  | push (p : Nat)
  | approve (p ver : Nat)
  | withdraw (p : Nat)
  | waive (p : Nat)
  | enqueue (p : Nat)
  | remove (p : Nat)
  | result (content : Content) (check : Nat) (pass : Bool) (entry : Nat)
  | land (n : Nat)
  deriving DecidableEq, Repr

inductive Refusal where
  | merged | queued | notQueued | notApproved | outOfDate | untested | badInput
  deriving DecidableEq, Repr

/-- One entry's attempts at a check on exactly these contents, first one first. -/
def attempts (results : List Result) (c : Content) (check entry : Nat) : List Result :=
  results.filter fun r => r.content = c && r.check = check && r.entry = entry

/-- MQ-5: a check has passed if one of the allowed attempts on exactly these
contents passed. -/
def checkPassed (retries : Nat) (results : List Result) (c : Content) (check : Nat) : Bool :=
  results.any fun r => ((attempts results c check r.entry).take (retries + 1)).any (·.pass)

def isMerged (s : State) (p : Nat) : Bool := s.content.any (·.pr = p)
def isQueued (s : State) (p : Nat) : Bool := s.queue.any (·.pr = p)

/-- Everything the policy asks of a pull request apart from its checks. -/
def mayMerge (s : State) (c : Change) : Bool :=
  s.head c.pr = c.ver && (s.approved c.pr = some c.ver || s.waived c.pr)

def upd {β : Type} (f : Nat → β) (k : Nat) (v : β) : Nat → β := fun x => if x = k then v else f x

def step (s : State) : Cmd → Except Refusal State
  | .require checks => .ok { s with required := checks }
  | .push p =>
    if isMerged s p then .error .merged
    else .ok { s with
      head := upd s.head p (s.head p + 1), approved := upd s.approved p none,
      waived := upd s.waived p false, queue := s.queue.filter (·.pr ≠ p) }
  | .approve p ver =>
    if isMerged s p then .error .merged
    else if s.head p ≠ ver then .error .outOfDate
    else .ok { s with approved := upd s.approved p (some ver) }
  | .withdraw p =>
    if isMerged s p then .error .merged
    else .ok { s with approved := upd s.approved p none }
  | .waive p =>
    if isMerged s p then .error .merged
    else .ok { s with waived := upd s.waived p true }
  | .enqueue p =>
    let c := { pr := p, ver := s.head p }
    if isMerged s p then .error .merged
    else if isQueued s p then .error .queued
    else if !mayMerge s c then .error .notApproved
    else .ok { s with queue := s.queue ++ [c] }
  | .remove p =>
    if !isQueued s p then .error .notQueued
    else .ok { s with queue := s.queue.filter (·.pr ≠ p) }
  | .result content check pass entry =>
    .ok { s with results := s.results ++ [⟨content, check, pass, entry⟩] }
  | .land n =>
    let batch := s.queue.take n
    let after := s.content ++ batch
    if batch = [] then .error .badInput
    else if !batch.all (mayMerge s) then .error .notApproved
    else if !s.required.all (checkPassed s.retries s.results after) then .error .untested
    else .ok { s with
      content := after
      queue := s.queue.drop n
      moves := s.moves ++ [⟨s.content, batch, s.required, s.results, s.head, s.approved, s.waived⟩] }

inductive Reachable (retries : Nat) : State → Prop where
  | init : Reachable retries { retries }
  | step {s s'} (c : Cmd) : Reachable retries s → step s c = .ok s' → Reachable retries s'

/-- G1 for one move: every check required at that moment had passed on exactly
the contents the branch moved to, within the retry limit. -/
def Move.tested (retries : Nat) (m : Move) : Prop :=
  ∀ check ∈ m.required, checkPassed retries m.results (m.before ++ m.batch) check = true

/-- G2 for one move: each pull request in it was at its current head and
approved at that version, or had a recorded bypass of approval. -/
def Move.allowed (m : Move) : Prop :=
  ∀ c ∈ m.batch, m.head c.pr = c.ver ∧ (m.approved c.pr = some c.ver ∨ m.waived c.pr = true)

/-- The moves in order lead from an empty branch to the current one, so
nothing else ever moved it. -/
def follows : Content → List Move → Content → Prop
  | c, [], c' => c = c'
  | c, m :: ms, c' => m.before = c ∧ follows (m.before ++ m.batch) ms c'

theorem follows_snoc {c c' : Content} {ms : List Move} {m : Move} (h : follows c ms c')
    (hm : m.before = c') : follows c (ms ++ [m]) (m.before ++ m.batch) := by
  induction ms generalizing c with
  | nil => simp only [follows] at h; subst h; simp [follows, hm]
  | cons a ms ih => exact ⟨h.1, ih h.2⟩

structure Inv (n : Nat) (s : State) : Prop where
  retries : s.retries = n
  tested : ∀ m ∈ s.moves, m.tested n
  allowed : ∀ m ∈ s.moves, m.allowed
  history : follows [] s.moves s.content
  once : ((s.content ++ s.queue).map (·.pr)).Nodup

theorem nodup_filter_right {a b : List Change} (p : Nat) (h : ((a ++ b).map (·.pr)).Nodup) :
    ((a ++ b.filter fun x : Change => x.pr ≠ p).map (·.pr)).Nodup := by
  refine List.Nodup.sublist ?_ h
  exact List.Sublist.map _ ((List.Sublist.refl a).append List.filter_sublist)

theorem inv_step {retries : Nat} {s s' : State} (h : Inv retries s) {c : Cmd}
    (hs : step s c = .ok s') : Inv retries s' := by
  cases c <;> simp only [step] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; exact ⟨h.retries, h.tested, h.allowed, h.history, h.once⟩)
    | (cases hs; exact ⟨h.retries, h.tested, h.allowed, h.history, nodup_filter_right _ h.once⟩)
    | skip
  · rename_i p hm hq _
    cases hs
    refine ⟨h.retries, h.tested, h.allowed, h.history, ?_⟩
    have hnew : p ∉ (s.content ++ s.queue).map (·.pr) := by
      simp only [isMerged, isQueued, List.any_eq_true, decide_eq_true_eq] at hm hq
      simp only [List.map_append, List.mem_append, List.mem_map]
      rintro (⟨x, hx, rfl⟩ | ⟨x, hx, rfl⟩)
      · exact hm ⟨x, hx, rfl⟩
      · exact hq ⟨x, hx, rfl⟩
    show ((s.content ++ (s.queue ++ [Change.mk p (s.head p)])).map (·.pr)).Nodup
    rw [← List.append_assoc, List.map_append, List.nodup_append]
    refine ⟨h.once, by simp, ?_⟩
    intro a ha b hb
    simp only [List.map_cons, List.map_nil, List.mem_singleton] at hb
    rintro rfl
    exact hnew (hb ▸ ha)
  · rename_i n _ hall htest
    cases hs
    have hall : ∀ c ∈ s.queue.take n, mayMerge s c = true := by simpa using hall
    have htest : ∀ k ∈ s.required, checkPassed s.retries s.results (s.content ++ s.queue.take n) k = true := by
      simpa using htest
    refine ⟨h.retries, ?_, ?_, follows_snoc h.history rfl, ?_⟩
    · intro m hm
      rcases List.mem_append.1 hm with hm | hm
      · exact h.tested m hm
      · rw [List.mem_singleton.1 hm]
        intro k hk
        rw [← h.retries]
        exact htest k hk
    · intro m hm
      rcases List.mem_append.1 hm with hm | hm
      · exact h.allowed m hm
      · rw [List.mem_singleton.1 hm]
        intro c hc
        simpa [mayMerge] using hall c hc
    · show ((s.content ++ s.queue.take n ++ s.queue.drop n).map (·.pr)).Nodup
      rw [List.append_assoc, List.take_append_drop]
      exact h.once

theorem inv_reachable {retries : Nat} {s : State} (h : Reachable retries s) : Inv retries s := by
  induction h with
  | init => exact ⟨rfl, by simp, by simp, rfl, by simp⟩
  | step c _ hs ih => exact inv_step ih hs

/-- G1: the branch only ever moved to contents that had passed every check
required at that moment. No command, including a bypass, avoids this. -/
theorem only_tested {retries : Nat} {s : State} (h : Reachable retries s) :
    follows [] s.moves s.content ∧ ∀ m ∈ s.moves, m.tested retries :=
  ⟨(inv_reachable h).history, (inv_reachable h).tested⟩

/-- G2: every pull request that merged met the policy when it merged. -/
theorem only_allowed {retries : Nat} {s : State} (h : Reachable retries s) :
    ∀ m ∈ s.moves, m.allowed := (inv_reachable h).allowed

/-- G2: no pull request is on the branch twice. -/
theorem merged_once {retries : Nat} {s : State} (h : Reachable retries s) :
    (s.content.map (·.pr)).Nodup := by
  have := (inv_reachable h).once
  rw [List.map_append, List.nodup_append] at this
  exact this.1

/-- A result reported later never takes back a pass, so a check that counted
when the queue looked still counts when it lands. -/
theorem pass_stays {retries : Nat} {results : List Result} {c : Content} {k : Nat} (r : Result)
    (h : checkPassed retries results c k = true) : checkPassed retries (results ++ [r]) c k = true := by
  simp only [checkPassed, List.any_eq_true] at h ⊢
  obtain ⟨y, hy, x, hx, hp⟩ := h
  refine ⟨y, List.mem_append_left _ hy, x, ?_, hp⟩
  rw [attempts, List.filter_append, List.take_append]
  exact List.mem_append_left _ hx

/-- A check that passed did pass on exactly these contents at least once. -/
theorem passed_on_these {retries : Nat} {results : List Result} {c : Content} {k : Nat}
    (h : checkPassed retries results c k = true) :
    ∃ r ∈ results, r.content = c ∧ r.check = k ∧ r.pass = true := by
  simp only [checkPassed, List.any_eq_true] at h
  obtain ⟨_, _, x, hx, hp⟩ := h
  have := List.mem_filter.1 (List.mem_of_mem_take hx)
  simp only [Bool.and_eq_true, decide_eq_true_eq] at this
  exact ⟨x, this.1, this.2.1.1, this.2.1.2, hp⟩

end Plumbline.Merge
