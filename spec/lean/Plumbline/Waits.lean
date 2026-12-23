import Plumbline.Graph
/-!
# What waits on what (G4, G5, TKT-5, TKT-7, MQ-8)

`waits` is the one relation that decides readiness and that the circle test
looks at. `progress` is the reason for the test: while links pass it and
something is unfinished, there is always a next thing that can be done, for
any number of tickets, pull requests, and links.
-/
namespace Plumbline

inductive Item where
  | ticket (id : Nat)
  | pr (id : Nat)
  deriving DecidableEq, Repr

structure Links where
  /-- `(t, u)`: ticket `t` is blocked by ticket `u`. -/
  blocks : List (Nat × Nat) := []
  /-- `(c, p)`: ticket `c` is a child of ticket `p`. -/
  parent : List (Nat × Nat) := []
  /-- `(t, u)`: ticket `t` was closed as a duplicate of `u`. -/
  duplicate : List (Nat × Nat) := []
  /-- `(p, t)`: pull request `p` closes ticket `t`. -/
  closes : List (Nat × Nat) := []
  /-- `(t, p)`: ticket `t` was told to wait on pull request `p` (TKT-6). -/
  awaits : List (Nat × Nat) := []
  /-- `(p, q)`: pull request `p` waits on `q` (MQ-8). -/
  after : List (Nat × Nat) := []
  deriving Repr, DecidableEq

namespace Links

/-- A ticket and its parents at every level, following at most `n` links. -/
def ups (l : Links) : Nat → Nat → List Nat
  | 0, t => [t]
  | n + 1, t => t :: (l.parent.filter (·.1 = t)).flatMap fun e => ups l n e.2

/-- A chain of parents without a circle is no longer than the list of links. -/
def lineage (l : Links) (t : Nat) : List Nat := l.ups l.parent.length t

/-- Ticket `t` waits on ticket `u`: its blockers and those of its parents, its
children, and the ticket it duplicates. -/
def ticketWaits (l : Links) (t u : Nat) : Bool :=
  (l.lineage t).any (fun a => l.blocks.contains (a, u))
    || l.parent.contains (u, t) || l.duplicate.contains (t, u)

/-- Ticket `t` was told to wait on pull request `p`, itself or through a parent. -/
def ticketAwaits (l : Links) (t p : Nat) : Bool :=
  (l.lineage t).any fun a => l.awaits.contains (a, p)

/-- The waits that TKT-7 tests together. -/
def waits (l : Links) : Item → Item → Bool
  | .ticket t, .ticket u => l.ticketWaits t u
  | .ticket t, .pr p => l.closes.contains (p, t) || l.ticketAwaits t p
  | .pr p, .pr q =>
    l.after.contains (p, q) || l.closes.any fun e => e.1 = p && l.ticketAwaits e.2 q
  | .pr p, .ticket u =>
    !l.closes.contains (p, u) && l.closes.any fun e => e.1 = p && l.ticketWaits e.2 u

end Links

variable (l : Links) (done : Item → Prop)

/-- Nothing stops someone from starting on ticket `t` (TKT-5, TKT-6). -/
def CanStart (t : Nat) : Prop :=
  (∀ u, l.ticketWaits t u = true → done (.ticket u)) ∧
  (∀ p, l.ticketAwaits t p = true → done (.pr p))

/-- What can happen next to an unfinished item. A ticket can be completed once
everything it waits on has finished. A pull request can be worked on and
merged once those it comes after have merged and some ticket it closes can be
started, or none of them is left. -/
def CanMove : Item → Prop
  | .ticket t => ∀ y, l.waits (.ticket t) y = true → done y
  | .pr p =>
    (∀ q, l.after.contains (p, q) = true → done (.pr q)) ∧
    ((∀ t, l.closes.contains (p, t) = true → done (.ticket t)) ∨
      ∃ t, l.closes.contains (p, t) = true ∧ ¬ done (.ticket t) ∧ CanStart l done t)

