import Lean.Data.Json
import Plumbline
/-!
# The oracle

Runs the proved functions so that real code can be compared with them. It
reads one JSON object per line and writes one per line. See `spec/README.md`
for the commands. This file only translates between JSON and the model, and
nothing in it is proved.
-/
open Lean (Json ToJson toJson)
open Plumbline

structure World where
  /-- Names in the order they were first seen. A name's place is its number. -/
  names : Array String := #[]
  tickets : Tickets.State := {}
  merge : Merge.State := {}
  oversight : Oversight.State := {}
  members : Members.State := Members.founded (fun _ => true) 0
  prs : Array Nat := #[]

abbrev M := StateT World (Except String)

def number (name : String) : M Nat := do
  let w ← get
  match w.names.idxOf? name with
  | some i => return i
  | none =>
    set { w with names := w.names.push name }
    return w.names.size

def nameOf (w : World) (i : Nat) : String := w.names.getD i s!"#{i}"

def field (j : Json) (k : String) : M Json := liftM (j.getObjVal? k)
def str (j : Json) (k : String) : M String := do liftM (← field j k).getStr?
def nat (j : Json) (k : String) : M Nat := do liftM (← field j k).getNat?
def truth (j : Json) (k : String) : M Bool := do liftM (← field j k).getBool?
def orElse {α : Type} (j : Json) (k : String) (d : α) (f : Json → String → M α) : M α :=
  match j.getObjVal? k with
  | .ok .null | .error _ => pure d
  | .ok _ => f j k
def ident (j : Json) (k : String) : M Nat := do number (← str j k)

def okWith (state : Json) : Json := .mkObj [("ok", true), ("state", state)]
def refusedWith (why : String) (state : Json) : Json :=
  .mkObj [("ok", false), ("refused", why), ("state", state)]
def answer (result : Json) : Json := .mkObj [("ok", true), ("result", result)]

/-! ## Tickets -/

def statusName : Tickets.Status → String
  | .notStarted => "not_started" | .inProgress => "in_progress" | .inReview => "in_review"
  | .done => "done" | .cancelled => "cancelled" | .duplicate => "duplicate"

def refusalName : Tickets.Refusal → String
  | .unknownTicket => "unknown_ticket" | .exists_ => "exists" | .cycle => "cycle"
  | .notReady => "not_ready" | .held => "held" | .staleClaim => "stale_claim"
  | .waiting => "waiting" | .final => "final" | .badInput => "bad_input"

def ticketsJson (w : World) : Json :=
  let s := w.tickets
  let ready := Tickets.ready s
  toJson <| s.ids.map fun t =>
    let x := s.ticket t
    Json.mkObj [("id", nameOf w t), ("status", statusName x.status), ("holder", toJson x.holder),
      ("claim", x.claim), ("expires", toJson x.expires), ("ready", ready.contains t)]

def kind (j : Json) : M Tickets.Kind := do
  match ← str j "kind" with
  | "blocks" => return .blocks
  | "parent" => return .parent
  | "duplicate" => return .duplicate
  | k => throw s!"unknown kind {k}"

def ticketCmd (op : String) (i : Json) : M (Option Tickets.Cmd) := do
  let t := ident i "ticket"
  let n := nat i "claim"
  match op with
  | "ticket.create" => return some (.create (← t))
  | "ticket.link" => return some (.link (← kind i) (← ident i "from") (← ident i "to"))
  | "ticket.unlink" => return some (.unlink (← kind i) (← ident i "from") (← ident i "to"))
  | "ticket.put_off" => return some (.putOff (← t) (← nat i "until"))
  | "ticket.claim" => return some (.claim (← t) (← nat i "lease_ms"))
  | "ticket.renew" => return some (.renew (← t) (← n))
  | "ticket.release" => return some (.release (← t) (← n))
  | "ticket.review" => return some (.review (← t) (← n))
  | "ticket.needs_work" => return some (.needsWork (← t))
  | "ticket.waiting" => return some (.waitsOnOthers (← t))
  | "ticket.closed_unmerged" => return some (.closedUnmerged (← t))
  | "ticket.finish" => return some (.finish (← t) (← n))
  | "ticket.complete" => return some (.complete (← t))
  | "ticket.cancel" => return some (.cancel (← t) (← orElse i "claim" 0 nat))
  | "ticket.reopen" => return some (.reopen (← t))
  | _ => return none

/-! ## Merging -/

def mergeRefusal : Merge.Refusal → String
  | .merged => "merged" | .queued => "queued" | .notQueued => "not_queued"
  | .notApproved => "not_approved" | .outOfDate => "out_of_date" | .untested => "untested"
  | .caseUntested => "case_untested" | .tooOften => "queued_too_often"
  | .badInput => "bad_input"

