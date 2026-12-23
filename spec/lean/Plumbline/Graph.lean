/-!
# Circles of waits

`acyclic` is the test the product runs before it accepts a link (TKT-7). It
removes everything that waits on nothing left, again and again. Two theorems
say that this test is the right one, for graphs of any size:

* `acyclic_minimal`: if the test accepts, every group of items contains one
  that waits on nothing in the group. So no group can wait on itself.
* `not_acyclic_stuck`: if the test refuses, there really is a group in which
  everything waits on something in the group. So no link is refused wrongly.
-/
namespace Plumbline

variable {α : Type}

/-- Remove the items that wait on nothing left, at most `n` times. -/
def peel (waits : α → α → Bool) : Nat → List α → List α
  | 0, left => left
  | n + 1, left =>
    let rest := left.filter fun x => left.any (waits x)
    if rest.length = left.length then left else peel waits n rest

def acyclic (waits : α → α → Bool) (items : List α) : Bool :=
  (peel waits items.length items).isEmpty

theorem peel_minimal (waits : α → α → Bool) (n : Nat) (left : List α)
    (h : peel waits n left = []) (S : α → Prop) (hS : ∀ x, S x → x ∈ left) (hne : ∃ x, S x) :
    ∃ x, S x ∧ ∀ y, S y → waits x y = false := by
  induction n generalizing left with
  | zero =>
    obtain ⟨x, hx⟩ := hne
    have := hS x hx
    simp [peel] at h
    simp [h] at this
  | succ n ih =>
    by_cases hall : ∀ x, S x → left.any (waits x) = true
    · simp only [peel] at h
      split at h
      · obtain ⟨x, hx⟩ := hne
        have := hS x hx
        simp [h] at this
      · exact ih _ h fun x hx => List.mem_filter.2 ⟨hS x hx, hall x hx⟩
    · simp only [Classical.not_forall] at hall
      obtain ⟨x, hx, hno⟩ := hall
      refine ⟨x, hx, fun y hy => ?_⟩
      cases hw : waits x y with
      | false => rfl
      | true => exact absurd (List.any_eq_true.2 ⟨y, hS y hy, hw⟩) hno

theorem acyclic_minimal {waits : α → α → Bool} {items : List α} (h : acyclic waits items = true)
    (S : α → Prop) (hS : ∀ x, S x → x ∈ items) (hne : ∃ x, S x) :
    ∃ x, S x ∧ ∀ y, S y → waits x y = false :=
  peel_minimal waits _ _ (List.isEmpty_iff.1 h) S hS hne

theorem filter_full {p : α → Bool} {l : List α} (h : (l.filter p).length = l.length) :
    ∀ x ∈ l, p x = true := by
  induction l with
  | nil => simp
  | cons a l ih =>
    have hle := List.length_filter_le p l
    by_cases ha : p a = true
    · simp [ha] at h
      intro x hx
      rcases List.mem_cons.1 hx with rfl | hx
      · exact ha
      · exact ih (by simpa using h) x hx
    · simp [ha] at h
      omega

theorem peel_stuck (waits : α → α → Bool) (n : Nat) (left : List α) (hn : left.length ≤ n) :
    ∀ x ∈ peel waits n left, ∃ y ∈ peel waits n left, waits x y = true := by
  induction n generalizing left with
  | zero =>
    have : left = [] := List.length_eq_zero_iff.1 (by omega)
    simp [peel, this]
  | succ n ih =>
    simp only [peel]
    split
    · rename_i hlen
      intro x hx
      exact List.any_eq_true.1 (filter_full hlen x hx)
    · rename_i hlen
      have := List.length_filter_le (fun x => left.any (waits x)) left
      exact ih _ (by omega)

theorem peel_subset (waits : α → α → Bool) (n : Nat) (left : List α) :
    ∀ x ∈ peel waits n left, x ∈ left := by
  induction n generalizing left with
  | zero => simp [peel]
  | succ n ih =>
    simp only [peel]
    split
    · exact fun x hx => hx
    · exact fun x hx => (List.mem_filter.1 (ih _ x hx)).1

/-- What was removed waits on nothing that is left. -/
theorem peel_removed (waits : α → α → Bool) (n : Nat) (left : List α) :
    ∀ x ∈ left, x ∉ peel waits n left → ∀ y ∈ peel waits n left, waits x y = false := by
  induction n generalizing left with
  | zero => intro x hx hno; simp [peel] at hno; exact absurd hx hno
  | succ n ih =>
    simp only [peel]
    split
    · exact fun x hx hno => absurd hx hno
    · intro x hx hno y hy
      by_cases hk : left.any (waits x) = true
      · exact ih _ x (List.mem_filter.2 ⟨hx, hk⟩) hno y hy
      · cases hw : waits x y with
        | false => rfl
        | true =>
          have := (List.mem_filter.1 (peel_subset waits n _ y hy)).1
          exact absurd (List.any_eq_true.2 ⟨y, this, hw⟩) hk

/-- Nothing that waits on itself is ever removed. -/
theorem peel_removed_self (waits : α → α → Bool) (n : Nat) (left : List α) :
    ∀ x ∈ left, x ∉ peel waits n left → waits x x = false := by
  induction n generalizing left with
  | zero => intro x hx hno; simp [peel] at hno; exact absurd hx hno
  | succ n ih =>
    simp only [peel]
    split
    · exact fun x hx hno => absurd hx hno
    · intro x hx hno
      cases hw : waits x x with
      | false => rfl
      | true =>
        have hk : x ∈ left.filter fun x => left.any (waits x) := List.mem_filter.2 ⟨hx, List.any_eq_true.2 ⟨x, hx, hw⟩⟩
        rw [ih _ x hk hno] at hw
        exact absurd hw (by simp)

theorem not_acyclic_stuck {waits : α → α → Bool} {items : List α} (h : acyclic waits items = false) :
    ∃ G : List α, G ≠ [] ∧ (∀ x ∈ G, x ∈ items) ∧ ∀ x ∈ G, ∃ y ∈ G, waits x y = true := by
  refine ⟨peel waits items.length items, ?_, peel_subset waits _ items,
    peel_stuck waits _ items (Nat.le_refl _)⟩
  intro h'
  simp [acyclic, h'] at h

end Plumbline