/-- G5 is worth having: without a circle, work never gets stuck. -/
theorem progress (items : List Item) (hac : acyclic l.waits items = true)
    (hall : ∀ y, y ∉ items → done y) (hleft : ∃ x, ¬ done x) :
    ∃ x, ¬ done x ∧ CanMove l done x := by
  have hin : ∀ x, ¬ done x → x ∈ items := fun x hx =>
    Classical.byContradiction fun h => hx (hall x h)
  have key : ∀ x y, l.waits x y = true → (∀ z, ¬ done z → l.waits x z = false) → done y := by
    intro x y hxy hmin
    refine Classical.byContradiction fun h => ?_
    simp [hmin y h] at hxy
  obtain ⟨x, hx, hmin⟩ := acyclic_minimal hac (fun x => ¬ done x) hin hleft
  refine ⟨x, hx, ?_⟩
  cases x with
  | ticket t => exact fun y hy => key _ y hy hmin
  | pr p =>
    refine ⟨fun q hq => key (.pr p) (.pr q) (by simp only [Links.waits, hq, Bool.true_or]) hmin, ?_⟩
    by_cases hmine : ∃ t, l.closes.contains (p, t) = true ∧ ¬ done (.ticket t)
    · right
      obtain ⟨t₀, ht₀, hd₀⟩ := hmine
      obtain ⟨y, ⟨t, rfl, ht, hd⟩, hfirst⟩ := acyclic_minimal hac
        (fun y => ∃ t, y = .ticket t ∧ l.closes.contains (p, t) = true ∧ ¬ done (.ticket t))
        (fun y ⟨t, hy, _, hd⟩ => hy ▸ hin _ hd) ⟨_, t₀, rfl, ht₀, hd₀⟩
      have mem : (p, t) ∈ l.closes := by simpa using ht
      refine ⟨t, ht, hd, fun u hu => ?_, fun q hq => ?_⟩
      · refine Classical.byContradiction fun hdu => ?_
        by_cases hown : l.closes.contains (p, u) = true
        · have := hfirst (.ticket u) ⟨u, rfl, hown, hdu⟩
          simp [Links.waits, hu] at this
        · have := hmin (.ticket u) hdu
          have h2 : l.closes.any (fun e => e.1 = p && l.ticketWaits e.2 u) = true :=
            List.any_eq_true.2 ⟨(p, t), mem, by simp [hu]⟩
          simp only [Links.waits, h2, Bool.and_true, Bool.not_eq_false'] at this
          exact hown this
      · refine key (.pr p) (.pr q) ?_ hmin
        have h2 : l.closes.any (fun e => e.1 = p && l.ticketAwaits e.2 q) = true :=
          List.any_eq_true.2 ⟨(p, t), mem, by simp [hq]⟩
        simp only [Links.waits, h2, Bool.or_true]
    · left
      intro t ht
      exact Classical.byContradiction fun hd => hmine ⟨t, ht, hd⟩

/-! ## Deadlocks that weaker tests accept

Each of these was accepted by an earlier wording of the requirements. -/

/-- The links alone have no circle, but the child inherits a wait on the
ticket that waits for it: 1 is the parent of 2, 3 blocks 1, 2 blocks 3. -/
def inherited : Links := { parent := [(2, 1)], blocks := [(1, 3), (3, 2)] }

/-- Pull request 11 closes ticket 1 and comes after 12, which closes ticket 2,
which is blocked by 1. Tickets alone and pull requests alone have no circle. -/
def acrossRepositories : Links :=
  { closes := [(11, 1), (12, 2)], after := [(11, 12)], blocks := [(2, 1)] }

def tickets (ids : List Nat) : List Item := ids.map .ticket
def prs (ids : List Nat) : List Item := ids.map .pr

example : acyclic inherited.waits (tickets [1, 2, 3]) = false := by decide
example : acyclic (fun a b => inherited.blocks.contains (a, b) || inherited.parent.contains (b, a))
    [1, 2, 3] = true := by decide
example : acyclic acrossRepositories.waits (tickets [1, 2] ++ prs [11, 12]) = false := by decide
example : acyclic acrossRepositories.waits (tickets [1, 2]) = true := by decide
example : acyclic (fun a b => acrossRepositories.after.contains (a, b)) [11, 12] = true := by decide
/-- An ordinary ticket with its pull request is accepted. -/
example : acyclic ({ closes := [(11, 1)], blocks := [(1, 2)] } : Links).waits
    (tickets [1, 2] ++ prs [11]) = true := by decide

end Plumbline
