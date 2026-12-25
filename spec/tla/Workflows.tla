----------------------------- MODULE Workflows ------------------------------
(***************************************************************************)
(* Events to runs, and runs to effects: PRODUCT.md G10, G11, WF-11, WF-13, *)
(* WF-15, WF-16, FAC-9, LIFE-4.                                            *)
(*                                                                         *)
(* One workflow listens to outside events and to the event its own runs    *)
(* emit when they succeed, which is the worst case for loops. An event is  *)
(* <<root, depth>>, where depth counts the runs that led to it. Step       *)
(* GateStep needs a person's approval before it takes effect.              *)
(***************************************************************************)
EXTENDS Naturals, FiniteSets, Sequences

CONSTANTS Roots, MaxDepth, Steps, GateStep, Runners, Overlap, MaxStall, MaxRedeliver, MaxToggle, MaxPause, Bug

VARIABLES
  events,     \* durable: accepted events, each with whether the workflow was on
  on,         \* whether the workflow is on now
  inbox,      \* events waiting to be handled; redelivery puts one back
  outcome,    \* sequence of <<event, "run" or a reason>>
  runs,       \* sequence of runs in the order they were made
  believes,   \* believes[r]: attempts that runner r thinks it owns
  effects,    \* sequence of effects that landed
  stalls, redelivered, toggles, pauses

vars == <<events, on, inbox, outcome, runs, believes, effects, stalls, redelivered, toggles, pauses>>

Nobody   == "nobody"
Ended    == {"succeeded", "cancelled"}
Working  == {"running", "waiting", "cleaning"}
RunIds   == DOMAIN runs
Pending    == {i \in RunIds : runs[i].state \notin Ended}
Done(i, s) == \E k \in DOMAIN effects : effects[k].run = i /\ effects[k].step = s
Accepted   == {e.id : e \in events}
Handled(x) == \E k \in DOMAIN outcome : outcome[k][1] = x

Init ==
  /\ events = {} /\ inbox = {} /\ outcome = <<>> /\ on = TRUE
  /\ runs = <<>> /\ effects = <<>> /\ believes = [r \in Runners |-> {}]
  /\ stalls = 0 /\ redelivered = 0 /\ toggles = 0 /\ pauses = 0

Set(i, r) == runs' = [runs EXCEPT ![i] = r]

------------------------------------------------------------------------------

\* Accepting an event records whether the workflow was on at that moment.
Accept(x) ==
  /\ <<x, 0>> \notin Accepted
  /\ events' = events \cup {[id |-> <<x, 0>>, on |-> on]} /\ inbox' = inbox \cup {<<x, 0>>}
  /\ UNCHANGED <<on, outcome, runs, believes, effects, stalls, redelivered, toggles, pauses>>

Toggle ==
  /\ toggles < MaxToggle /\ toggles' = toggles + 1 /\ on' = ~on
  /\ UNCHANGED <<events, inbox, outcome, runs, believes, effects, stalls, redelivered, pauses>>

\* The sender did not see the reply and sends the event again.
Redeliver(x) ==
  /\ x \in Accepted \ inbox /\ redelivered < MaxRedeliver
  /\ redelivered' = redelivered + 1 /\ inbox' = inbox \cup {x}
  /\ UNCHANGED <<events, on, outcome, runs, believes, effects, stalls, toggles, pauses>>

NewRun(x) == [event |-> x, state |-> "queued", step |-> 1, runner |-> Nobody,
              attempt |-> 0, approved |-> FALSE]

WasOn(x) == IF Bug = "onWhenHandled" THEN on ELSE \E e \in events : e.id = x /\ e.on

\* A run that never started has nothing to clean up.
Stopped(run) == [run EXCEPT !.state = IF run.attempt = 0 THEN "cancelled" ELSE "cleaning"]

\* Cancelling the older run (WF-11) makes it clean up before the new one starts.
CancelOlder == [i \in RunIds |-> IF runs[i].state \in Ended THEN runs[i] ELSE Stopped(runs[i])]

HandleNew(x) ==
  LET Because(why) == outcome' = Append(outcome, <<x, why>>) /\ UNCHANGED runs IN
  IF ~WasOn(x) THEN Because("missed while off")
  ELSE IF ~on THEN Because("switched off since")
  ELSE IF x[2] > MaxDepth /\ Bug # "noDepthLimit" THEN Because("loop")
  ELSE IF Overlap = "skip" /\ Pending # {} THEN
    IF Bug = "silentSkip" THEN UNCHANGED <<outcome, runs>> ELSE Because("overlap")
  ELSE /\ outcome' = Append(outcome, <<x, "run">>)
       /\ runs' = Append(IF Overlap = "cancelOlder" THEN CancelOlder ELSE runs, NewRun(x))

\* Handling is one step: it takes the event out of the inbox and writes the
\* run or the reason. An event that was handled before changes nothing.
Handle(x) ==
  /\ x \in inbox /\ inbox' = inbox \ {x}
  /\ IF Handled(x) /\ Bug # "noDedupe" THEN UNCHANGED <<outcome, runs>> ELSE HandleNew(x)
  /\ UNCHANGED <<events, on, believes, effects, stalls, redelivered, toggles, pauses>>

\* The oldest that has not ended goes next. A newer one may be paused before it
\* ever starts, and nobody waits for that one.
MayStart(i) == Overlap = "both" \/ \A j \in Pending : i <= j

Start(i, r) ==
  /\ runs[i].state = "queued" /\ (MayStart(i) \/ Bug = "ignoreOverlap")
  /\ Set(i, [runs[i] EXCEPT !.state = "running", !.runner = r, !.attempt = @ + 1])
  /\ believes' = [believes EXCEPT ![r] = @ \cup {<<i, runs[i].attempt + 1>>}]
  /\ UNCHANGED <<events, on, inbox, outcome, effects, stalls, redelivered, toggles, pauses>>

\* The runner stops answering and is replaced. It is not told.
Stall(i) ==
  /\ runs[i].state \in Working /\ runs[i].runner # Nobody /\ stalls < MaxStall
  /\ stalls' = stalls + 1
  /\ Set(i, [runs[i] EXCEPT !.runner = Nobody])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, redelivered, toggles, pauses>>

Resume(i, r) ==
  /\ runs[i].state \in Working /\ runs[i].runner = Nobody
  /\ Set(i, [runs[i] EXCEPT !.runner = r, !.attempt = @ + 1])
  /\ believes' = [believes EXCEPT ![r] = @ \cup {<<i, runs[i].attempt + 1>>}]
  /\ UNCHANGED <<events, on, inbox, outcome, effects, stalls, redelivered, toggles, pauses>>

AskApproval(i) ==
  /\ runs[i].state = "running" /\ runs[i].step = GateStep /\ ~runs[i].approved
  /\ Set(i, [runs[i] EXCEPT !.state = "waiting"])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

Approve(i) ==
  /\ runs[i].state = "waiting"
  /\ Set(i, [runs[i] EXCEPT !.state = "running", !.approved = TRUE])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

Live(r, i, n) == runs[i].runner = r /\ runs[i].attempt = n

\* A runner asks Plumbline to make a step's change. Plumbline checks the
\* attempt, the state and the approval, and accepts each step of a run once.
Effect(r, i, n) ==
  LET s == runs[i].step IN
  /\ <<i, n>> \in believes[r] /\ s \in Steps /\ Len(effects) < 8
  /\ Live(r, i, n) \/ Bug = "staleRunner"
  /\ runs[i].state = "running" \/ (Bug = "effectAfterCancel" /\ runs[i].state = "cleaning")
  /\ (s = GateStep) => (runs[i].approved \/ Bug = "skipApproval")
  /\ ~Done(i, s) \/ Bug = "noStepKey"
  /\ effects' = Append(effects, [run |-> i, step |-> s, state |-> runs[i].state,
                                 live |-> Live(r, i, n), approved |-> runs[i].approved])
  /\ UNCHANGED <<events, on, inbox, outcome, runs, believes, stalls, redelivered, toggles, pauses>>

