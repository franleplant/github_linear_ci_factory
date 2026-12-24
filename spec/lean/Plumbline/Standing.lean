/-!
# Standing answers (NAV-14, LIFE-6)

A person says yes in advance to one kind of action, in some places, for so many
things, until some time. A question that would do no more is settled without
asking anyone, and the run that asked is then held to those limits. Once the
answer has ended it lets nobody do anything more.

This follows one run and one kind of action. Everything the run does counts
together, however many questions it asks. A person who agrees to a single
question names the things it is about. Things that do not exist yet when they
agree are left out, and so are helpers and other runs that the run starts.
-/
namespace Plumbline.Standing

structure Answer where
  /-- A changed answer is a new one, and ends the one it replaces. -/
  id : Nat
  places : List Nat
  most : Nat
  until_ : Nat
  setter : Nat
  deriving DecidableEq, Repr

structure Question where
  /-- What it would touch, found by trying it: each thing and its place. `none`
  if that could not be found out. -/
  touches : Option (List (Nat × Nat))
  /-- The option approves something (FAC-9), accepts something from outside
  (ACC-14), or needs a person's own confirmation (ACC-11). -/
  approves : Bool := false
  accepts : Bool := false
  needsPerson : Bool := false
  /-- A person asked it again. -/
  again : Bool := false
  deriving DecidableEq, Repr

structure State where
  /-- The standing answers that settled a question of this run, as they were. -/
  grants : List Answer := []
  /-- Answers that were removed or replaced, or whose author may no longer answer. -/
  ended : List Nat := []
  /-- The things that people agreed to when they were asked. -/
  byHand : List Nat := []
  /-- What it did, each thing and its place once. -/
  did : List (Nat × Nat) := []

inductive Cmd where
  /-- `may`: whoever set the answer could answer this question now. -/
  | ask (q : Question) (a : Answer) (may : Bool)
  | agree (things : List Nat)
  | end_ (answer : Nat)
  | act (thing place : Nat)
  deriving DecidableEq, Repr

inductive Refusal where
  /-- A person has to answer. -/
  | toPerson
  /-- It goes beyond what let the run go on. -/
  | beyond
  deriving DecidableEq, Repr

/-- Whether a standing answer settles a question. -/
def settles (now : Nat) (q : Question) (a : Answer) (may : Bool) : Bool :=
  match q.touches with
  | none => false
  | some ts => ts.all (fun t => a.places.contains t.2) && ts.length ≤ a.most && now < a.until_ && may &&
      !q.approves && !q.accepts && !q.needsPerson && !q.again

/-- What counts toward a limit: all that no person agreed to by itself. -/
def counted (byHand : List Nat) (t : Nat × Nat) : Bool := !byHand.contains t.1

def with_ (s : State) (t : Nat × Nat) : List (Nat × Nat) := if s.did.contains t then s.did else t :: s.did

/-- One answer that has not ended has to allow it by itself: this place, now, and no more things
than it covers, wherever they are. Limits of different answers do not mix. -/
def fits (s : State) (now : Nat) (t : Nat × Nat) (a : Answer) : Bool :=
  !s.ended.contains a.id && a.places.contains t.2 && now < a.until_ && (with_ s t).countP (counted s.byHand) ≤ a.most

def step (s : State) (now : Nat) : Cmd → Except Refusal State
  | .ask q a may => if !s.ended.contains a.id && settles now q a may then .ok { s with grants := a :: s.grants } else .error .toPerson
  | .agree things => .ok { s with byHand := things ++ s.byHand }
  | .end_ a => .ok { s with ended := a :: s.ended }
  | .act x p =>
    if s.byHand.contains x || s.grants.any (fits s now (x, p)) then .ok { s with did := with_ s (x, p) }
    else .error .beyond

