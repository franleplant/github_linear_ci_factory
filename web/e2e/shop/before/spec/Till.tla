---- MODULE Till ----
\* Clerks giving money back on one order at the same time.
EXTENDS Naturals
CONSTANTS Clerks, Paid
VARIABLES refunded, doing
vars == <<refunded, doing>>

Init == refunded = 0 /\ doing = [c \in Clerks |-> "nothing"]

\* The whole order goes back in one step.
GiveBack(c) ==
  /\ doing[c] = "nothing"
  /\ refunded = 0
  /\ refunded' = Paid
  /\ doing' = [doing EXCEPT ![c] = "done"]

Next == \E c \in Clerks: GiveBack(c)
Spec == Init /\ [][Next]_vars

NeverMoreThanPaid == refunded <= Paid
====