\* The step is recorded as finished after its effect. A stall can fall between.
StepDone(r, i, n) ==
  /\ Live(r, i, n) /\ runs[i].state = "running" /\ runs[i].step \in Steps /\ Done(i, runs[i].step)
  /\ Set(i, [runs[i] EXCEPT !.step = @ + 1])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

Succeed(i) ==
  /\ runs[i].state = "running" /\ runs[i].step \notin Steps
  /\ Set(i, [runs[i] EXCEPT !.state = "succeeded", !.runner = Nobody])
  /\ LET x == <<runs[i].event[1], runs[i].event[2] + 1>> IN
       IF x[2] <= MaxDepth + 1 /\ x \notin Accepted
         THEN events' = events \cup {[id |-> x, on |-> on]} /\ inbox' = inbox \cup {x}
         ELSE UNCHANGED <<events, inbox>>
  /\ UNCHANGED <<on, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

Cancel(i) ==
  /\ runs[i].state \in {"queued", "running", "waiting", "paused"}
  /\ Set(i, Stopped(runs[i]))
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

\* A paused run keeps its place and its finished steps. Continuing puts it
\* back in the queue with a new attempt.
Pause(i) ==
  /\ runs[i].state \in {"queued", "running", "waiting"} /\ pauses < MaxPause
  /\ pauses' = pauses + 1
  /\ Set(i, [runs[i] EXCEPT !.state = "paused", !.runner = Nobody])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles>>

