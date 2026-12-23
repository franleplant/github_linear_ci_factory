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
  cases : List (Nat × Nat)
  since : Nat → Nat

/-- What a pull request itself contains. Two that are equal have the same files.
`first p` is what `p` was opened with. -/
inductive Files where
  | first (p : Nat)
  | named (n : Nat)
  deriving DecidableEq, Repr

/-- The limit in MQ-5 unless policy sets another. -/
def usualLimit : Nat := 3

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
  /-- Failing cases recorded in runs of a pull request, as pairs of the pull
  request and the check that runs the case again (MQ-5). -/
  cases : List (Nat × Nat) := []
  /-- Cases that can no longer be run for a pull request, accepted as such. -/
  accepted : List (Nat × Nat) := []
  /-- Which files were pushed to which pull request, oldest first. -/
  had : List (Nat × Files) := []
  /-- How many results there were when a pull request was last queued. The later
  ones belong to its present entry. -/
  since : Nat → Nat := fun _ => 0
  /-- What each pull request itself contains now. An empty commit is a new
  version with the same files. -/
  files : Nat → Files := .first
  /-- Every removal for a failed or timed-out check: the pull request, and what
  it contained. -/
  failed : List (Nat × Files) := []
  /-- How many such removals of the same files there can be before the pull
  request is refused. `none` if policy sets no limit. -/
  limit : Option Nat := some usualLimit
  /-- Refused contents that a person with manage access allowed one more try. -/
  oneMore : List (Nat × Files) := []
  /-- It merges with no person involved (FAC-25). -/
  unattended : Nat → Bool := fun _ => false
  moves : List Move := []

inductive Cmd where
  | require (checks : List Nat)
  | push (p : Nat) (files : Files)
  | approve (p ver : Nat)
  | withdraw (p : Nat)
  | waive (p : Nat)
  | enqueue (p : Nat)
  /-- `failed`: because of a failed or timed-out check, and not for another reason. -/
  | remove (p : Nat) (failed : Bool)
  | result (content : Content) (check : Nat) (pass : Bool) (entry : Nat)
  /-- A run of `p` found a failing case, which `case` runs again. -/
  | record (p case : Nat)
  /-- The case can no longer be run, and that was accepted as a weakened check (EV-10). -/
  | retire (p case : Nat)
  | setLimit (limit : Option Nat)
  /-- Someone with manage access allows one more try for refused contents. -/
  | allowTry (p : Nat)
  | setUnattended (p : Nat) (unattended : Bool)
  | land (n : Nat)
  deriving DecidableEq, Repr

inductive Refusal where
  | merged | queued | notQueued | notApproved | outOfDate | untested | caseUntested | tooOften | badInput
  deriving DecidableEq, Repr

/-- One entry's attempts at a check on exactly these contents, first one first. -/
def attempts (results : List Result) (c : Content) (check entry : Nat) : List Result :=
  results.filter fun r => r.content = c && r.check = check && r.entry = entry

/-- MQ-5: a check has passed if one of the allowed attempts on exactly these
contents passed. -/
def checkPassed (retries : Nat) (results : List Result) (c : Content) (check : Nat) : Bool :=
  results.any fun r => ((attempts results c check r.entry).take (retries + 1)).any (·.pass)

/-- MQ-5: every failing case recorded for a pull request in the batch has passed
on exactly these contents since that pull request was last queued. -/
def casesPassed (retries : Nat) (cases : List (Nat × Nat)) (since : Nat → Nat) (results : List Result)
    (batch : List Change) (c : Content) : Bool :=
  cases.all fun k => !batch.any (·.pr = k.1) || checkPassed retries (results.drop (since k.1)) c k.2

/-- FAC-25: the limit cannot be removed for changes that merge unattended. -/
def limitFor (s : State) (p : Nat) : Option Nat :=
  if s.unattended p then some (s.limit.getD usualLimit) else s.limit

/-- How often a pull request failed with the files it has now. If it merges
unattended, those of every pull request with the same files count (FAC-25). -/
def failures (s : State) (p : Nat) : Nat :=
  s.failed.countP fun x => x.2 = s.files p && (x.1 = p || s.unattended p)

def atLimit (s : State) (p : Nat) : Bool :=
  match limitFor s p with | none => false | some n => n ≤ failures s p

/-- MQ-5: whether a pull request is refused for having failed too often. -/
def tooOften (s : State) (p : Nat) : Bool := atLimit s p && !s.oneMore.contains (p, s.files p)