def changesJson (w : World) (cs : List Merge.Change) : Json :=
  toJson <| cs.map fun c => Json.mkObj [("pr", nameOf w c.pr), ("version", c.ver)]

def mergeJson (w : World) : Json :=
  .mkObj [("branch", changesJson w w.merge.content), ("queue", changesJson w w.merge.queue),
    ("prs", toJson <| w.prs.toList.map fun p => Json.mkObj [("pr", nameOf w p),
      ("head", w.merge.head p), ("approved", toJson (w.merge.approved p)),
      ("failed_removals", Merge.failures w.merge p),
      ("too_often", Merge.tooOften w.merge p),
      ("cases", toJson ((w.merge.cases.filter (·.1 = p)).map (nameOf w ·.2)))])]

def pr (i : Json) : M Nat := do
  let p ← ident i "pr"
  modify fun w => if w.prs.contains p then w else { w with prs := w.prs.push p }
  return p

def contents (i : Json) : M Merge.Content := do
  let cs ← liftM (← field i "contents").getArr?
  cs.toList.mapM fun c => return ⟨← pr c, ← nat c "version"⟩

def mergeCmd (op : String) (i : Json) : M (Option Merge.Cmd) := do
  match op with
  | "merge.require" =>
    let cs ← liftM (← field i "checks").getArr?
    return some (.require (← cs.toList.mapM fun c => do number (← liftM c.getStr?)))
  | "merge.push" => 
    let p ← pr i
    -- Without a name, the files are like no others.
    let new := do number s!"files of {p} at {(← get).merge.head p + 1}"
    let files ← orElse i "files" none fun j k => some <$> str j k
    return some (.push p (← match files with
      | none => .named <$> new | some "first" => pure (.first p) | some f => .named <$> number s!"files {f}"))
  | "merge.approve" => return some (.approve (← pr i) (← nat i "version"))
  | "merge.withdraw" => return some (.withdraw (← pr i))
  | "merge.waive_approval" => return some (.waive (← pr i))
  | "merge.enqueue" => return some (.enqueue (← pr i))
  | "merge.remove" => return some (.remove (← pr i) (← orElse i "failed" false truth))
  | "merge.result" => 
    return some (.result (← contents i) (← ident i "check") (← truth i "pass") (← orElse i "entry" 0 nat))
  | "merge.record_case" => return some (.record (← pr i) (← ident i "case"))
  | "merge.retire_case" => return some (.retire (← pr i) (← ident i "case"))
  | "merge.limit" => return some (.setLimit (← orElse i "times" none fun j k => some <$> nat j k))
  | "merge.allow_try" => return some (.allowTry (← pr i))
  | "merge.unattended" => return some (.setUnattended (← pr i) (← truth i "on"))
  | "merge.land" => return some (.land (← nat i "count"))
  | _ => return none

/-! ## Questions with no state -/

def level (j : Json) : M Evidence.Level := do
  match ← str j "level" with
  | "asserted" => return .asserted | "reviewed" => return .reviewed
  | "demonstrated" => return .demonstrated | "tested" => return .tested
  | "checked" => return .checked | "proved" => return .proved
  | l => throw s!"unknown level {l}"

def levelName : Evidence.Level → String
  | .asserted => "asserted" | .reviewed => "reviewed" | .demonstrated => "demonstrated"
  | .tested => "tested" | .checked => "checked" | .proved => "proved"

def evidence (j : Json) : M (Evidence.Evidence × Option Nat) := do
  let outcome ← match ← str j "outcome" with
    | "pass" => pure Evidence.Outcome.pass
    | "fail" => pure .fail
    | _ => pure .none
  let origin ← match ← str j "origin" with
    | "plumbline" => pure Evidence.Origin.plumbline
    | "reported_accepted" => pure (.reported true)
    | "reported" => pure (.reported false)
    | o => throw s!"unknown origin {o}"
  let flag := fun k => orElse j k false truth
  let now ← orElse j "inputs_now" none fun j k => some <$> nat j k
  return ({ level := ← level j, outcome, origin, version := ← nat j "version",
            inputs := ← nat j "inputs", model := ← flag "model", tied := ← flag "tied",
            byProducer := ← flag "by_producer", matched := ← flag "matched",
            against := ← flag "against" }, now)

def headline (i : Json) : M Json := do
  let es ← (← liftM (← field i "evidence").getArr?).toList.mapM evidence
  let view : Evidence.View :=
    { version := ← nat i "version", inputsNow := fun e => (es.find? (·.1 = e)).bind (·.2) }
  let items := es.map (·.1)
  let (name, reviewed) := match Evidence.headline view items with
    | .failing => ("failing", Json.null)
    | .noEvidence => ("none", .null)
    | .level l m => (levelName l, .bool m)
  return .mkObj [("headline", name), ("match_reviewed", reviewed),
    ("supported", Evidence.supported view items)]