Continue(i) ==
  /\ runs[i].state = "paused"
  /\ Set(i, [runs[i] EXCEPT !.state = "queued"])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

\* A pause has a time limit, after which the run is cancelled (WF-11).
PauseLimit(i) ==
  /\ runs[i].state = "paused" /\ Bug # "noPauseLimit"
  /\ Set(i, Stopped(runs[i]))
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

CleanedUp(i) ==
  /\ runs[i].state = "cleaning" /\ runs[i].runner # Nobody
  /\ Set(i, [runs[i] EXCEPT !.state = "cancelled", !.runner = Nobody])
  /\ UNCHANGED <<events, on, inbox, outcome, believes, effects, stalls, redelivered, toggles, pauses>>

\* Everything Plumbline does by itself. Approvals and cancels are not promised.
Platform ==
  \/ \E x \in Accepted : Handle(x)
  \/ \E i \in RunIds :
       \/ AskApproval(i) \/ Succeed(i) \/ CleanedUp(i) \/ PauseLimit(i)
       \/ \E r \in Runners :
            \/ Start(i, r) \/ Resume(i, r)
            \/ Effect(r, i, runs[i].attempt) \/ StepDone(r, i, runs[i].attempt)

Next ==
  \/ Platform \/ Toggle
  \/ \E x \in Roots : Accept(x)
  \/ \E x \in Accepted : Redeliver(x)
  \/ \E i \in RunIds :
       \/ Stall(i) \/ Approve(i) \/ Cancel(i) \/ Pause(i) \/ Continue(i)
       \/ \E r \in Runners, n \in 1..runs[i].attempt : Effect(r, i, n)

Spec == Init /\ [][Next]_vars /\ WF_vars(Platform)

------------------------------------------------------------------------------
(* Properties *)

\* G10: one outcome for each event, and a run exactly when the outcome says so.
OneOutcome == \A j, k \in DOMAIN outcome : j # k => outcome[j][1] # outcome[k][1]
RunsMatchOutcomes ==
  /\ \A i, j \in RunIds : i # j => runs[i].event # runs[j].event
  /\ {runs[i].event : i \in RunIds} = {o[1] : o \in {outcome[k] : k \in {j \in DOMAIN outcome : outcome[j][2] = "run"}}}

\* G10: only an event accepted while the workflow was on starts a run.
OffStartsNothing ==
  \A i \in RunIds : \E e \in events : e.id = runs[i].event /\ e.on

\* G10: every accepted event gets its outcome in the end.
EveryEventHandled ==
  \A x \in Roots, d \in 0..(MaxDepth + 1) : (<<x, d>> \in Accepted) ~> Handled(<<x, d>>)

\* G11
StepOnce ==
  \A j, k \in DOMAIN effects :
    j # k => <<effects[j].run, effects[j].step>> # <<effects[k].run, effects[k].step>>
OnlyLiveRunner == \A k \in DOMAIN effects : effects[k].live

\* WF-15: once a run is shown as cancelled or cleaning up, no step takes effect.
NoEffectAfterCancel == \A k \in DOMAIN effects : effects[k].state = "running"

\* FAC-9
ApprovalHolds == \A k \in DOMAIN effects : effects[k].step = GateStep => effects[k].approved

SuccessMeansAllSteps ==
  \A i \in RunIds : runs[i].state = "succeeded" => \A s \in Steps : Done(i, s)

\* WF-11
OverlapHolds == Overlap = "both" \/ Cardinality({i \in RunIds : runs[i].state \in Working}) <= 1

\* WF-13
LoopsStop == \A i \in RunIds : runs[i].event[2] <= MaxDepth

EndedStaysEnded ==
  [][\A i \in RunIds : runs[i].state \in Ended => runs'[i] = runs[i]]_vars

\* WF-16: a run never hangs. In the end each one has ended, unless some run
\* is waiting for a person.
RunsSettle == <>[](Pending = {} \/ \E i \in RunIds : runs[i].state = "waiting")
=============================================================================