inductive Reachable : State → Prop where
  | init : Reachable {}
  | step {s s'} (now : Nat) (c : Cmd) : Reachable s → step s now c = .ok s' → Reachable s'

/-- LIFE-6, NAV-14: what a standing answer settles is within it, and is never an
approval, something from outside, what a person has to confirm, or what a person
asked again. -/
theorem settles_only_within {now : Nat} {q : Question} {a : Answer} {may : Bool} (h : settles now q a may = true) :
    may = true ∧ now < a.until_ ∧ q.approves = false ∧ q.accepts = false ∧ q.needsPerson = false ∧ q.again = false ∧
      ∃ ts, q.touches = some ts ∧ ts.length ≤ a.most ∧ ∀ t ∈ ts, t.2 ∈ a.places := by
  cases ht : q.touches with
  | none => simp [settles, ht] at h
  | some ts =>
    simp only [settles, ht, Bool.and_eq_true, decide_eq_true_eq, List.all_eq_true, List.contains_iff_mem,
      Bool.not_eq_true'] at h
    obtain ⟨⟨⟨⟨⟨⟨⟨hp, hm⟩, hn⟩, hy⟩, h1⟩, h2⟩, h3⟩, h4⟩ := h
    exact ⟨hy, hn, h1, h2, h3, h4, ts, rfl, hm, hp⟩

/-- How many things the run did in place `p` that no person agreed to by itself. -/
def inPlace (s : State) (p : Nat) : Nat := s.did.countP fun t => counted s.byHand t && t.2 = p

theorem inPlace_le {byHand : List Nat} {did : List (Nat × Nat)} {p : Nat} :
    did.countP (fun t => counted byHand t && t.2 = p) ≤ did.countP (counted byHand) :=
  List.countP_mono_left fun t _ h => by simp only [Bool.and_eq_true] at h; exact h.1

/-- NAV-14: whatever a run asks and does, and however many answers let it go on,
in each place it does no more things than one single answer allows there, apart
from what people agreed to themselves. -/
theorem held_to_one {s : State} (h : Reachable s) (p : Nat) :
    inPlace s p = 0 ∨ ∃ a ∈ s.grants, p ∈ a.places ∧ inPlace s p ≤ a.most := by
  induction h with
  | init => exact .inl rfl
  | @step s s' now c _ hs ih =>
    cases c with
    | ask q a may =>
      simp only [step] at hs
      split at hs <;> cases hs
      rcases ih with h | ⟨b, hb, h⟩
      · exact .inl h
      · exact .inr ⟨b, List.mem_cons_of_mem _ hb, h⟩
    | agree things =>
      simp only [step] at hs
      cases hs
      have : inPlace { s with byHand := things ++ s.byHand } p ≤ inPlace s p :=
        List.countP_mono_left fun t _ h => by
          simp only [counted, List.contains_eq_mem, List.mem_append, Bool.and_eq_true, Bool.not_eq_true',
            decide_eq_false_iff_not, not_or] at h ⊢
          exact ⟨h.1.2, h.2⟩
      rcases ih with h | ⟨b, hb, h, hl⟩
      · exact .inl (by omega)
      · exact .inr ⟨b, hb, h, by omega⟩
    | end_ a =>
      simp only [step] at hs
      cases hs
      exact ih
    | act x q =>
      simp only [step] at hs
      split at hs <;> cases hs
      rename_i hok
      by_cases hin : (x, q) ∈ s.did
      · simpa [inPlace, with_, hin] using ih
      · have hw : with_ s (x, q) = (x, q) :: s.did := by simp [with_, hin]
        by_cases hx : x ∈ s.byHand
        · simpa [inPlace, hw, counted, hx] using ih
        · by_cases hq : q = p
          · subst hq
            simp only [List.contains_eq_mem, hx, decide_false, Bool.false_or, List.any_eq_true, fits,
              Bool.and_eq_true, decide_eq_true_eq] at hok
            obtain ⟨a, ha, ⟨⟨_, hp⟩, _⟩, hl⟩ := hok
            exact .inr ⟨a, ha, hp, Nat.le_trans inPlace_le hl⟩
          · simpa [inPlace, hw, hq] using ih

/-- NAV-14: nothing is done in a place, or at a time, that neither a person nor a
standing answer allowed, and an answer that has ended allows nothing more. -/
theorem allowed_when_done {s s' : State} {now x p : Nat} (h : step s now (.act x p) = .ok s') :
    x ∈ s.byHand ∨ ∃ a ∈ s.grants, a.id ∉ s.ended ∧ p ∈ a.places ∧ now < a.until_ := by
  simp only [step] at h
  split at h
  · rename_i hok
    simp only [Bool.or_eq_true, List.any_eq_true, fits, Bool.and_eq_true,
      decide_eq_true_eq, Bool.not_eq_true', List.contains_eq_mem, decide_eq_false_iff_not] at hok
    rcases hok with h | ⟨a, ha, ⟨⟨he, hp⟩, hn⟩, _⟩
    · exact .inl h
    · exact .inr ⟨a, ha, he, hp, hn⟩
  · cases h

/-! ## Why limits do not mix

Answer `many` allows 50 things in place 1, and `few` allows 2 in place 2. If a
run that used both is held to the larger number in either place, it can do 50
things in place 2, which nobody allowed. -/

def many : Answer := ⟨1, [1], 50, 100, 7⟩
def few : Answer := ⟨2, [2], 2, 100, 8⟩
def mixed : Answer := ⟨3, many.places ++ few.places, max many.most few.most, 100, 7⟩

def run (cs : List (Nat × Cmd)) : Except Refusal State := cs.foldlM (fun s (now, c) => step s now c) {}

def refused : Except Refusal State → Option Refusal
  | .ok _ => none
  | .error r => some r

def one (thing place : Nat) : Question := { touches := some [(thing, place)] }
def both : List (Nat × Cmd) := [(1, .ask (one 10 1) many true), (1, .ask (one 20 2) few true)]
def three : List (Nat × Cmd) := [(2, .act 20 2), (2, .act 21 2), (2, .act 22 2)]

#guard refused (run (both ++ three)) = some .beyond
#guard refused (run (both ++ three.take 2)) = none
#guard refused (run ([(1, .ask (one 20 2) mixed true)] ++ three)) = none
-- A person agrees to one thing in place 3. That does not open place 3 for others.
#guard refused (run (both ++ [(2, .agree [30]), (2, .act 30 3)])) = none
#guard refused (run (both ++ [(2, .agree [30]), (2, .act 31 3)])) = some .beyond
-- What a person agreed to does not use up a limit.
#guard refused (run (both ++ [(2, .agree [22])] ++ three)) = none
#guard refused (run (both ++ [(100, .act 20 2)])) = some .beyond
-- The answer ends while the run is under way. Then the run asks, and a person agrees.
#guard refused (run (both ++ [(2, .act 20 2), (3, .end_ 2), (4, .act 21 2)])) = some .beyond
#guard refused (run (both ++ [(3, .end_ 2), (4, .ask (one 21 2) few true)])) = some .toPerson
#guard refused (run (both ++ [(3, .end_ 2), (4, .agree [21]), (4, .act 21 2)])) = none
-- Asking in small pieces does not get around the limit.
#guard refused (run ([(1, .ask (one 20 2) few true), (1, .ask (one 21 2) few true),
  (1, .ask (one 22 2) few true)] ++ three)) = some .beyond
#guard refused (run [(1, .ask { one 10 1 with approves := true } many true)]) = some .toPerson
#guard refused (run [(1, .ask { one 10 1 with again := true } many true)]) = some .toPerson
#guard refused (run [(1, .ask (one 10 1) many false)]) = some .toPerson
#guard refused (run [(1, .ask { touches := none } many true)]) = some .toPerson

end Plumbline.Standing
