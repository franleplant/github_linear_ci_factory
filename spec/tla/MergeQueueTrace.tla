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
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did>>
=============================================================================