def isMerged (s : State) (p : Nat) : Bool := s.content.any (·.pr = p)
def isQueued (s : State) (p : Nat) : Bool := s.queue.any (·.pr = p)

/-- Everything the policy asks of a pull request apart from its checks. -/
def mayMerge (s : State) (c : Change) : Bool :=
  s.head c.pr = c.ver && (s.approved c.pr = some c.ver || s.waived c.pr)

def upd {β : Type} (f : Nat → β) (k : Nat) (v : β) : Nat → β := fun x => if x = k then v else f x

/-- Whether `p` had the files that `q` has now, before `q` had them. -/
def earlier (s : State) (p q : Nat) : Bool :=
  p ≠ q && s.files q ≠ .first q && (s.files q = .first p || (s.had.takeWhile (· ≠ (q, s.files q))).contains (p, s.files q))

/-- MQ-5: a pull request with the same files as an earlier one takes over the
failing cases recorded there, except those accepted as no longer possible in it. -/
def inherited (s : State) (q : Nat) : List (Nat × Nat) :=
  (s.cases.filter fun k => earlier s k.1 q && !s.cases.contains (q, k.2) && !s.accepted.contains (q, k.2)).map
    fun k => (q, k.2)

def takeOver (s : State) (q : Nat) : State := { s with cases := s.cases ++ inherited s q }

