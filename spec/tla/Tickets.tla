------------------------------ MODULE Tickets -------------------------------
(***************************************************************************)
(* Tickets worked on by many agents: PRODUCT.md G3, G4, G5, TKT-5, TKT-7,  *)
(* TKT-9, TKT-11, TKT-12, QUAL-3.                                          *)
(*                                                                         *)
(* blocks holds pairs <<t, u>>, read "t is blocked by u". parent holds     *)
(* pairs <<c, p>>, read "c is a child of p". Every claim gets a new number.*)
(* A session acts on the claims it remembers, which can be out of date.    *)
(* "done" covers cancelled, which counts the same for readiness, and       *)
(* duplicates, which count as finished when their original does.           *)
(*                                                                         *)
(* Sessions claim and finish. What else can happen to a ticket is under    *)
(* "Other ways": pull requests, managers, and removed links. MaxHand says  *)
(* how often. The server asks this same file whether what it recorded is   *)
(* allowed (crates/conformance), and then nothing is counted.              *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS Tickets, Sessions, Managers, MaxLinks, MaxStall, MaxReopen, MaxHand, Bug

VARIABLES
  status,   \* status[t]: "open" or "done"
  blocks, parent,
  same,     \* pairs <<t, u>>: t was closed as a duplicate of u
  holder,   \* holder[t]: the session with the live lease, or Nobody
  number,   \* number[t]: how many times t was claimed
  belief,   \* belief[s]: claims that session s thinks it holds
  checked,  \* a link that was checked but not written yet
  stalls, reopens, hands,
  last      \* the last way in which a ticket was closed or taken, for the properties

vars == <<status, blocks, parent, same, holder, number, belief, checked, stalls, reopens, hands, last>>

Nobody == "nobody"
NoLink == <<"none", "none", "none">>

RECURSIVE Grow(_, _)
Grow(S, E) ==
  LET N == S \cup {e[2] : e \in {d \in E : d[1] \in S}}
  IN IF N = S THEN S ELSE Grow(N, E)

\* What t waits for, by TKT-5: its blockers, its children, and the blockers
\* of its parent, of its parent's parent, and so on. A duplicate waits for its
\* original.
WaitsFor(t, B, P, D) ==
  {b[2] : b \in {x \in B : x[1] \in Grow({t}, P)}} \cup {c[1] : c \in {x \in P : x[2] = t}}
    \cup {d[2] : d \in {x \in D : x[1] = t}}

WaitGraph(B, P, D) == {<<t, u>> \in Tickets \X Tickets : u \in WaitsFor(t, B, P, D)}
Acyclic(E)      == \A e \in E : e[1] \notin Grow({e[2]}, E)

\* The links alone, read literally: "blocking and parent links never form a
\* cycle". It ignores that a child waits for its parent's blockers.
LinkGraph(B, P) == B \cup {<<c[2], c[1]>> : c \in P}

LinksOK(B, P, D) ==
  IF Bug = "linksOnly" THEN Acyclic(LinkGraph(B, P)) ELSE Acyclic(WaitGraph(B, P, D))

Finished(t) == \A u \in Grow({t}, same) : status[u] = "done"
Free(t)  == \A u \in WaitsFor(t, blocks, parent, same) : Finished(u)
Ready(t) == status[t] = "open" /\ holder[t] = Nobody /\ Free(t)

Init ==
  /\ status = [t \in Tickets |-> "open"]
  /\ blocks = {} /\ parent = {} /\ same = {} /\ checked = NoLink
  /\ holder = [t \in Tickets |-> Nobody] /\ number = [t \in Tickets |-> 0]
  /\ belief = [s \in Sessions |-> {}]
  /\ stalls = 0 /\ reopens = 0 /\ hands = 0
  /\ last = [how |-> "none", by |-> Nobody, number |-> 0]

Claim(s, t) ==
  /\ Ready(t) \/ (Bug = "claimBlocked" /\ status[t] = "open" /\ holder[t] = Nobody)
  /\ holder' = [holder EXCEPT ![t] = s]
  /\ number' = [number EXCEPT ![t] = @ + 1]
  /\ belief' = [belief EXCEPT ![s] = @ \cup {<<t, number[t] + 1>>}]
  /\ UNCHANGED <<hands, status, blocks, parent, same, checked, stalls, reopens, last>>

\* The lease runs out. The session is not told, so its belief stays.
Expire(t) ==
  /\ holder[t] # Nobody /\ stalls < MaxStall
  /\ stalls' = stalls + 1 /\ holder' = [holder EXCEPT ![t] = Nobody]
  /\ UNCHANGED <<hands, status, blocks, parent, same, number, belief, checked, reopens, last>>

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
  /\ last' = [how |-> "finish", by |-> s, number |-> n]
  /\ UNCHANGED <<hands, blocks, parent, same, number, checked, stalls, reopens>>

Links == Cardinality(blocks) + Cardinality(parent)
NewB(k, t, u) == IF k = "blocks" THEN blocks \cup {<<t, u>>} ELSE blocks
NewP(k, t, u) == IF k = "parent" THEN parent \cup {<<t, u>>} ELSE parent

LinkAllowed(k, t, u) ==
  /\ t # u
  /\ k = "parent" => \A x \in parent : x[1] # t
  /\ LinksOK(NewB(k, t, u), NewP(k, t, u), same)

\* The cycle check and the write are one step.
AddLink(k, t, u) ==
  /\ Links < MaxLinks /\ <<t, u>> \notin blocks \cup parent /\ LinkAllowed(k, t, u)
  /\ blocks' = NewB(k, t, u) /\ parent' = NewP(k, t, u)
  /\ UNCHANGED <<hands, same, status, holder, number, belief, checked, stalls, reopens, last>>

\* Broken variant: check first, write later, with other edits in between.
CheckLink(k, t, u) ==
  /\ Bug = "checkThenWrite" /\ checked = NoLink /\ LinkAllowed(k, t, u)
  /\ checked' = <<k, t, u>>
  /\ UNCHANGED <<hands, status, blocks, parent, same, holder, number, belief, stalls, reopens, last>>
WriteLink ==
  /\ checked # NoLink
  /\ blocks' = NewB(checked[1], checked[2], checked[3])
  /\ parent' = NewP(checked[1], checked[2], checked[3])
  /\ checked' = NoLink
  /\ UNCHANGED <<hands, same, status, holder, number, belief, stalls, reopens, last>>

\* Tickets waiting on t stop being ready. One that is held stays held.
Reopen(t) ==
  /\ status[t] = "done" /\ reopens < MaxReopen
  /\ status' = [status EXCEPT ![t] = "open"] /\ reopens' = reopens + 1
  /\ same' = {d \in same : d[1] # t}
  /\ UNCHANGED <<hands, blocks, parent, holder, number, belief, checked, stalls, last>>

------------------------------------------------------------------------------
(* Other ways *)

Hand(how, by, n) ==
  /\ hands < MaxHand /\ hands' = hands + 1
  /\ last' = [how |-> how, by |-> by, number |-> n]
  /\ UNCHANGED <<checked, stalls, reopens>>

Close(t) == status' = [status EXCEPT ![t] = "done"] /\ holder' = [holder EXCEPT ![t] = Nobody]
Give(s, t) ==
  /\ holder' = [holder EXCEPT ![t] = s] /\ number' = [number EXCEPT ![t] = @ + 1]
  /\ belief' = [belief EXCEPT ![s] = @ \cup {<<t, number[t] + 1>>}]

\* A ticket that nobody holds is anyone's to close. A held one is its holder's,
\* with the number of the live claim, or a manager's (TKT-23).
MayClose(s, t, n) ==
  \/ holder[t] = Nobody \/ (holder[t] = s /\ number[t] = n) \/ s \in Managers
  \/ Bug = "anyoneCloses"

\* The last pull request that closes it merged, whoever holds it (PLAN-10). Or
\* a manager finishes it, with nothing left to wait for.
Merged(t) ==
  /\ status[t] = "open" /\ (Free(t) \/ Bug = "mergeBlocked") /\ Close(t) /\ Hand("merge", Nobody, 0)
  /\ UNCHANGED <<blocks, parent, same, number, belief>>
\* A manager finishes what someone else holds. Work that nobody holds is not
\* finished this way: they close it by hand.
ManagerFinishes(s, t) ==
  /\ s \in Managers /\ holder[t] # Nobody /\ Free(t) /\ Close(t) /\ Hand("manager", s, 0)
  /\ UNCHANGED <<blocks, parent, same, number, belief>>

Cancel(s, t, n) ==
  /\ status[t] = "open" /\ MayClose(s, t, n) /\ Close(t) /\ Hand("cancel", s, n)
  /\ UNCHANGED <<blocks, parent, same, number, belief>>

MarkDuplicate(s, t, u, n) ==
  /\ t # u /\ status[t] = "open" /\ MayClose(s, t, n)
  /\ LinksOK(blocks, parent, same \cup {<<t, u>>}) \/ Bug = "duplicateInACircle"
  /\ same' = same \cup {<<t, u>>} /\ Close(t) /\ Hand("duplicate", s, n)
  /\ UNCHANGED <<blocks, parent, number, belief>>

\* Opening a pull request for review gives its author the ticket, also when it
\* waits for something (LIFE-3).
OpenReview(s, t) ==
  /\ status[t] = "open" /\ holder[t] = Nobody /\ Give(s, t) /\ Hand("review", s, 0)
  /\ UNCHANGED <<status, blocks, parent, same>>

\* A manager takes a held ticket away from its holder, for s.
TakeOver(m, t, s) ==
  /\ m \in Managers /\ holder[t] # Nobody /\ Give(s, t) /\ Hand("over", m, 0)
  /\ UNCHANGED <<status, blocks, parent, same>>

\* A manager sets any status, whatever is missing.
SetClosed(m, t) ==
  /\ m \in Managers /\ Close(t) /\ same' = {d \in same : d[1] # t} /\ Hand("hand", m, 0)
  /\ UNCHANGED <<blocks, parent, number, belief>>
SetOpen(m, t) ==
  /\ m \in Managers /\ status' = [status EXCEPT ![t] = "open"] /\ holder' = [holder EXCEPT ![t] = Nobody]
  /\ same' = {d \in same : d[1] # t} /\ Hand("hand", m, 0)
  /\ UNCHANGED <<blocks, parent, number, belief>>
SetHeld(m, t, s) ==
  /\ m \in Managers /\ holder[t] = Nobody /\ status' = [status EXCEPT ![t] = "open"] /\ Give(s, t)
  /\ same' = {d \in same : d[1] # t} /\ Hand("hand", m, 0)
  /\ UNCHANGED <<blocks, parent>>

Unlink(k, t, u) ==
  /\ <<t, u>> \in (IF k = "blocks" THEN blocks ELSE parent)
  /\ blocks' = IF k = "blocks" THEN blocks \ {<<t, u>>} ELSE blocks
  /\ parent' = IF k = "parent" THEN parent \ {<<t, u>>} ELSE parent
  /\ Hand("unlink", Nobody, 0)
  /\ UNCHANGED <<status, same, holder, number, belief>>

\* A temporary ticket is removed (TKT-17). Nothing waits for it any more, and
\* its children go to its parent. Here it stays, closed and without links.
Remove(t) ==
  LET Without(E) == {e \in E : e[1] # t /\ e[2] # t} IN
  /\ Close(t) /\ blocks' = Without(blocks) /\ same' = Without(same)
  /\ parent' = Without(parent) \cup
       {<<c, p>> \in Tickets \X Tickets : <<c, t>> \in parent /\ <<t, p>> \in parent}
  /\ Hand("remove", Nobody, 0)
  /\ UNCHANGED <<number, belief>>

OtherWays ==
  \/ \E t \in Tickets : Merged(t) \/ Remove(t)
  \/ \E s \in Sessions, t \in Tickets :
       \/ OpenReview(s, t) \/ ManagerFinishes(s, t) \/ SetClosed(s, t) \/ SetOpen(s, t)
       \/ \E n \in 0..number[t] : Cancel(s, t, n) \/ \E u \in Tickets : MarkDuplicate(s, t, u, n)
       \/ \E to \in Sessions : TakeOver(s, t, to) \/ SetHeld(s, t, to)
  \/ \E k \in {"blocks", "parent"}, t, u \in Tickets : Unlink(k, t, u)

------------------------------------------------------------------------------

Next ==
  \/ OtherWays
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
  /\ same \subseteq Tickets \X Tickets
  /\ holder \in [Tickets -> Sessions \cup {Nobody}] /\ number \in [Tickets -> Nat]

\* G5, for the relation that decides readiness.
NoCycles == Acyclic(WaitGraph(blocks, parent, same))

\* While work remains, some ticket can be started or is being worked on.
NeverStuck ==
  (\E t \in Tickets : status[t] = "open") => \E t \in Tickets : Ready(t) \/ holder[t] # Nobody

DoneIsNotHeld == \A t \in Tickets : status[t] = "done" => holder[t] = Nobody

\* What happened was one of these other ways.
By(ways) == hands' # hands /\ last'.how \in ways

\* G4: only a ready ticket can be claimed. Others can only be taken by opening
\* a pull request, or given by a manager.
ClaimOnlyReady ==
  [][\A t \in Tickets : (holder[t] = Nobody /\ holder'[t] # Nobody) => Ready(t) \/ By({"review", "hand"})]_vars

\* G3: only the live claim finishes a held ticket, even against an older claim
\* by the same session, unless its pull request merged, a manager does it, or it
\* was only temporary.
OnlyLiveClaimFinishes ==
  [][\A t \in Tickets :
       (status[t] = "open" /\ status'[t] = "done")
         => \/ holder[t] = last'.by /\ number[t] = last'.number
            \/ By({"merge", "remove"})
            \/ By({"manager", "hand", "cancel", "duplicate"}) /\ last'.by \in Managers
            \/ By({"cancel", "duplicate"}) /\ holder[t] = Nobody]_vars

\* G4: work is done only when nothing is left to wait for, unless a manager says
\* so by hand. A cancelled ticket is not work that was done.
FinishOnlyFree ==
  [][\A t \in Tickets :
       (status[t] = "open" /\ status'[t] = "done")
         => Free(t) \/ By({"cancel", "duplicate", "remove", "hand"})]_vars

\* All work gets done once sessions stop stalling and people stop reopening.
AllWorkFinishes == <>[](\A t \in Tickets : status[t] = "done")
=============================================================================
