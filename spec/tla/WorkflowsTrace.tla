--------------------------- MODULE WorkflowsTrace ---------------------------
(* Workflows, with the name of each action, for export by spec/traces.py. *)
EXTENDS Workflows
VARIABLE did

Name(name) == did' = name

TraceInit == Init /\ did = <<"start">>
TraceNext ==
  \/ Toggle /\ Name(<<"toggle">>)
  \/ \E x \in Roots : Accept(x) /\ Name(<<"accept", x>>)
  \/ \E x \in Accepted :
       \/ Redeliver(x) /\ Name(<<"redeliver", x>>)
       \/ Handle(x) /\ Name(<<"handle", x>>)
  \/ \E i \in RunIds :
       \/ AskApproval(i) /\ Name(<<"ask_approval", i>>)
       \/ Approve(i) /\ Name(<<"approve", i>>)
       \/ Succeed(i) /\ Name(<<"succeed", i>>)
       \/ CleanedUp(i) /\ Name(<<"cleaned_up", i>>)
       \/ PauseLimit(i) /\ Name(<<"pause_limit", i>>)
       \/ Stall(i) /\ Name(<<"stall", i>>)
       \/ Cancel(i) /\ Name(<<"cancel", i>>)
       \/ Pause(i) /\ Name(<<"pause", i>>)
       \/ Continue(i) /\ Name(<<"continue", i>>)
       \/ \E r \in Runners :
            \/ Start(i, r) /\ Name(<<"start_run", i, r>>)
            \/ Resume(i, r) /\ Name(<<"resume", i, r>>)
            \/ \E n \in 1..runs[i].attempt :
                 \/ Effect(r, i, n) /\ Name(<<"effect", r, i, n>>)
                 \/ StepDone(r, i, n) /\ Name(<<"step_done", r, i, n>>)
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did>>
=============================================================================