def step (s : State) : Cmd → Except Refusal State
  | .require checks => .ok { s with required := checks }
  | .push p files =>
    if isMerged s p then .error .merged
    else .ok <| takeOver (q := p) { s with
      head := upd s.head p (s.head p + 1), had := s.had ++ [(p, files)], files := upd s.files p files, approved := upd s.approved p none,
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
    else if tooOften s p then .error .tooOften
    else .ok <| takeOver (q := p) { s with
      queue := s.queue ++ [c], since := upd s.since p s.results.length }
  | .remove p failed =>
    if !isQueued s p then .error .notQueued
    else .ok { s with
      queue := s.queue.filter (·.pr ≠ p)
      failed := if failed then s.failed ++ [(p, s.files p)] else s.failed
      oneMore := if failed then s.oneMore.filter (· ≠ (p, s.files p)) else s.oneMore }
  | .result content check pass entry =>
    .ok { s with results := s.results ++ [⟨content, check, pass, entry⟩] }
  | .record p case =>
    if isMerged s p then .error .merged
    else .ok { s with cases := if s.cases.contains (p, case) then s.cases else s.cases ++ [(p, case)] }
  | .retire p case =>
    if !s.cases.contains (p, case) then .error .badInput
    else .ok { s with cases := s.cases.filter (· ≠ (p, case)), accepted := s.accepted ++ [(p, case)] }
  | .setLimit limit => .ok { s with limit }
  | .allowTry p =>
    if !tooOften s p then .error .badInput
    else .ok { s with oneMore := s.oneMore ++ [(p, s.files p)] }
  | .setUnattended p u =>
    -- Whoever is queued was counted the other way, so it leaves the queue first.
    if isQueued s p then .error .queued
    else .ok { s with unattended := upd s.unattended p u }
  | .land n =>
    let batch := s.queue.take n
    let after := s.content ++ batch
    if batch = [] then .error .badInput
    else if !batch.all (mayMerge s) then .error .notApproved
    else if !s.required.all (checkPassed s.retries s.results after) then .error .untested
    else if !casesPassed s.retries s.cases s.since s.results batch after then .error .caseUntested
    else .ok { s with
      content := after
      queue := s.queue.drop n
      moves := s.moves ++ [⟨s.content, batch, s.required, s.results, s.head, s.approved, s.waived,
        s.cases, s.since⟩] }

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

/-- MQ-5 for one move: every failing case recorded for a pull request in it had
passed on exactly the contents the branch moved to, since it was last queued. -/
def Move.casesRun (retries : Nat) (m : Move) : Prop :=
  ∀ c ∈ m.batch, ∀ k, (c.pr, k) ∈ m.cases →
    checkPassed retries (m.results.drop (m.since c.pr)) (m.before ++ m.batch) k = true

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
  casesRun : ∀ m ∈ s.moves, m.casesRun n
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
    | (cases hs; exact ⟨h.retries, h.tested, h.casesRun, h.allowed, h.history, h.once⟩)
    | (cases hs; exact ⟨h.retries, h.tested, h.casesRun, h.allowed, h.history, nodup_filter_right _ h.once⟩)
    | skip
  · rename_i p hm hq _ _
    cases hs
    refine ⟨h.retries, h.tested, h.casesRun, h.allowed, h.history, ?_⟩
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
  · rename_i n _ hall htest hcase
    cases hs
    have hall : ∀ c ∈ s.queue.take n, mayMerge s c = true := by simpa using hall
    have htest : ∀ k ∈ s.required, checkPassed s.retries s.results (s.content ++ s.queue.take n) k = true := by
      simpa using htest
    simp only [Bool.not_eq_true', Bool.not_eq_false] at hcase
    refine ⟨h.retries, ?_, ?_, ?_, follows_snoc h.history rfl, ?_⟩
    · intro m hm
      rcases List.mem_append.1 hm with hm | hm
      · exact h.tested m hm
      · rw [List.mem_singleton.1 hm]
        intro k hk
        rw [← h.retries]
        exact htest k hk
    · intro m hm
      rcases List.mem_append.1 hm with hm | hm
      · exact h.casesRun m hm
      · rw [List.mem_singleton.1 hm]
        intro c hc k hk
        rw [← h.retries]
        have := List.all_eq_true.1 hcase _ hk
        simp only [Bool.or_eq_true, Bool.not_eq_true'] at this
        rcases this with hno | hp
        · exact absurd (List.any_eq_false.1 hno c hc) (by simp)
        · exact hp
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
  | init => exact ⟨rfl, by simp, by simp, by simp, rfl, by simp⟩
  | step c _ hs ih => exact inv_step ih hs

/-- G1: the branch only ever moved to contents that had passed every check
required at that moment. No command, including a bypass, avoids this. -/
theorem only_tested {retries : Nat} {s : State} (h : Reachable retries s) :
    follows [] s.moves s.content ∧ ∀ m ∈ s.moves, m.tested retries :=
  ⟨(inv_reachable h).history, (inv_reachable h).tested⟩

/-- MQ-5: nothing ever merged while a failing case recorded for it had not
passed again, in its last time in the queue, on the contents that landed. -/
theorem recorded_cases_pass {retries : Nat} {s : State} (h : Reachable retries s) :
    ∀ m ∈ s.moves, m.casesRun retries := (inv_reachable h).casesRun

/-- MQ-5: a recorded case stays, whatever is pushed, removed or queued again,
until someone accepts that it can no longer be run. -/
theorem case_stays {s s' : State} {c : Cmd} (hs : step s c = .ok s') {p k : Nat}
    (hk : (p, k) ∈ s.cases) (hc : c ≠ .retire p k) : (p, k) ∈ s'.cases := by
  cases c <;> simp only [step] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; exact hk)
    | (cases hs; exact List.mem_append_left _ hk)
    | (cases hs; refine List.mem_filter.2 ⟨hk, ?_⟩
       simp only [ne_eq, decide_eq_true_eq]
       intro he; cases he; exact hc rfl)

/-- What a command adds to the failures that count. -/
def newFailure (s : State) : Cmd → List (Nat × Files)
  | .remove p true => [(p, s.files p)]
  | _ => []

theorem takeOver_all {s : State} {p q k : Nat} (hk : (p, k) ∈ s.cases) (he : earlier s p q = true)
    (ha : (q, k) ∉ s.accepted) : (q, k) ∈ (takeOver s q).cases := by
  by_cases h : (q, k) ∈ s.cases
  · exact List.mem_append_left _ h
  · refine List.mem_append_right _ (List.mem_map.2 ⟨(p, k), List.mem_filter.2 ⟨hk, ?_⟩, rfl⟩)
    simp [he, h, ha]

/-- MQ-5: whenever a pull request enters the queue, it has every failing case
recorded for an earlier one with the same files. With `recorded_cases_pass` and
`case_stays`, it cannot merge past them, now or with other files later. -/
theorem cases_taken_over {s s' : State} {p q k : Nat} (hs : step s (.enqueue q) = .ok s')
    (hk : (p, k) ∈ s.cases) (he : earlier s p q = true) (ha : (q, k) ∉ s.accepted) :
    (q, k) ∈ s'.cases := by
  simp only [step] at hs
  repeat (split at hs; · cases hs)
  cases hs
  exact takeOver_all hk he ha

/-- MQ-5: exactly the removals for a failed check are counted, each for the files
the pull request had, and nothing takes one back. -/
theorem failures_counted {s s' : State} {c : Cmd} (hs : step s c = .ok s') :
    s'.failed = s.failed ++ newFailure s c := by
  cases c <;> simp only [step] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; simp [newFailure, takeOver]; done)
    | (cases hs; simp_all [newFailure]; done)

theorem atLimit_grows {s s' : State} {p : Nat} (hl : limitFor s' p = limitFor s p)
    (hf : failures s p ≤ failures s' p) (h : atLimit s p = true) : atLimit s' p = true := by
  simp only [atLimit, hl] at h ⊢
  split at h
  · simp at h
  · simp only [decide_eq_true_eq] at h ⊢
    exact Nat.le_trans h hf

/-- MQ-5: contents that failed as often as the limit allows are not queued,
unless one more try was allowed. -/
theorem queue_limit {s s' : State} {p : Nat} (hs : step s (.enqueue p) = .ok s') :
    tooOften s p = false := by
  simp only [step] at hs
  repeat (split at hs; · cases hs)
  simp_all

/-- MQ-5: a pull request stays refused until new files are pushed to it, policy
changes, or someone allows one more try for it, whatever else happens. In
particular, a move of the branch does not help, and neither does a commit that
changes nothing. -/
theorem refusal_lasts {s s' : State} {c : Cmd} {p : Nat} (hs : step s c = .ok s')
    (hr : tooOften s p = true) (hl : ∀ l, c ≠ .setLimit l) (hu : ∀ u, c ≠ .setUnattended p u)
    (ht : c ≠ .allowTry p) (hp : ∀ f, c = .push p f → f = s.files p) : tooOften s' p = true := by
  have hkeep : s'.limit = s.limit ∧ s'.files p = s.files p ∧ s'.unattended p = s.unattended p ∧
      ((p, s.files p) ∈ s'.oneMore → (p, s.files p) ∈ s.oneMore) := by
    cases c <;> simp only [step] at hs <;> repeat' split at hs
    all_goals first
      | (cases hs; done)
      | (cases hs; exact ⟨rfl, rfl, rfl, id⟩)
      | exact absurd rfl (hl _)
      | (cases hs; exact ⟨rfl, rfl, rfl, fun h => (List.mem_filter.1 h).1⟩)
      | (cases hs
         refine ⟨rfl, ?_, rfl, id⟩
         simp only [takeOver, upd]
         split
         · rename_i he; subst he; exact hp _ rfl
         · rfl)
      | (cases hs
         refine ⟨rfl, rfl, ?_, id⟩
         simp only [upd]
         split
         · rename_i he; subst he; exact absurd rfl (hu _)
         · rfl)
      | (cases hs
         refine ⟨rfl, rfl, rfl, fun h => ?_⟩
         rcases List.mem_append.1 h with h | h
         · exact h
         · cases List.mem_singleton.1 h; exact absurd rfl ht)
  have hgrow : failures s p ≤ failures s' p := by
    simp only [failures, hkeep.2.1, hkeep.2.2.1, failures_counted hs, List.countP_append]
    omega
  simp only [tooOften, hkeep.2.1, Bool.and_eq_true, Bool.not_eq_true', ← Bool.not_eq_true,
    List.contains_iff_mem] at hr ⊢
  exact ⟨atLimit_grows (by simp [limitFor, hkeep.1, hkeep.2.2.1]) hgrow hr.1,
    fun h => hr.2 (hkeep.2.2.2 h)⟩

/-- MQ-5: one more try is one. When it fails, the pull request is refused again. -/
theorem one_more_is_one {s s' : State} {p : Nat} (hs : step s (.remove p true) = .ok s')
    (hl : atLimit s p = true) : tooOften s' p = true := by
  simp only [step] at hs
  split at hs
  · cases hs
  cases hs
  simp only [tooOften, Bool.and_eq_true]
  refine ⟨atLimit_grows (s := s) rfl ?_ hl, by simp⟩
  simp only [failures, ite_true, List.countP_append]
  omega

/-- FAC-25: without a person involved there is always a limit. -/
theorem unattended_limited {s : State} {p : Nat} (h : s.unattended p = true) :
    (limitFor s p).isSome = true := by simp [limitFor, h]

/-- FAC-25: for changes that merge unattended, a second pull request with the
same files has reached the limit exactly when the first has. -/
theorem new_pull_request_no_help {s : State} {p q : Nat} (hp : s.unattended p = true)
    (hq : s.unattended q = true) (hf : s.files q = s.files p) : atLimit s q = atLimit s p := by
  simp [atLimit, limitFor, failures, hp, hq, hf]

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

/-! ## An example, so that the rules above are not true only of nothing -/

def run (cs : List Cmd) : Except Refusal State := cs.foldlM step { retries := 1 }

def refused : Except Refusal State → Option Refusal
  | .ok _ => none
  | .error r => some r

/-- Check 7 fails and its retry passes. Its recorded case, 8, passes too, but the
pull request leaves the queue and is queued again. -/
def again : List Cmd :=
  let c := [⟨1, 1⟩]
  [.require [7], .approve 1 1, .enqueue 1, .result c 7 false 1, .record 1 8, .result c 7 true 1,
    .result c 8 true 1, .remove 1 true, .enqueue 1, .result c 7 true 2]

-- The pass of the case in the earlier entry does not count in the new one.
#guard refused (run (again ++ [.land 1])) = some .caseUntested
#guard refused (run (again ++ [.result [⟨1, 1⟩] 8 false 2, .land 1])) = some .caseUntested
#guard refused (run (again ++ [.result [⟨1, 1⟩] 8 true 2, .land 1])) = none
#guard refused (run (again ++ [.retire 1 8, .land 1])) = none
-- New commits do not clear it.
#guard refused (run (again ++ [.push 1 (.named 1), .approve 1 2, .enqueue 1, .result [⟨1, 2⟩] 7 true 3, .land 1]))
  = some .caseUntested
-- Removed for a failed check three times, and then refused. An empty commit does not help. New files do.
def thrice : List Cmd := again ++ [.remove 1 true, .enqueue 1, .remove 1 true]
#guard refused (run (thrice ++ [.enqueue 1])) = some .tooOften
#guard refused (run (thrice ++ [.push 1 (.first 1), .approve 1 2, .enqueue 1])) = some .tooOften
#guard refused (run (thrice ++ [.push 1 (.named 1), .approve 1 2, .enqueue 1])) = none
-- The same files are refused when they come back.
#guard refused (run (thrice ++ [.push 1 (.named 1), .push 1 (.first 1), .approve 1 3, .enqueue 1])) = some .tooOften
-- A second pull request with the same files takes over the case, and keeps it when its files change.
def copied : List Cmd := again ++ [.push 2 (.first 1)]
def landSecond (v : Nat) : List Cmd :=
  [.approve 2 v, .enqueue 2, .remove 1 false, .result [⟨2, v⟩] 7 true 9, .land 1]
#guard refused (run (copied ++ landSecond 2)) = some .caseUntested
#guard refused (run (copied ++ .push 2 (.named 1) :: landSecond 3)) = some .caseUntested
#guard refused (run (copied ++ .push 2 (.named 1) :: .retire 2 8 :: landSecond 3)) = none
-- Also one recorded there after it was opened. Other files, or an earlier pull request, take over nothing.
#guard refused (run (copied ++ .retire 2 8 :: .record 1 9 :: landSecond 2)) = some .caseUntested
#guard refused (run (again ++ .push 2 (.named 1) :: landSecond 2)) = none
#guard refused (run ([.require [7], .push 2 (.first 1), .record 2 8, .approve 1 1, .enqueue 1,
  .result [⟨1, 1⟩] 7 true 1, .land 1])) = none
-- One more try is one, and only for what is refused.
#guard refused (run (thrice ++ [.allowTry 1, .enqueue 1])) = none
#guard refused (run (thrice ++ [.allowTry 1, .enqueue 1, .remove 1 false, .enqueue 1])) = none
#guard refused (run (thrice ++ [.allowTry 1, .enqueue 1, .remove 1 true, .enqueue 1])) = some .tooOften
#guard refused (run (again ++ [.allowTry 1])) = some .badInput
-- A second pull request with the same files starts again, unless it merges unattended.
def second : List Cmd := thrice ++ [.push 2 (.first 1), .approve 2 2]
#guard refused (run (second ++ [.enqueue 2])) = none
#guard refused (run (second ++ [.setUnattended 2 true, .enqueue 2])) = some .tooOften
#guard refused (run (second ++ [.setLimit none, .enqueue 1])) = none
#guard refused (run (second ++ [.setUnattended 2 true, .setLimit none, .enqueue 2])) = some .tooOften
#guard refused (run (thrice ++ [.setLimit (some 4), .enqueue 1])) = none
-- Removals for other reasons do not count.
#guard refused (run (again ++ [.remove 1 true, .enqueue 1, .remove 1 false, .enqueue 1])) = none

end Plumbline.Merge
