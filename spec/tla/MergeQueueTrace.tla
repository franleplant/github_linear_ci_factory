-------------------------- MODULE MergeQueueTrace ---------------------------
(* MergeQueue, with the name of each action, for export by spec/traces.py. *)
EXTENDS MergeQueue
VARIABLE did

Name(name) == did' = name

TraceInit == Init /\ did = <<"start">>
TraceNext ==
  \/ \E p \in PRs :
       \/ Push(p) /\ Name(<<"push", p>>)
       \/ Approve(p) /\ Name(<<"approve", p, head[p]>>)
       \/ Withdraw(p) /\ Name(<<"withdraw", p>>)
       \/ Enqueue(p) /\ Name(<<"enqueue", p>>)
  \/ \E k \in 1..Cardinality(PRs) :
       \/ Raise(k) /\ Name(<<"raise", queue[k].pr>>)
       \/ StartTest(k) /\ Name(<<"start_test", Candidate(k), policy>>)
       \/ Evict(k) /\ Name(<<"evict", queue[k].pr>>)
       \/ Remove(k) /\ Name(<<"remove", queue[k].pr>>)
       \/ Land(k) /\ Name(<<"land", k>>)
  \/ \E v \in running : FinishTest(v) /\ Name(<<"finish_test", v[1], v[2], v \in passed'>>)
  \/ ChangePolicy /\ Name(<<"change_policy", policy'>>)
  \/ DirectMove /\ Name(<<"direct_move">>)
  \/ Crash /\ Name(<<"crash">>)

\* The same, where the queue does whatever it can at once, as the product does, and
\* lands one entry at a time. Then the product can go through a history step by step.
Candidates(k) == <<Candidate(k), policy>>
Due(k) ==
  \/ k \in DOMAIN queue /\ ~MayMerge(queue[k])
  \/ /\ k \in 1..Min(Window, Len(queue))
     /\ \/ Candidates(k) \notin (running \cup passed \cup failed)
        \/ Candidates(k) \in failed /\ (k = 1 \/ Candidates(k - 1) \in passed)
        \/ k = 1 /\ MayLand(1)
AtOnceNext ==
  IF \E k \in 1..Cardinality(PRs) : Due(k)
  THEN \E k \in 1..Cardinality(PRs) :
         \/ StartTest(k) /\ Name(<<"start_test", Candidate(k), policy>>)
         \/ Evict(k) /\ Name(<<"evict", queue[k].pr>>)
         \/ Remove(k) /\ Name(<<"remove", queue[k].pr>>)
         \/ k = 1 /\ Land(k) /\ Name(<<"land", k>>)
  ELSE \/ \E p \in PRs :
             \/ Push(p) /\ Name(<<"push", p>>)
             \/ Approve(p) /\ Name(<<"approve", p, head[p]>>)
             \/ Withdraw(p) /\ Name(<<"withdraw", p>>)
             \/ Enqueue(p) /\ Name(<<"enqueue", p>>)
       \/ \E v \in running : FinishTest(v) /\ Name(<<"finish_test", v[1], v[2], v \in passed'>>)
       \/ ChangePolicy /\ Name(<<"change_policy", policy'>>)
       \/ DirectMove /\ Name(<<"direct_move">>)
AtOnceSpec == TraceInit /\ [][AtOnceNext]_<<vars, did>>
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did>>
=============================================================================