def actionNames : List (String × Access.Action) :=
  [("view", .view), ("comment", .comment), ("view_transcript", .viewTranscript),
    ("edit_tickets", .editTickets), ("approve", .approve), ("start_workflow", .startWorkflow),
    ("answer_decision", .answerDecision), ("accept_untrusted", .acceptUntrusted),
    ("change_workflow", .changeWorkflow), ("store_secret", .storeSecret), ("use_secret", .useSecret),
    ("control_runs", .controlRuns), ("change_access", .changeAccess),
    ("change_policy", .changePolicy), ("close_flag", .closeFlag),
    ("accept_rule_change", .acceptRuleChange)]

def who (i : Json) : M (Access.Actor × Option Access.Level) := do
  let level ← orElse i "level" none fun j k => do
    match ← str j k with
    | "anyone" => return some Access.Level.anyone | "outsider" => return some .outsider
    | "read" => return some .read | "write" => return some .write | "manage" => return some .manage
    | l => throw s!"unknown level {l}"
  return (if ← truth i "person" then .person else .program, level)

def access (i : Json) : M Json := do
  let some action := actionNames.lookup (← str i "action") | throw "unknown action"
  let (actor, level) ← who i
  return .bool (Access.allowed { actor, level, action, route := .api })

/-! ## Rules and flags -/

def oversightRefusal : Oversight.Refusal → String
  | .unknown => "unknown" | .noReason => "no_reason" | .notAllowed => "not_allowed"
  | .textChanged => "text_changed" | .outOfDate => "out_of_date" | .noMove => "no_move" | .noVersion => "no_version" | .held => "held"

def lookJson (w : World) (l : Oversight.Look) : Json :=
  let (name, version) := match l with
    | .harmless _ => ("harmless", none) | .problem _ v => ("problem", some v)
    | .accepted _ v => ("accepted", some v)
  .mkObj [("outcome", name), ("version", toJson version), ("by", nameOf w l.who.id)]

def oversightJson (w : World) : Json :=
  let s := w.oversight
  let text : Option Nat → Json := fun t => toJson (t.map (nameOf w))
  .mkObj [("rules", toJson <| ((s.agreed.map (·.rule)).eraseDups.filterMap fun r =>
        (s.inForce r).map fun t => Json.mkObj [("rule", nameOf w r), ("text", nameOf w t)])),
    ("proposals", toJson <| s.proposals.map fun p => Json.mkObj [("rule", nameOf w p.rule),
      ("text", text p.text), ("by", nameOf w p.by_)]),
    ("flags", toJson <| s.flags.map fun f => Json.mkObj [("runs", toJson <| f.runs.map (nameOf w)),
      ("steps", toJson <| f.looks.reverse.map (lookJson w))]),
    ("hold", s.hold), ("other", s.other), ("newest", s.newest)]

def oversightCmd (op : String) (i : Json) : M (Option Oversight.Cmd) := do
  let text := orElse i "text" none fun j k => some <$> ident j k
  let reason := orElse i "reason" false truth
  let sponsor := orElse i "sponsor" false truth
  let runs : M (List Nat) := do
    let rs ← liftM (← field i "runs").getArr?
    rs.toList.mapM fun r => do number (← liftM r.getStr?)
  match op with
  | "rule.propose" => return some (.propose (← ident i "rule") (← text) (← reason))
  | "rule.amend" => return some (.amend (← nat i "proposal") (← text))
  | "rule.agree" => return some (.agree (← nat i "proposal") (← text))
  | "flag.version" => return some .make
  | "flag.raise" => return some (.raise (← runs))
  | "flag.close" => return some (.close (← nat i "flag") (← orElse i "problem" none fun j k => some <$> nat j k)
      (← sponsor) (← reason))
  | "flag.accept" => return some (.accept (← nat i "flag") (← nat i "version") (← sponsor))
  | "flag.hold" => return some (.setHold (← truth i "on"))
  | "flag.other" => return some (.setOther (← truth i "on"))
  | "flag.release" => return some (.release (← nat i "version") (← runs))
  | _ => return none

/-! ## Who is in charge of an organization -/

def roleNames : List (String × Members.Role) :=
  [("out", .out), ("member", .member), ("manage", .manage), ("owner", .owner)]

