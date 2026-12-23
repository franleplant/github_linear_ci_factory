------------------------------ MODULE Tickets -------------------------------
(***************************************************************************)
(* Tickets worked on by many agents: PRODUCT.md G3, G4, G5, TKT-5, TKT-7,  *)
(* TKT-9, TKT-11, TKT-12, QUAL-3.                                          *)
(*                                                                         *)
(* blocks holds pairs <<t, u>>, read "t is blocked by u". parent holds     *)
(* pairs <<c, p>>, read "c is a child of p". Every claim gets a new number.*)
(* A session acts on the claims it remembers, which can be out of date.    *)
(* "done" covers cancelled, which counts the same for readiness.           *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Tickets, Sessions, MaxLinks, MaxStall, MaxReopen, Bug

VARIABLES
  status,   \* status[t]: "open" or "done"
  blocks, parent,
  holder,   \* holder[t]: the session with the live lease, or Nobody
  number,   \* number[t]: how many times t was claimed
  belief,   \* belief[s]: claims that session s thinks it holds
  checked,  \* a link that was checked but not written yet
  stalls, reopens,
  last      \* the last accepted finish, for the properties

vars == <<status, blocks, parent, holder, number, belief, checked, stalls, reopens, last>>

Nobody == "nobody"
NoLink == <<"none", "none", "none">>

RECURSIVE Grow(_, _)
Grow(S, E) ==
  LET N == S \cup {e[2] : e \in {d \in E : d[1] \in S}}
  IN IF N = S THEN S ELSE Grow(N, E)

\* What t waits for, by TKT-5: its blockers, its children, and the blockers
\* of its parent, of its parent's parent, and so on.
WaitsFor(t, B, P) ==
  {b[2] : b \in {x \in B : x[1] \in Grow({t}, P)}} \cup {c[1] : c \in {x \in P : x[2] = t}}

WaitGraph(B, P) == {<<t, u>> \in Tickets \X Tickets : u \in WaitsFor(t, B, P)}
Acyclic(E)      == \A e \in E : e[1] \notin Grow({e[2]}, E)

\* The links alone, read literally: "blocking and parent links never form a
\* cycle". It ignores that a child waits for its parent's blockers.
LinkGraph(B, P) == B \cup {<<c[2], c[1]>> : c \in P}

LinksOK(B, P) ==
  IF Bug = "linksOnly" THEN Acyclic(LinkGraph(B, P)) ELSE Acyclic(WaitGraph(B, P))

Free(t)  == \A u \in WaitsFor(t, blocks, parent) : status[u] = "done"
Ready(t) == status[t] = "open" /\ holder[t] = Nobody /\ Free(t)

Init ==
  /\ status = [t \in Tickets |-> "open"]
  /\ blocks = {} /\ parent = {} /\ checked = NoLink
  /\ holder = [t \in Tickets |-> Nobody] /\ number = [t \in Tickets |-> 0]
  /\ belief = [s \in Sessions |-> {}]
  /\ stalls = 0 /\ reopens = 0
  /\ last = [by |-> Nobody, number |-> 0]

Claim(s, t) ==
  /\ Ready(t) \/ (Bug = "claimBlocked" /\ status[t] = "open" /\ holder[t] = Nobody)
  /\ holder' = [holder EXCEPT ![t] = s]
  /\ number' = [number EXCEPT ![t] = @ + 1]
  /\ belief' = [belief EXCEPT ![s] = @ \cup {<<t, number[t] + 1>>}]
  /\ UNCHANGED <<status, blocks, parent, checked, stalls, reopens, last>>

\* The lease runs out. The session is not told, so its belief stays.
Expire(t) ==
  /\ holder[t] # Nobody /\ stalls < MaxStall
  /\ stalls' = stalls + 1 /\ holder' = [holder EXCEPT ![t] = Nobody]
  /\ UNCHANGED <<status, blocks, parent, number, belief, checked, reopens, last>>

\* Finishing needs the live claim, by number, and nothing left to wait for.
Finish(s, t, n) ==
  /\ <<t, n>> \in belief[s] /\ status[t] = "open"
  /\ \/ holder[t] = s /\ number[t] = n
     \/ Bug = "trustSession"
     \/ Bug = "checkNameOnly" /\ holder[t] = s
  /\ Free(t) \/ Bug = "finishBlocked"
  /\ status' = [status EXCEPT ![t] = "done"]
  /\ holder' = [holder EXCEPT ![t] = Nobody]
  /\ belief' = [belief EXCEPT ![s] = @ \ {<<t, n>>}]
  /\ last' = [by |-> s, number |-> n]
  /\ UNCHANGED <<blocks, parent, number, checked, stalls, reopens>>

Links == Cardinality(blocks) + Cardinality(parent)
NewB(k, t, u) == IF k = "blocks" THEN blocks \cup {<<t, u>>} ELSE blocks
NewP(k, t, u) == IF k = "parent" THEN parent \cup {<<t, u>>} ELSE parent

LinkAllowed(k, t, u) ==
  /\ t # u /\ status[t] = "open" /\ status[u] = "open"
  /\ k = "parent" => \A x \in parent : x[1] # t
  /\ LinksOK(NewB(k, t, u), NewP(k, t, u))

\* The cycle check and the write are one step.
AddLink(k, t, u) ==
  /\ Links < MaxLinks /\ <<t, u>> \notin blocks \cup parent /\ LinkAllowed(k, t, u)
  /\ blocks' = NewB(k, t, u) /\ parent' = NewP(k, t, u)
  /\ UNCHANGED <<status, holder, number, belief, checked, stalls, reopens, last>>

\* Broken variant: check first, write later, with other edits in between.
CheckLink(k, t, u) ==
  /\ Bug = "checkThenWrite" /\ checked = NoLink /\ LinkAllowed(k, t, u)
  /\ checked' = <<k, t, u>>
  /\ UNCHANGED <<status, blocks, parent, holder, number, belief, stalls, reopens, last>>
WriteLink ==
  /\ checked # NoLink
  /\ blocks' = NewB(checked[1], checked[2], checked[3])
  /\ parent' = NewP(checked[1], checked[2], checked[3])
  /\ checked' = NoLink
  /\ UNCHANGED <<status, holder, number, belief, stalls, reopens, last>>

\* Tickets waiting on t stop being ready. One that is held stays held.
Reopen(t) ==
  /\ status[t] = "done" /\ reopens < MaxReopen
  /\ status' = [status EXCEPT ![t] = "open"] /\ reopens' = reopens + 1
  /\ UNCHANGED <<blocks, parent, holder, number, belief, checked, stalls, last>>

Next ==
  \/ \E s \in Sessions, t \in Tickets :
       Claim(s, t) \/ \E n \in 1..number[t] : Finish(s, t, n)
  \/ \E t \in Tickets : Expire(t) \/ Reopen(t)
  \/ \E k \in {"blocks", "parent"}, t, u \in Tickets : AddLink(k, t, u) \/ CheckLink(k, t, u)
  \/ WriteLink

Fairness ==
  \A t \in Tickets :
    /\ SF_vars(\E s \in Sessions : Claim(s, t))
    /\ SF_vars(\E s \in Sessions : holder[t] = s /\ Finish(s, t, number[t]))

Spec == Init /\ [][Next]_vars /\ Fairness

------------------------------------------------------------------------------
(* Properties *)

TypeOK ==
  /\ status \in [Tickets -> {"open", "done"}]
  /\ blocks \subseteq Tickets \X Tickets /\ parent \subseteq Tickets \X Tickets
  /\ holder \in [Tickets -> Sessions \cup {Nobody}] /\ number \in [Tickets -> Nat]

\* G5, for the relation that decides readiness.
NoCycles == Acyclic(WaitGraph(blocks, parent))

\* While work remains, some ticket can be started or is being worked on.
NeverStuck ==
  (\E t \in Tickets : status[t] = "open") => \E t \in Tickets : Ready(t) \/ holder[t] # Nobody

DoneIsNotHeld == \A t \in Tickets : status[t] = "done" => holder[t] = Nobody

\* G4: only a ready ticket can be claimed.
ClaimOnlyReady ==
  [][\A t \in Tickets : (holder[t] = Nobody /\ holder'[t] # Nobody) => Ready(t)]_vars

\* G3: only the live claim finishes a ticket, even against an older claim by
\* the same session.
OnlyLiveClaimFinishes ==
  [][\A t \in Tickets :
       (status[t] = "open" /\ status'[t] = "done")
         => (holder[t] = last'.by /\ number[t] = last'.number)]_vars

FinishOnlyFree ==
  [][\A t \in Tickets : (status[t] = "open" /\ status'[t] = "done") => Free(t)]_vars

\* All work gets done once sessions stop stalling and people stop reopening.
AllWorkFinishes == <>[](\A t \in Tickets : status[t] = "done")
=============================================================================
