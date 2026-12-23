import Plumbline.Waits
/-!
# Tickets and leases (G3, G4, G5, TKT-5, TKT-7, TKT-9, TKT-11, TKT-12, TKT-23, LIFE-3)

`step` is the reference behaviour. It runs one command against one state, and
the oracle runs exactly this function. Permissions are left to `Plumbline.Access`:
here everyone has write access. Triage, backlog, assignment and pull requests
are not part of this machine.
-/
namespace Plumbline.Tickets
open Plumbline

inductive Status where
  | notStarted | inProgress | inReview | done | cancelled | duplicate
  deriving DecidableEq, Repr

structure Ticket where
  status : Status := .notStarted
  holder : Option String := none
  /-- How many times the ticket was claimed. The latest claim has this number. -/
  claim : Nat := 0
  lease : Nat := 0
  /-- When the lease ends. `none` while its clock is stopped (TKT-24). -/
  expires : Option Nat := none
  /-- Put off until this time (TKT-9). -/
  putOff : Nat := 0
  deriving DecidableEq, Repr

structure State where
  now : Nat := 0
  ids : List Nat := []
  ticket : Nat → Ticket := fun _ => {}
  links : Links := {}

inductive Kind where
  | blocks | parent | duplicate
  deriving DecidableEq, Repr

inductive Cmd where
  | create (t : Nat)
  /-- `blocks`: `a` is blocked by `b`. `parent`: `a` is a child of `b`.
  `duplicate`: `a` is closed as a duplicate of `b`. -/
  | link (kind : Kind) (a b : Nat)
  | unlink (kind : Kind) (a b : Nat)
  | putOff (t untl : Nat)
  | claim (t lease : Nat)
  | renew (t n : Nat)
  | release (t n : Nat)
  | review (t n : Nat)
  /-- Its pull request waits on the holder, or only on others again (TKT-24).
  The ticket stays in review. -/
  | needsWork (t : Nat)
  | waitsOnOthers (t : Nat)
  /-- No pull request is open for review any more, and the holder goes on (LIFE-3). -/
  | closedUnmerged (t : Nat)
  | finish (t n : Nat)
  /-- Its pull requests merged and TKT-3 is met (PLAN-10). -/
  | complete (t : Nat)
  /-- `n` is the claim it is cancelled under, or 0 for someone who has none. -/
  | cancel (t n : Nat)
  | reopen (t : Nat)
  deriving DecidableEq, Repr

inductive Refusal where
  | unknownTicket | exists_ | cycle | notReady | held | staleClaim | waiting | final | badInput
  deriving DecidableEq, Repr

/-! ## Reading the state -/

/-- `t` keeps itself unfinished, or is a duplicate of something unfinished. -/
def keepsOpen (s : State) (t u : Nat) : Bool :=
  if (s.ticket t).status = .duplicate then s.links.duplicate.contains (t, u) else t == u

/-- Every ticket that has not finished. A duplicate finishes with the ticket it
duplicates (TKT-5). -/
def unfinished (s : State) : List Nat :=
  let left := s.ids.filter fun t => (s.ticket t).status ≠ .done && (s.ticket t).status ≠ .cancelled
  peel (keepsOpen s) left.length left

def finished (s : State) (t : Nat) : Bool := !(unfinished s).contains t

def free (s : State) (t : Nat) : Bool :=
  s.ids.all fun u => !s.links.ticketWaits t u || finished s u

/-- A child inherits what its parents are put off until (TKT-5). -/
def putOffNow (s : State) (t : Nat) : Bool :=
  (s.links.lineage t).any fun a => s.now < (s.ticket a).putOff

def isReady (s : State) (t : Nat) : Bool :=
  s.ids.contains t && (s.ticket t).status = .notStarted && (s.ticket t).holder.isNone
    && !putOffNow s t && free s t

/-- G4, TKT-9: the tickets that can be started now. -/
def ready (s : State) : List Nat := s.ids.filter (isReady s)