def membersJson (w : World) : Json :=
  let s := w.members
  .mkObj [("deleted", s.deleted), ("members", toJson <| s.ids.reverse.filterMap fun t =>
    (roleNames.find? (·.2 = s.role t)).bind fun (name, r) =>
      if r = .out then none
      else some (Json.mkObj [("id", nameOf w t), ("person", s.isPerson t), ("role", name)]))]

def membersRefusal : Members.Refusal → String
  | .gone => "gone" | .notAllowed => "not_allowed"
  | .takesFromPerson => "takes_from_person" | .lastOwner => "last_owner"

/-- `by` is `person`, `program` or `provider`. A program without a member of its
own, such as a token, acts as the person it belongs to. -/
def membersCmd (op actor : String) (i : Json) : M (Option (Members.By × Members.Cmd)) := do
  let by_ : M Members.By := do
    match ← str i "by" with
    | "person" => return .person (← number actor)
    | "program" => return .program (← number actor)
    | "provider" => return .provider
    | b => throw s!"unknown kind of actor {b}"
  match op with
  | "org.set" =>
    let some role := roleNames.lookup (← str i "role") | throw "unknown role"
    return some (← by_, .set (← ident i "member") role)
  | "org.delete" => return some (← by_, .delete)
  | _ => return none

/-! ## One line in, one line out -/

def answerLine (j : Json) : M Json := do
  let op ← str j "op"
  let i := (j.getObjVal? "input").toOption.getD (.mkObj [])
  if op = "reset" then
    set ({ merge := { retries := ← orElse i "retries" 0 nat } } : World)
    return okWith .null
  if op = "ticket.list" then
    let now ← nat j "now"
    modify fun w => { w with tickets := Tickets.tick w.tickets now }
    return okWith (ticketsJson (← get))
  if let some c ← ticketCmd op i then
    let now ← nat j "now"
    let actor ← str j "actor"
    let (s, r) := Tickets.step (← get).tickets now actor c
    modify fun w => { w with tickets := s }
    let w ← get
    return match r with
      | none => okWith (ticketsJson w)
      | some r => refusedWith (refusalName r) (ticketsJson w)
  if let some c ← mergeCmd op i then
    match Merge.step (← get).merge c with
    | .ok s =>
      modify fun w => { w with merge := s }
      return okWith (mergeJson (← get))
    | .error r => return refusedWith (mergeRefusal r) (mergeJson (← get))
  if let some c ← oversightCmd op i then
    let id ← number (← str j "actor")
    let (actor, level) ← who i
    match Oversight.step (← get).oversight ⟨id, actor, level⟩ c with
    | .ok s =>
      modify fun w => { w with oversight := s }
      return okWith (oversightJson (← get))
    | .error r => return refusedWith (oversightRefusal r) (oversightJson (← get))
  if op = "org.found" then
    -- Everyone who is not a person is named once, at the start.
    let founder ← ident i "founder"
    let agents ← orElse i "agents" [] fun j k => do
      let xs ← liftM (← field j k).getArr?
      xs.toList.mapM fun x => do number (← liftM x.getStr?)
    if agents.contains founder then throw "the founder is a person"
    modify fun w => { w with members := Members.founded (fun t => !agents.contains t) founder }
    return okWith (membersJson (← get))
  if op.startsWith "org." then
    if let some (b, c) ← membersCmd op (← str j "actor") i then
      match Members.step (← get).members b c with
      | .ok s =>
        modify fun w => { w with members := s }
        return okWith (membersJson (← get))
      | .error r => return refusedWith (membersRefusal r) (membersJson (← get))
  match op with
  | "life.move" =>
    match Life.allowed (← str i "table") (← str i "from") (← str i "to") with
    | some b => return answer b
    | none => throw "unknown table or state"
  | "life.tables" =>
    return answer <| toJson <| Life.all.map fun t => Json.mkObj [("name", t.name),
      ("start", toJson (t.start.map fun i => t.states.getD i "")),
      ("moves", toJson <| t.moves.flatMap fun (a, bs) =>
        bs.map fun b => [t.states.getD a "", t.states.getD b ""])]
  | "evidence.headline" => return answer (← headline i)
  | "access.allowed" => return answer (← access i)
  | _ => throw s!"unknown op {op}"

partial def serve (input output : IO.FS.Stream) (w : World) : IO Unit := do
  let line ← input.getLine
  if line.isEmpty then return
  if line.trimAscii.isEmpty then serve input output w
  else
    let (reply, w) := match (Json.parse line).bind fun j => (answerLine j).run w with
      | .ok (reply, w) => (reply, w)
      -- A line that is not understood changes nothing.
      | .error e => (.mkObj [("error", e)], w)
    output.putStrLn reply.compress
    output.flush
    serve input output w

def main : IO Unit := do serve (← IO.getStdin) (← IO.getStdout) {}
