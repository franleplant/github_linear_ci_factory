------------------------------ MODULE Messages ------------------------------
(***************************************************************************)
(* Sending and reading in one conversation: PRODUCT.md G12, CHAT-16.       *)
(*                                                                         *)
(* The network loses, repeats and reorders. The server crashes and keeps   *)
(* only what it stored. A reader is always sent the message with its       *)
(* position in the conversation.                                           *)
(***************************************************************************)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Messages, Readers, MaxCrash, Bug

VARIABLES
  stored,    \* durable: the conversation
  buffer,    \* volatile: accepted but not stored yet (broken variant only)
  requests,  \* send requests on the network; they can arrive again
  acks,      \* replies on the network
  state,     \* state[m] on the sender's screen: "draft", "sending", "sent"
  pushes,    \* live updates on their way: <<reader, position, message>>
  view,      \* view[r]: what reader r sees
  crashes

vars == <<stored, buffer, requests, acks, state, pushes, view, crashes>>

Range(s) == {s[i] : i \in DOMAIN s}

Init ==
  /\ stored = <<>> /\ buffer = <<>> /\ requests = {} /\ acks = {} /\ pushes = {}
  /\ state = [m \in Messages |-> "draft"] /\ view = [r \in Readers |-> <<>>] /\ crashes = 0

\* Sending again after a lost reply uses the same key, which is m itself.
Send(m) ==
  /\ state[m] \in {"draft", "sending"} /\ m \notin requests
  /\ state' = [state EXCEPT ![m] = "sending"] /\ requests' = requests \cup {m}
  /\ UNCHANGED <<stored, buffer, acks, pushes, view, crashes>>

Receive(m) ==
  /\ m \in requests /\ requests' = requests \ {m}
  /\ acks' = acks \cup {m}
  /\ IF Bug = "ackBeforeStore"
       THEN buffer' = Append(buffer, m) /\ UNCHANGED <<stored, pushes>>
       ELSE /\ UNCHANGED buffer
            /\ IF m \in Range(stored) /\ Bug # "noKey"
                 THEN UNCHANGED <<stored, pushes>>
                 ELSE /\ Len(stored) < Cardinality(Messages) + 1
                      /\ stored' = Append(stored, m)
                      /\ pushes' = pushes \cup {<<r, Len(stored) + 1, m>> : r \in Readers}
  /\ UNCHANGED <<state, view, crashes>>

Flush ==
  /\ buffer # <<>> /\ stored' = Append(stored, Head(buffer)) /\ buffer' = Tail(buffer)
  /\ UNCHANGED <<requests, acks, state, pushes, view, crashes>>

Ack(m) ==
  /\ m \in acks /\ acks' = acks \ {m} /\ state' = [state EXCEPT ![m] = "sent"]
  /\ UNCHANGED <<stored, buffer, requests, pushes, view, crashes>>

LoseRequest(m) == m \in requests /\ requests' = requests \ {m}
                  /\ UNCHANGED <<stored, buffer, acks, state, pushes, view, crashes>>
LoseAck(m)     == m \in acks /\ acks' = acks \ {m}
                  /\ UNCHANGED <<stored, buffer, requests, state, pushes, view, crashes>>
LosePush(p)    == p \in pushes /\ pushes' = pushes \ {p}
                  /\ UNCHANGED <<stored, buffer, requests, acks, state, view, crashes>>

\* A live update is shown only if it is the next position. Anything else
\* means a gap or a repeat and is left to CatchUp.
ShowPush(p) ==
  /\ p \in pushes /\ pushes' = pushes \ {p}
  /\ view' = IF p[2] = Len(view[p[1]]) + 1 \/ Bug = "showAnyPush"
               THEN [view EXCEPT ![p[1]] = Append(@, p[3])] ELSE view
  /\ UNCHANGED <<stored, buffer, requests, acks, state, crashes>>

CatchUp(r) ==
  /\ Len(view[r]) < Len(stored)
  /\ view' = [view EXCEPT ![r] = @ \o SubSeq(stored, Len(@) + 1, Len(stored))]
  /\ UNCHANGED <<stored, buffer, requests, acks, state, pushes, crashes>>

Crash ==
  /\ crashes < MaxCrash /\ crashes' = crashes + 1
  /\ buffer' = <<>> /\ pushes' = {}
  /\ UNCHANGED <<stored, requests, acks, state, view>>

Next ==
  \/ \E m \in Messages : Send(m) \/ Receive(m) \/ Ack(m) \/ LoseRequest(m) \/ LoseAck(m)
  \/ \E p \in pushes : LosePush(p) \/ ShowPush(p)
  \/ \E r \in Readers : CatchUp(r)
  \/ Flush \/ Crash

Fairness ==
  /\ \A m \in Messages :
       /\ WF_vars(state[m] = "sending" /\ Send(m)) /\ SF_vars(Receive(m)) /\ SF_vars(Ack(m))
  /\ \A r \in Readers : WF_vars(CatchUp(r))

Spec == Init /\ [][Next]_vars /\ Fairness

------------------------------------------------------------------------------
(* Properties *)

\* G12: every reader sees the conversation from its start, without gaps,
\* repeats or a different order.
SameOrder == \A r \in Readers :
  Len(view[r]) <= Len(stored) /\ view[r] = SubSeq(stored, 1, Len(view[r]))

NoRepeats == \A i, j \in DOMAIN stored : i # j => stored[i] # stored[j]

\* G12: shown as sent means it is kept.
SentIsKept == \A m \in Messages : state[m] = "sent" => m \in Range(stored)

NothingLost == [][Len(stored') >= Len(stored) /\ SubSeq(stored', 1, Len(stored)) = stored]_vars

SendingSettles == \A m \in Messages : (state[m] = "sending") ~> (state[m] = "sent")
AllReadersSeeIt ==
  \A m \in Messages, r \in Readers : (m \in Range(stored)) ~> (m \in Range(view[r]))
=============================================================================