def linksAcyclic (ids : List Nat) (l : Links) : Bool := acyclic l.ticketWaits ids

/-! ## Changing the state -/

def set (s : State) (t : Nat) (x : Ticket) : State :=
  { s with ticket := fun u => if u = t then x else s.ticket u }

def freed (x : Ticket) (status : Status) : Ticket :=
  { x with status, holder := none, expires := none }

def expired (now : Nat) (x : Ticket) : Bool :=
  x.holder.isSome && match x.expires with | some e => e ≤ now | none => false

/-- Time moves on, never back, and leases that ran out end (TKT-12). -/
def tick (s : State) (now : Nat) : State :=
  let now := max s.now now
  { s with now, ticket := fun t =>
      if expired now (s.ticket t) then freed (s.ticket t) .notStarted else s.ticket t }

def addLink (l : Links) : Kind → Nat → Nat → Links
  | .blocks, a, b => { l with blocks := (a, b) :: l.blocks }
  | .parent, a, b => { l with parent := (a, b) :: l.parent }
  | .duplicate, a, b => { l with duplicate := (a, b) :: l.duplicate }

def hasLink (l : Links) : Kind → Nat → Nat → Bool
  | .blocks, a, b => l.blocks.contains (a, b)
  | .parent, a, b => l.parent.contains (a, b)
  | .duplicate, a, b => l.duplicate.contains (a, b)

def dropLink (l : Links) : Kind → Nat → Nat → Links
  | .blocks, a, b => { l with blocks := l.blocks.filter (· ≠ (a, b)) }
  | .parent, a, b => { l with parent := l.parent.filter (· ≠ (a, b)) }
  | .duplicate, a, b => { l with duplicate := l.duplicate.filter (· ≠ (a, b)) }

/-- The live lease has this number. The name of the holder is not enough,
because one agent can hold a ticket twice, the second time after a crash. -/
def holds (s : State) (t n : Nat) : Bool := (s.ticket t).holder.isSome && (s.ticket t).claim = n

/-- The holder's clock runs, from full length if it stood still (TKT-24). A
clock that runs already goes on, so repeated events do not extend a lease. -/
def startClock (s : State) (x : Ticket) : Ticket :=
  { x with expires := some (x.expires.getD (s.now + x.lease)) }

def Status.isFinal : Status → Bool
  | .done | .cancelled | .duplicate => true
  | _ => false

