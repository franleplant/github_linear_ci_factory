--------------------------- MODULE MessagesTrace ----------------------------
(* Messages, with the name of each action, for export by spec/traces.py. *)
EXTENDS Messages
VARIABLE did

Name(name) == did' = name

TraceInit == Init /\ did = <<"start">>
TraceNext ==
  \/ \E m \in Messages :
       \/ Send(m) /\ Name(<<"send", m>>)
       \/ Receive(m) /\ Name(<<"receive", m>>)
       \/ Ack(m) /\ Name(<<"ack", m>>)
       \/ LoseRequest(m) /\ Name(<<"lose_request", m>>)
       \/ LoseAck(m) /\ Name(<<"lose_ack", m>>)
  \/ \E p \in pushes :
       \/ LosePush(p) /\ Name(<<"lose_push", p>>)
       \/ ShowPush(p) /\ Name(<<"show_push", p>>)
  \/ \E r \in Readers : CatchUp(r) /\ Name(<<"catch_up", r>>)
  \/ Crash /\ Name(<<"crash">>)
TraceSpec == TraceInit /\ [][TraceNext]_<<vars, did>>
=============================================================================
