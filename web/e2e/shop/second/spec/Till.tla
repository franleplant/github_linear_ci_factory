---- MODULE Till ----
\* Clerks giving money back on one order at the same time.
EXTENDS Naturals
CONSTANTS Clerks, Paid, Amounts
VARIABLES refunded, given
vars == <<refunded, given>>

Init == refunded = 0 /\ given = [c \in Clerks |-> 0]

\* The till reads and pays out in one step, so no other clerk comes between.
PayOut(c, amount) ==
  /\ refunded + amount <= Paid
  /\ refunded' = refunded + amount
  /\ given' = [given EXCEPT ![c] = @ + amount]

Next == \E c \in Clerks, a \in Amounts: PayOut(c, a)
Spec == Init /\ [][Next]_vars

NeverMoreThanPaid == refunded <= Paid
====