/-- One command, after the clock has moved. -/
def exec (s : State) (actor : String) : Cmd → Except Refusal State
  | .create t =>
    if s.ids.contains t then .error .exists_
    else .ok { s with ids := s.ids ++ [t] }
  | .link kind a b =>
    let l := addLink s.links kind a b
    if !s.ids.contains a || !s.ids.contains b then .error .unknownTicket
    else if hasLink s.links kind a b then .error .exists_
    else if kind = .parent && s.links.parent.any (·.1 = a) then .error .exists_
    else if !linksAcyclic s.ids l then .error .cycle
    else if kind = .duplicate then
      if (s.ticket a).status.isFinal then .error .final
      else if (s.ticket a).holder.isSome then .error .held
      else .ok { set s a (freed (s.ticket a) .duplicate) with links := l }
    else .ok { s with links := l }
  | .unlink kind a b =>
    let l := dropLink s.links kind a b
    if kind = .duplicate then .error .badInput
    else if !hasLink s.links kind a b then .error .badInput
    else if !linksAcyclic s.ids l then .error .cycle
    else .ok { s with links := l }
  | .putOff t untl =>
    if !s.ids.contains t then .error .unknownTicket
    else .ok (set s t { s.ticket t with putOff := untl })
  | .claim t lease =>
    if !s.ids.contains t then .error .unknownTicket
    else if lease = 0 then .error .badInput
    else if (s.ticket t).holder.isSome then .error .held
    else if !isReady s t then .error .notReady
    else .ok (set s t { s.ticket t with
      status := .inProgress, holder := some actor, claim := (s.ticket t).claim + 1,
      lease, expires := some (s.now + lease) })
  | .renew t n =>
    if !s.ids.contains t then .error .unknownTicket
    else if !holds s t n then .error .staleClaim
    else .ok (set s t { s.ticket t with
      expires := (s.ticket t).expires.map fun _ => s.now + (s.ticket t).lease })
  | .release t n =>
    if !s.ids.contains t then .error .unknownTicket
    else if !holds s t n then .error .staleClaim
    else .ok (set s t (freed (s.ticket t) .notStarted))
  | .review t n =>
    if !s.ids.contains t then .error .unknownTicket
    else if !holds s t n then .error .staleClaim
    else if (s.ticket t).status ≠ .inProgress then .error .badInput
    else .ok (set s t { s.ticket t with status := .inReview, expires := none })
  | .needsWork t =>
    if !s.ids.contains t then .error .unknownTicket
    else if (s.ticket t).status ≠ .inReview then .error .badInput
    else .ok (set s t (startClock s (s.ticket t)))
  | .waitsOnOthers t =>
    if !s.ids.contains t then .error .unknownTicket
    else if (s.ticket t).status ≠ .inReview then .error .badInput
    else .ok (set s t { s.ticket t with expires := none })
  | .closedUnmerged t =>
    if !s.ids.contains t then .error .unknownTicket
    else if (s.ticket t).status ≠ .inReview then .error .badInput
    else .ok (set s t { startClock s (s.ticket t) with status := .inProgress })
  | .finish t n =>
    if !s.ids.contains t then .error .unknownTicket
    else if !holds s t n then .error .staleClaim
    else if (s.ticket t).status ≠ .inProgress then .error .badInput
    else if !free s t then .error .waiting
    else .ok (set s t (freed (s.ticket t) .done))
  | .complete t =>
    if !s.ids.contains t then .error .unknownTicket
    else if (s.ticket t).status.isFinal then .error .final
    else if !free s t then .error .waiting
    else .ok (set s t (freed (s.ticket t) .done))
  | .cancel t n =>
    if !s.ids.contains t then .error .unknownTicket
    else if (s.ticket t).status.isFinal then .error .final
    else if ((s.ticket t).holder.isSome || n ≠ 0) && !holds s t n then .error .staleClaim
    else .ok (set s t (freed (s.ticket t) .cancelled))
  | .reopen t =>
    if !s.ids.contains t then .error .unknownTicket
    else if !(s.ticket t).status.isFinal then .error .badInput
    else
      let l := { s.links with duplicate := s.links.duplicate.filter (·.1 ≠ t) }
      if !linksAcyclic s.ids l then .error .cycle
      else .ok { set s t (freed (s.ticket t) .notStarted) with links := l }

/-- Move the clock, then run the command. A refusal changes nothing but the
passing of time. -/
def step (s : State) (now : Nat) (actor : String) (c : Cmd) : State × Option Refusal :=
  let s := tick s now
  match exec s actor c with
  | .ok s' => (s', none)
  | .error r => (s, some r)

/-! ## What always holds -/

structure Inv (s : State) : Prop where
  /-- G5 -/
  acyclic : linksAcyclic s.ids s.links = true
  /-- A ticket is held exactly while it is in progress or in review. -/
  held : ∀ t, (s.ticket t).holder.isSome = true ↔
    ((s.ticket t).status = .inProgress ∨ (s.ticket t).status = .inReview)
  blocks : ∀ e ∈ s.links.blocks, e.1 ∈ s.ids ∧ e.2 ∈ s.ids
  parent : ∀ e ∈ s.links.parent, e.1 ∈ s.ids ∧ e.2 ∈ s.ids
  duplicate : ∀ e ∈ s.links.duplicate, e.1 ∈ s.ids ∧ e.2 ∈ s.ids

theorem inv_init : Inv {} :=
  ⟨rfl, by simp, by simp, by simp, by simp⟩

