/-! The rule for giving money back, and what it can never do. -/

structure Order where
  paid : Nat
  refunded : Nat

/-- A part goes back if there is that much left, and nothing otherwise. -/
def refund (o : Order) (amount : Nat) : Order :=
  if o.refunded + amount ≤ o.paid then { o with refunded := o.refunded + amount } else o

/-- Whatever is asked for, and however often. -/
theorem never_more_than_paid (o : Order) (asked : List Nat) (h : o.refunded ≤ o.paid) :
    (asked.foldl refund o).refunded ≤ o.paid := by
  induction asked generalizing o with
  | nil => exact h
  | cons a rest ih =>
    have paid : (refund o a).paid = o.paid := by unfold refund; split <;> rfl
    have step : (refund o a).refunded ≤ (refund o a).paid := by
      rw [paid]; unfold refund; split <;> assumption
    simpa [paid] using ih (refund o a) step

#check @never_more_than_paid
#print axioms never_more_than_paid
