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
  \/ \E k \in {"blocks", "parent"}, t, u \in Tickets : AddLink(k, t, u) /\ Named(<<"link", k, t, u>>)
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did, ready>>
=============================================================================