theorem inv_tick {s : State} (h : Inv s) (now : Nat) : Inv (tick s now) := by
  refine ⟨h.acyclic, fun t => ?_, h.blocks, h.parent, h.duplicate⟩
  have := h.held t
  simp only [tick]
  split
  · simp [freed]
  · exact this

/-- A new ticket waits on nothing and nothing waits on it, so it closes no circle. -/
theorem acyclic_create {s : State} (h : Inv s) {t : Nat} (ht : t ∉ s.ids) :
    linksAcyclic (s.ids ++ [t]) s.links = true := by
  cases hc : linksAcyclic (s.ids ++ [t]) s.links with
  | true => rfl
  | false =>
    exfalso
    obtain ⟨G, hne, hsub, hG⟩ := not_acyclic_stuck hc
    have alone : ∀ u, s.links.ticketWaits t u = false := by
      intro u
      have hp : ∀ e ∈ s.links.parent, e.1 ≠ t := fun e he h' => ht (h' ▸ (h.parent e he).1)
      have hline : s.links.lineage t = [t] := by
        have hf : s.links.parent.filter (·.1 = t) = [] :=
          List.filter_eq_nil_iff.2 fun e he => by simpa using hp e he
        unfold Links.lineage
        cases s.links.parent.length <;> simp [Links.ups, hf]
      cases hw : s.links.ticketWaits t u with
      | false => rfl
      | true =>
        exfalso
        simp only [Links.ticketWaits, hline, Bool.or_eq_true, List.any_eq_true,
          List.contains_iff_mem, List.mem_singleton] at hw
        rcases hw with (⟨a, rfl, hw⟩ | hw) | hw
        · exact ht (h.blocks _ hw).1
        · exact ht (h.parent _ hw).2
        · exact ht (h.duplicate _ hw).1
    have hids : ∀ x ∈ G, x ∈ s.ids := by
      intro x hx
      rcases List.mem_append.1 (hsub x hx) with h' | h'
      · exact h'
      · obtain ⟨y, _, hy⟩ := hG x hx
        rw [List.mem_singleton.1 h', alone y] at hy
        exact absurd hy (by simp)
    obtain ⟨x, hx, hmin⟩ := acyclic_minimal h.acyclic (· ∈ G) hids (List.exists_mem_of_ne_nil G hne)
    obtain ⟨y, hy, hw⟩ := hG x hx
    rw [hmin y hy] at hw
    exact absurd hw (by simp)

theorem inv_set {s : State} (h : Inv s) (t : Nat) (x : Ticket)
    (hx : x.holder.isSome = true ↔ (x.status = .inProgress ∨ x.status = .inReview)) :
    Inv (set s t x) := by
  refine ⟨h.acyclic, fun u => ?_, h.blocks, h.parent, h.duplicate⟩
  simp only [set]
  split
  · exact hx
  · exact h.held u

theorem inv_exec {s s' : State} (h : Inv s) {actor : String} {c : Cmd}
    (hs : exec s actor c = .ok s') : Inv s' := by
  cases c with
  | create t =>
    simp only [exec] at hs
    split at hs
    · cases hs
    · rename_i ht
      cases hs
      have ht : t ∉ s.ids := by simpa using ht
      exact ⟨acyclic_create h ht, h.held,
        fun e he => ⟨List.mem_append_left _ (h.blocks e he).1, List.mem_append_left _ (h.blocks e he).2⟩,
        fun e he => ⟨List.mem_append_left _ (h.parent e he).1, List.mem_append_left _ (h.parent e he).2⟩,
        fun e he => ⟨List.mem_append_left _ (h.duplicate e he).1, List.mem_append_left _ (h.duplicate e he).2⟩⟩
  | link kind a b =>
    simp only [exec] at hs
    split at hs
    · cases hs
    rename_i hab
    have hab : a ∈ s.ids ∧ b ∈ s.ids := by simpa using hab
    split at hs
    · cases hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    rename_i hac
    have hac : linksAcyclic s.ids (addLink s.links kind a b) = true := by simpa using hac
    have base : ∀ s₁ : State, s₁.ids = s.ids → Inv s₁ → s₁.links = s.links →
        Inv { s₁ with links := addLink s.links kind a b } := by
      intro s₁ hi h₁ hl
      refine ⟨by simpa [hi] using hac, h₁.held, ?_, ?_, ?_⟩ <;> intro e he <;>
        cases kind <;> simp only [addLink, List.mem_cons, hi] at he ⊢ <;>
        first
          | exact h.blocks e he | exact h.parent e he | exact h.duplicate e he
          | (rcases he with rfl | he
             · exact hab
             · first | exact h.blocks e he | exact h.parent e he | exact h.duplicate e he)
    split at hs
    · split at hs
      · cases hs
      split at hs
      · cases hs
      cases hs
      exact base _ rfl (inv_set h a _ (by simp [freed])) rfl
    · cases hs
      exact base s rfl h rfl
  | unlink kind a b =>
    simp only [exec] at hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    rename_i hac
    cases hs
    refine ⟨by simpa using hac, h.held, ?_, ?_, ?_⟩ <;> intro e he <;>
      cases kind <;> simp only [dropLink, List.mem_filter] at he ⊢ <;>
      first
        | exact h.blocks e he | exact h.parent e he | exact h.duplicate e he
        | exact h.blocks e he.1 | exact h.parent e he.1 | exact h.duplicate e he.1
  | reopen t =>
    simp only [exec] at hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    rename_i hac
    cases hs
    have h₁ := inv_set h t (freed (s.ticket t) .notStarted) (by simp [freed])
    exact ⟨by simpa [set] using hac, h₁.held, h.blocks, h.parent,
      fun e he => h.duplicate e (List.mem_filter.1 he).1⟩
  | putOff t untl =>
    simp only [exec] at hs
    split at hs <;> cases hs
    exact inv_set h t _ (h.held t)
  | claim t lease =>
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    cases hs
    exact inv_set h t _ (by simp)
  | renew t n =>
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    cases hs
    exact inv_set h t _ (h.held t)
  | release t n | finish t n | cancel t n | complete t =>
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    cases hs
    exact inv_set h t _ (by simp [freed])
  | review t n =>
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    rename_i hh hst
    cases hs
    refine inv_set h t _ ?_
    have := (h.held t).2 (Or.inl (by simpa using hst))
    simp [this]
  | needsWork t | waitsOnOthers t | closedUnmerged t =>
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    rename_i hst
    cases hs
    refine inv_set h t _ ?_
    have := (h.held t).2 (Or.inr (by simpa using hst))
    simp_all [startClock]

theorem inv_step {s : State} (h : Inv s) (now : Nat) (actor : String) (c : Cmd) :
    Inv (step s now actor c).1 := by
  simp only [step]
  split
  · rename_i hs; exact inv_exec (inv_tick h now) hs
  · exact inv_tick h now

inductive Reachable : State → Prop where
  | init : Reachable {}
  | step {s} (now : Nat) (actor : String) (c : Cmd) : Reachable s → Reachable (step s now actor c).1

/-- The invariants hold after any commands by any number of agents. -/
theorem inv_reachable {s : State} (h : Reachable s) : Inv s := by
  induction h with
  | init => exact inv_init
  | step now actor c _ ih => exact inv_step ih now actor c

/-! ## G3: leases -/

/-- A claim succeeds only on a ready ticket, and starts a lease with a new number. -/
theorem claim_ok {s s' : State} {actor : String} {t lease : Nat}
    (hs : exec s actor (.claim t lease) = .ok s') :
    isReady s t = true ∧ (s'.ticket t).holder = some actor ∧
      (s'.ticket t).claim = (s.ticket t).claim + 1 ∧
      (s'.ticket t).expires = some (s.now + lease) := by
  simp only [exec] at hs
  repeat (split at hs; · cases hs)
  rename_i hr
  cases hs
  simpa [set] using hr

/-- Two claims at once: whoever is second is refused, whatever the order. -/
theorem second_claim_refused {s s' : State} {a b : String} {t l l' : Nat}
    (hs : exec s a (.claim t l) = .ok s') : ∃ r, exec s' b (.claim t l') = .error r := by
  have hh := (claim_ok hs).2.1
  simp only [exec, hh]
  repeat (first | exact ⟨_, rfl⟩ | split)

/-- The commands that need the lease, with the claim number they carry (TKT-23).
Cancelling needs it from anyone who quotes a claim, and while the ticket is held. -/
def Cmd.needsLease : Cmd → Option (Nat × Nat)
  | .renew t n | .release t n | .review t n | .finish t n => some (t, n)
  | .cancel t n => if n = 0 then none else some (t, n)
  | _ => none

theorem lease_needed {s s' : State} {actor : String} {c : Cmd} {t n : Nat}
    (hc : c.needsLease = some (t, n)) (hs : exec s actor c = .ok s') : holds s t n = true := by
  cases c <;> simp only [Cmd.needsLease, Option.some.injEq, Prod.mk.injEq, reduceCtorEq] at hc
  case cancel =>
    split at hc
    · cases hc
    simp only [Option.some.injEq, Prod.mk.injEq] at hc
    obtain ⟨rfl, rfl⟩ := hc
    simp only [exec] at hs
    repeat (split at hs; · cases hs)
    simp_all
  all_goals
    obtain ⟨rfl, rfl⟩ := hc
    simp only [exec] at hs
    split at hs
    · cases hs
    split at hs
    · cases hs
    rename_i hh
    simpa using hh

/-- TKT-23: a held ticket is cancelled only under its live claim. -/
theorem cancel_held {s s' : State} {actor : String} {t n : Nat} (hh : (s.ticket t).holder.isSome = true)
    (hs : exec s actor (.cancel t n) = .ok s') : holds s t n = true := by
  simp only [exec] at hs
  repeat (split at hs; · cases hs)
  simp_all

/-- TKT-24: what happens to the pull request never changes whose ticket it is, and
the clock stands still exactly when the pull request waits only on others. -/
theorem review_keeps_holder {s s' : State} {actor : String} {c : Cmd} {t : Nat}
    (hc : c = .needsWork t ∨ c = .waitsOnOthers t ∨ c = .closedUnmerged t) (hs : exec s actor c = .ok s') :
    (s'.ticket t).holder = (s.ticket t).holder ∧ (s'.ticket t).claim = (s.ticket t).claim ∧
      ((s'.ticket t).expires = none ↔ c = .waitsOnOthers t) := by
  rcases hc with rfl | rfl | rfl <;> simp only [exec] at hs <;>
    (repeat (split at hs; · cases hs)) <;> cases hs <;> simp [set, startClock]

/-- Each command either leaves the claim number of a ticket alone and gives it
no new holder, or raises the number by one. -/
theorem claim_moves {s s' : State} {actor : String} {c : Cmd} (hs : exec s actor c = .ok s') (t : Nat) :
    ((s'.ticket t).claim = (s.ticket t).claim ∧
      ((s'.ticket t).holder.isSome = true → (s.ticket t).holder.isSome = true)) ∨
    (s'.ticket t).claim = (s.ticket t).claim + 1 := by
  cases c <;> simp only [exec] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; simp; done)
    | (cases hs; simp only [set]; split <;> simp_all [freed, startClock]; done)

/-- A claim that is over: its number was given out and is not live. -/
def Over (s : State) (t n : Nat) : Prop := n ≤ (s.ticket t).claim ∧ holds s t n = false

/-- G3: once a lease has ended, its number never works again, whatever happens
and however often the same agent comes back. -/
theorem over_forever {s : State} {t n : Nat} (h : Over s t n) (now : Nat) (actor : String) (c : Cmd) :
    Over (step s now actor c).1 t n := by
  have htick : Over (tick s now) t n := by
    simp only [Over, holds, tick] at h ⊢
    split
    · simpa [freed] using h.1
    · exact h
  simp only [step]
  split
  · rename_i s' hs
    have hm := claim_moves hs t
    simp only [Over, holds, Bool.and_eq_false_iff, decide_eq_false_iff_not] at htick ⊢
    rcases hm with ⟨hc, hh⟩ | hc
    · refine ⟨by omega, ?_⟩
      rcases htick.2 with h' | h'
      · left
        cases hx : (s'.ticket t).holder.isSome with
        | false => rfl
        | true => rw [hh hx] at h'; exact absurd h' (by simp)
      · right; omega
    · exact ⟨by omega, Or.inr (by omega)⟩
  · exact htick

/-- G3: a lease that ran out is over as soon as time is looked at again. -/
theorem expired_over {s : State} {t now e : Nat} (he : (s.ticket t).expires = some e) (hn : e ≤ now) :
    holds (tick s now) t (s.ticket t).claim = false := by
  simp only [holds, tick]
  split
  · simp [freed]
  · rename_i hx
    simp only [expired, he, Bool.and_eq_true, decide_eq_true_eq, not_and] at hx
    cases hh : (s.ticket t).holder.isSome with
    | false => simp
    | true => exact absurd (by omega) (hx hh)

/-- PLAN-10, TKT-5: nothing is done while something it waits on is unfinished. -/
theorem done_was_free {s s' : State} {actor : String} {c : Cmd} (hs : exec s actor c = .ok s')
    {t : Nat} (hd : (s'.ticket t).status = .done) (hn : (s.ticket t).status ≠ .done) :
    free s t = true := by
  cases c <;> simp only [exec] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | (cases hs; exact absurd hd hn)
    | (cases hs; simp only [set] at hd; split at hd <;> simp_all [freed, startClock]; done)

/-! ## G4, G5: readiness -/

/-- TKT-5: what finished means, including for duplicates. -/
theorem finished_iff {s : State} {t : Nat} (ht : t ∈ s.ids) :
    finished s t = true ↔ (s.ticket t).status = .done ∨ (s.ticket t).status = .cancelled ∨
      ((s.ticket t).status = .duplicate ∧
        ∀ u ∈ s.ids, (t, u) ∈ s.links.duplicate → finished s u = true) := by
  have mem : ∀ u, finished s u = true ↔ u ∉ unfinished s := by intro u; simp [finished]
  simp only [mem]
  constructor
  · intro hno
    by_cases h1 : (s.ticket t).status = .done
    · exact Or.inl h1
    by_cases h2 : (s.ticket t).status = .cancelled
    · exact Or.inr (Or.inl h2)
    refine Or.inr (Or.inr ?_)
    have hleft : t ∈ s.ids.filter fun t =>
        (s.ticket t).status ≠ .done && (s.ticket t).status ≠ .cancelled :=
      List.mem_filter.2 ⟨ht, by simp [h1, h2]⟩
    -- `t` was removed, so a last look at it found nothing holding it open.
    have hrem := peel_removed (keepsOpen s) _ _ t hleft hno
    have hself : keepsOpen s t t = false := peel_removed_self _ _ _ t hleft hno
    have hd : (s.ticket t).status = .duplicate := by
      refine Classical.byContradiction fun hd => ?_
      simp [keepsOpen, hd] at hself
    refine ⟨hd, fun u _ hl hu => ?_⟩
    have := hrem u hu
    simp [keepsOpen, hd, hl] at this
  · intro h hin
    have hst := (List.mem_filter.1 (peel_subset _ _ _ t hin)).2
    rcases h with h | h | ⟨h, hall⟩
    · simp [h] at hst
    · simp [h] at hst
    · obtain ⟨u, hu, hk⟩ := peel_stuck (keepsOpen s) _ _ (Nat.le_refl _) t hin
      simp only [keepsOpen, h, ite_true, List.contains_iff_mem] at hk
      exact hall u (List.mem_filter.1 (peel_subset _ _ _ u hu)).1 hk hu

/-- G4: a ticket is listed exactly when it is not started, not held, not put
off, and everything it waits on has finished. -/
theorem ready_iff {s : State} {t : Nat} :
    t ∈ ready s ↔ t ∈ s.ids ∧ (s.ticket t).status = .notStarted ∧ (s.ticket t).holder = none ∧
      putOffNow s t = false ∧ ∀ u ∈ s.ids, s.links.ticketWaits t u = true → finished s u = true := by
  simp only [ready, isReady, free, List.mem_filter, Bool.and_eq_true, Bool.not_eq_true',
    List.all_eq_true, Bool.or_eq_true, decide_eq_true_eq, Option.isNone_iff_eq_none,
    List.contains_iff_mem]
  constructor
  · rintro ⟨h, ⟨⟨⟨_, h1⟩, h2⟩, h3⟩, h4⟩
    refine ⟨h, h1, h2, h3, fun u hu hw => ?_⟩
    rcases h4 u hu with h' | h'
    · rw [hw] at h'; exact absurd h' (by simp)
    · exact h'
  · rintro ⟨h, h1, h2, h3, h4⟩
    refine ⟨h, ⟨⟨⟨h, h1⟩, h2⟩, h3⟩, fun u hu => ?_⟩
    cases hw : s.links.ticketWaits t u with
    | false => exact Or.inl rfl
    | true => exact Or.inr (h4 u hu hw)

/-- While anything is unfinished, some unfinished ticket waits on nothing and
is ready, being worked on, or put off until a date. Work never gets stuck. -/
theorem never_stuck {s : State} (h : Inv s) (hleft : unfinished s ≠ []) :
    ∃ t ∈ unfinished s, free s t = true ∧
      (t ∈ ready s ∨ (s.ticket t).holder.isSome = true ∨ putOffNow s t = true) := by
  have hids : ∀ t ∈ unfinished s, t ∈ s.ids := fun t ht =>
    (List.mem_filter.1 (peel_subset _ _ _ t ht)).1
  obtain ⟨t, ht, hmin⟩ := acyclic_minimal h.acyclic (· ∈ unfinished s) hids
    (List.exists_mem_of_ne_nil _ hleft)
  have hwaits : ∀ u ∈ s.ids, s.links.ticketWaits t u = true → finished s u = true := by
    intro u _ hw
    simp only [finished, Bool.not_eq_true', ← Bool.not_eq_true, List.contains_iff_mem]
    intro hu
    rw [hmin u hu] at hw
    exact absurd hw (by simp)
  refine ⟨t, ht, ?_, ?_⟩
  · simp only [free, List.all_eq_true, Bool.or_eq_true, Bool.not_eq_true']
    intro u hu
    cases hw : s.links.ticketWaits t u with
    | false => exact Or.inl rfl
    | true => exact Or.inr (hwaits u hu hw)
  · by_cases hh : (s.ticket t).holder.isSome = true
    · exact Or.inr (Or.inl hh)
    by_cases hp : putOffNow s t = true
    · exact Or.inr (Or.inr hp)
    left
    refine ready_iff.2 ⟨hids t ht, ?_, by simpa using hh, by simpa using hp, hwaits⟩
    have hst := (List.mem_filter.1 (peel_subset _ _ _ t ht)).2
    have hno := (not_congr (h.held t)).1 hh
    cases hs : (s.ticket t).status with
    | notStarted => rfl
    | done => simp [hs] at hst
    | cancelled => simp [hs] at hst
    | inProgress => simp [hs] at hno
    | inReview => simp [hs] at hno
    | duplicate =>
      exfalso
      obtain ⟨u, hu, hk⟩ := peel_stuck (keepsOpen s) _ _ (Nat.le_refl _) t ht
      simp only [keepsOpen, hs, ite_true] at hk
      have := hmin u hu
      simp [Links.ticketWaits] at this
      exact this.2 (by simpa using hk)

end Plumbline.Tickets
