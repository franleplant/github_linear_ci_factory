/-! The rule for giving money back, and what it can never do. -/

structure Order where
  paid : Nat
  refunded : Nat

/-- Everything that is left goes back. -/
def refund (o : Order) : Order :=
  { o with refunded := o.paid }

theorem never_more_than_paid (o : Order) : (refund o).refunded ≤ o.paid :=
  Nat.le_refl _

#check @never_more_than_paid
#print axioms never_more_than_paid
