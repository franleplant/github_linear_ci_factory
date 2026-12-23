----------------------------- MODULE MergeQueue -----------------------------
(***************************************************************************)
(* The merge queue: PRODUCT.md G1, G2, CODE-8, PR-5, MQ-1 to MQ-7, MQ-13, *)
(* MQ-14, LIFE-2.                                                          *)
(*                                                                         *)
(* An entry is a pull request pinned at one version. A stack that lands as *)
(* one unit (MQ-8) counts as one entry. The branch is the sequence of      *)
(* entries that landed. A candidate is the exact branch plus a prefix of   *)
(* the queue, so a verdict belongs to one exact content and one version of *)
(* the policy. "failed" means failed after the allowed retries (MQ-5).     *)
(* A failing case recorded while tests run adds a check that must pass,    *)
(* which is what ChangePolicy does. The limit on queueing again after      *)
(* failures only takes behaviours away. Both are in Merge.lean.            *)
(*                                                                         *)
(* Bug selects a deliberately broken variant. spec/check.py runs each one  *)
(* and fails unless TLC finds the violation, which shows that the          *)
(* properties below can fail.                                              *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS PRs, MaxVer, Window, MaxDirect, MaxCrash, MaxPolicy, MaxOvertake, Bug

VARIABLES
  main,      \* durable git ref: sequence of entries
  head,      \* head[p]: current version of the pull request
  approved,  \* approved[p]: the version that was approved, 0 for none
  policy,    \* version of the branch policy; each change adds a required check
  queue,     \* durable: entries waiting to land
  overtaken, \* overtaken[p]: how many times p was passed while queued
  merged,    \* durable: pull requests recorded as merged
  running,   \* volatile: tests in progress, <<candidate, policy>>
  passed,    \* durable verdicts
  failed,
  decided,   \* broken variants only: a landing decided on but not written
  crashes

vars == <<main, head, approved, policy, queue, overtaken, merged, running, passed, failed, decided, crashes>>

Direct   == "direct"
Nothing  == <<>>

Range(s)      == {s[i] : i \in DOMAIN s}
Min(a, b)     == IF a < b THEN a ELSE b
Candidate(k)  == main \o SubSeq(queue, 1, k)
Named(s)      == {s[i].pr : i \in DOMAIN s}
InQueue(p)    == p \in Named(queue)
Without(s, i) == SubSeq(s, 1, i - 1) \o SubSeq(s, i + 1, Len(s))
Drop(P)       == SelectSeq(queue, LAMBDA c : c.pr \notin P)
Directs       == Cardinality({i \in DOMAIN main : main[i].pr = Direct})
StartsWith(s, t) == Len(s) >= Len(t) /\ SubSeq(s, 1, Len(t)) = t
\* A result applies only to the contents an entry would land as right now.
\* When something ahead changes, results that no longer apply are dropped and
\* the entry goes back to waiting (LIFE-2).
Applies(v) ==
  \/ \E k \in DOMAIN queue' : v[1] = main' \o SubSeq(queue', 1, k) /\ (v[2] = policy' \/ Bug = "oldPolicy")
  \/ Bug = "testAlone"
DropStale ==
  /\ running' = {v \in running : Applies(v)}
  /\ passed'  = {v \in passed  : Applies(v)}
  /\ failed'  = {v \in failed  : Applies(v)}

Init ==
  /\ main = <<>> /\ queue = <<>>
  /\ head = [p \in PRs |-> 1] /\ approved = [p \in PRs |-> 0]
  /\ overtaken = [p \in PRs |-> 0] /\ policy = 1
  /\ merged = {} /\ running = {} /\ passed = {} /\ failed = {}
  /\ decided = Nothing /\ crashes = 0

------------------------------------------------------------------------------
(* People and agents *)

\* New commits remove the approval and take the entry out of the queue.
Push(p) ==
  /\ head[p] < MaxVer /\ p \notin merged
  /\ head' = [head EXCEPT ![p] = @ + 1]
  /\ approved' = [approved EXCEPT ![p] = 0]
  /\ queue' = IF Bug = "keepQueued" THEN queue ELSE Drop({p})
  /\ UNCHANGED <<main, policy, overtaken, merged, decided, crashes>>
  /\ DropStale

Approve(p) ==
  /\ p \notin merged /\ approved[p] # head[p]
  /\ approved' = [approved EXCEPT ![p] = head[p]]
  /\ UNCHANGED <<main, head, policy, queue, overtaken, merged, running, passed, failed, decided, crashes>>

Withdraw(p) ==
  /\ approved[p] # 0 /\ p \notin merged
  /\ approved' = [approved EXCEPT ![p] = 0]
  /\ UNCHANGED <<main, head, policy, queue, overtaken, merged, running, passed, failed, decided, crashes>>

Enqueue(p) ==
  /\ p \notin merged /\ ~InQueue(p) /\ approved[p] = head[p]
  /\ queue' = Append(queue, [pr |-> p, ver |-> head[p]])
  /\ overtaken' = [overtaken EXCEPT ![p] = 0]
  /\ UNCHANGED <<main, head, approved, policy, merged, decided, crashes>>
  /\ DropStale

\* Raised priority: p moves ahead of the entry before it (MQ-6).
Raise(k) ==
  /\ MaxOvertake > 0 /\ k \in 2..Len(queue)
  /\ overtaken[queue[k-1].pr] < MaxOvertake \/ Bug = "noOvertakeLimit"
  /\ queue' = [queue EXCEPT ![k] = queue[k-1], ![k-1] = queue[k]]
  /\ overtaken' = IF Bug = "noOvertakeLimit" THEN overtaken
                  ELSE [overtaken EXCEPT ![queue[k-1].pr] = @ + 1]
  /\ UNCHANGED <<main, head, approved, policy, merged, decided, crashes>>
  /\ DropStale

\* A check becomes required while entries are being tested.
ChangePolicy ==
  /\ policy < MaxPolicy
  /\ policy' = policy + 1
  /\ UNCHANGED <<main, head, approved, queue, overtaken, merged, decided, crashes>>
  /\ DropStale

\* The branch moves by another permitted route, to contents that passed.
DirectMove ==
  /\ Directs < MaxDirect
  /\ main' = Append(main, [pr |-> Direct, ver |-> 1])
  /\ UNCHANGED <<head, approved, policy, queue, overtaken, merged, decided, crashes>>
  /\ DropStale

------------------------------------------------------------------------------
(* The queue *)

StartTest(k) ==
  /\ k \in 1..Min(Window, Len(queue))
  /\ <<Candidate(k), policy>> \notin (running \cup passed \cup failed)
  /\ running' = running \cup {<<Candidate(k), policy>>}
  /\ UNCHANGED <<main, head, approved, policy, queue, overtaken, merged, passed, failed, decided, crashes>>

FinishTest(v) ==
  /\ v \in running
  /\ running' = running \ {v}
  /\ \/ passed' = passed \cup {v} /\ UNCHANGED failed
     \/ failed' = failed \cup {v} /\ UNCHANGED passed
  /\ UNCHANGED <<main, head, approved, policy, queue, overtaken, merged, decided, crashes>>

\* An entry is removed only when everything ahead of it passes without it.
\* Queueing it again tests it again.
Evict(k) ==
  /\ k \in 1..Min(Window, Len(queue))
  /\ <<Candidate(k), policy>> \in failed
  /\ k = 1 \/ <<Candidate(k - 1), policy>> \in passed \/ Bug = "evictInnocent"
  /\ queue' = Without(queue, k)
  /\ UNCHANGED <<main, head, approved, policy, overtaken, merged, decided, crashes>>
  /\ DropStale

MayMerge(c) == approved[c.pr] = c.ver /\ head[c.pr] = c.ver

\* The policy no longer holds for an entry, so it leaves (MQ-7).
Remove(k) ==
  /\ k \in DOMAIN queue /\ ~MayMerge(queue[k])
  /\ Bug # "confirmEarly"
  /\ queue' = Without(queue, k)
  /\ UNCHANGED <<main, head, approved, policy, overtaken, merged, decided, crashes>>
  /\ DropStale

Tested(k) ==
  CASE Bug = "testAlone"    -> \E v \in passed : v[1][Len(v[1])] = queue[k]
    [] Bug = "oldPolicy"    -> \E n \in 1..policy : <<Candidate(k), n>> \in passed
    [] OTHER                -> <<Candidate(k), policy>> \in passed

MayLand(k) ==
  /\ Tested(k)
  /\ (\A i \in 1..k : MayMerge(queue[i])) \/ Bug \in {"confirmEarly", "keepQueued"}

\* The moment of merging. Every condition is confirmed in the same commit that
\* moves the branch and marks the pull requests as merged. A group lands in
\* one move and never passes through a state that was not tested (MQ-3).
Land(k) ==
  /\ k \in 1..Min(Window, Len(queue)) /\ MayLand(k)
  /\ Bug \notin {"decideThenWrite", "landAgain"}
  /\ main' = Candidate(k)
  /\ merged' = merged \cup Named(SubSeq(queue, 1, k))
  /\ queue' = SubSeq(queue, k + 1, Len(queue))
  /\ UNCHANGED <<head, approved, policy, overtaken, decided, crashes>>
  /\ DropStale

\* Broken variants: decide in one step and write in a later one.
Decide(k) ==
  /\ Bug \in {"decideThenWrite", "landAgain"} /\ decided = Nothing
  /\ k \in 1..Min(Window, Len(queue)) /\ MayLand(k)
  /\ decided' = SubSeq(queue, 1, k)
  /\ UNCHANGED <<main, head, approved, policy, queue, overtaken, merged, running, passed, failed, crashes>>
Write ==
  /\ decided # Nothing /\ Len(main) <= Cardinality(PRs) + MaxDirect
  /\ main' = main \o decided
  /\ merged' = merged \cup Named(decided) /\ queue' = Drop(Named(decided))
  /\ decided' \in {Nothing, IF Bug = "landAgain" THEN decided ELSE Nothing}
  /\ UNCHANGED <<head, approved, policy, overtaken, running, passed, failed, crashes>>

Crash ==
  /\ crashes < MaxCrash
  /\ crashes' = crashes + 1 /\ running' = {}
  /\ UNCHANGED <<main, head, approved, policy, queue, overtaken, merged, passed, failed, decided>>

Next ==
  \/ \E p \in PRs : Push(p) \/ Approve(p) \/ Withdraw(p) \/ Enqueue(p)
  \/ \E k \in 1..Cardinality(PRs) : Raise(k) \/ StartTest(k) \/ Evict(k) \/ Remove(k) \/ Land(k) \/ Decide(k)
  \/ \E v \in running : FinishTest(v)
  \/ ChangePolicy \/ DirectMove \/ Write \/ Crash

\* Whatever the queue can do for a place again and again, it does in the end.
\* People may go on approving, withdrawing and queueing for ever.
Fairness ==
  \A k \in 1..Window :
    /\ SF_vars(StartTest(k)) /\ SF_vars(k <= Len(queue) /\ FinishTest(<<Candidate(k), policy>>))
    /\ SF_vars(Evict(k)) /\ SF_vars(Remove(k)) /\ SF_vars(Land(k))

Spec == Init /\ [][Next]_vars /\ Fairness

------------------------------------------------------------------------------
(* Properties *)

TypeOK ==
  /\ head \in [PRs -> 1..MaxVer] /\ approved \in [PRs -> 0..MaxVer] /\ policy \in 1..MaxPolicy
  /\ Named(queue) \subseteq PRs /\ Named(main) \subseteq PRs \cup {Direct}
  /\ merged \subseteq PRs

\* G1: the queue moves the branch only to contents that passed the checks
\* the policy requires at that moment.
OnlyTestedLands ==
  [][(main' # main /\ main'[Len(main')].pr # Direct) => <<main', policy>> \in passed]_vars

\* G2: what landed is the current head, and it was approved when it landed.
LandedIsApprovedHead ==
  \A i \in DOMAIN main :
    main[i].pr # Direct => main[i].ver = head[main[i].pr] /\ main[i].ver = approved[main[i].pr]

\* G2: at most once.
LandedOnce ==
  \A i, j \in DOMAIN main : (i # j /\ main[i].pr # Direct) => main[i].pr # main[j].pr

QueuedOnce == \A i, j \in DOMAIN queue : i # j => queue[i].pr # queue[j].pr

\* MQ-13: nothing is shown as merged unless it is on the branch.
MergedIsTrue == merged \subseteq Named(main)

\* MQ-3, MQ-4: only the entry responsible for a failure is removed for it.
EvictOnlyCulprit ==
  [][\A k \in DOMAIN queue :
       (queue' = Without(queue, k) /\ main' = main /\ approved' = approved /\ MayMerge(queue[k]))
         => (k = 1 \/ <<Candidate(k - 1), policy>> \in passed)]_vars

BranchOnlyGrows == [][StartsWith(main', main)]_vars

\* MQ-6: a queued entry always leaves the queue in the end.
QueueDrains == \A p \in PRs : InQueue(p) ~> ~InQueue(p)
=============================================================================
