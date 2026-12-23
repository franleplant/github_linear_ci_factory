---- MODULE Till ----
\* Clerks giving money back on one order at the same time.
EXTENDS Naturals
CONSTANTS Clerks, Paid, Amounts
VARIABLES refunded, doing, seen
vars == <<refunded, doing, seen>>

Init ==
  /\ refunded = 0
  /\ doing = [c \in Clerks |-> "nothing"]
  /\ seen = [c \in Clerks |-> 0]

\* A clerk's till reads the order.
Read(c) ==
  /\ doing[c] = "nothing"
  /\ doing' = [doing EXCEPT ![c] = "has read"]
  /\ seen' = [seen EXCEPT ![c] = refunded]
  /\ UNCHANGED refunded

\* It pays out, if what it read leaves enough.
PayOut(c, amount) ==
  /\ doing[c] = "has read"
  /\ seen[c] + amount <= Paid
  /\ refunded' = refunded + amount
  /\ doing' = [doing EXCEPT ![c] = "nothing"]
  /\ UNCHANGED seen

Next == \E c \in Clerks: Read(c) \/ \E a \in Amounts: PayOut(c, a)
Spec == Init /\ [][Next]_vars

NeverMoreThanPaid == refunded <= Paid
====
