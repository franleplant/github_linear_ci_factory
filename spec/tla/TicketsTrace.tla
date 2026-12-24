---------------------------- MODULE TicketsTrace ----------------------------
(* Tickets, with the name of each action, for export by spec/traces.py. *)
EXTENDS Tickets
VARIABLES did, ready

Named(name) == did' = name /\ ready' = {t \in Tickets : Ready(t)'}

TraceInit == Init /\ did = <<"start">> /\ ready = {t \in Tickets : Ready(t)}
TraceNext ==
  \/ \E s \in Sessions, t \in Tickets :
       \/ Claim(s, t) /\ Named(<<"claim", s, t>>)
       \/ \E n \in 1..number[t] : Finish(s, t, n) /\ Named(<<"finish", s, t, n>>)
  \/ \E t \in Tickets :
       \/ Expire(t) /\ Named(<<"expire", t>>)
       \/ Reopen(t) /\ Named(<<"reopen", t>>)
  \/ \E k \in {"blocks", "parent"}, t, u \in Tickets :
       \/ AddLink(k, t, u) /\ Named(<<"link", k, t, u>>)
       \/ Unlink(k, t, u) /\ Named(<<"unlink", k, t, u>>)
  \/ \E t \in Tickets :
       \/ Merged(t) /\ Named(<<"merged", t>>)
       \/ Remove(t) /\ Named(<<"remove", t>>)
  \/ \E s \in Sessions, t \in Tickets :
       \/ OpenReview(s, t) /\ Named(<<"open_review", s, t>>)
       \/ ManagerFinishes(s, t) /\ Named(<<"manager_finishes", s, t>>)
       \/ SetClosed(s, t) /\ Named(<<"set_closed", s, t>>)
       \/ SetOpen(s, t) /\ Named(<<"set_open", s, t>>)
       \/ \E n \in 0..number[t] :
            \/ Cancel(s, t, n) /\ Named(<<"cancel", s, t, n>>)
            \/ \E u \in Tickets : MarkDuplicate(s, t, u, n) /\ Named(<<"duplicate", s, t, u, n>>)
       \/ \E to \in Sessions :
            \/ TakeOver(s, t, to) /\ Named(<<"take_over", s, t, to>>)
            \/ SetHeld(s, t, to) /\ Named(<<"set_held", s, t, to>>)
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did, ready>>
=============================================================================
