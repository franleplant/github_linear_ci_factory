/-!
# Lifecycles (LIFE-1 to LIFE-10)

The tables of section 7.16 as data. A move that is not listed is refused.
Who may make a move, and under what condition, is not in these tables.

What is checked about each table: every state can be reached, a final state
has no way out, and from every other state some final state can be reached, so
nothing is stranded.
-/
namespace Plumbline.Life

structure Table where
  name : String
  /-- State names. A state is its position in this list. -/
  states : List String
  start : List Nat
  final : List Nat
  moves : List (Nat × List Nat)
  deriving Repr

def Table.next (t : Table) (a : Nat) : List Nat := (t.moves.filter (·.1 = a)).flatMap (·.2)
def Table.allows (t : Table) (a b : Nat) : Bool := (t.next a).contains b

/-- Everything that can be reached from `seen` in `n` rounds. -/
def Table.reach (t : Table) : Nat → List Nat → List Nat
  | 0, seen => seen
  | n + 1, seen => t.reach n (seen ++ ((seen.flatMap t.next).filter (!seen.contains ·)).eraseDups)

def Table.ids (t : Table) : List Nat := List.range t.states.length

/-- `rest` are states where it is fine to stay, though they can be left. -/
def Table.sound (t : Table) (rest : List Nat := []) : Bool :=
  let n := t.states.length
  t.ids.all (fun a => (t.reach n t.start).contains a) &&
  t.final.all (fun a => (t.next a).isEmpty) &&
  t.ids.all (fun a => (t.reach n [a]).any fun b => t.final.contains b || rest.contains b)

/-- LIFE-1 -/
def pullRequest : Table where
  name := "pull_request"
  states := ["draft", "open", "queued", "merged", "closed"]
  start := [0, 1]
  final := [3]
  moves := [(0, [1, 4]), (1, [0, 2, 3, 4]), (2, [1, 3, 4]), (4, [0, 1])]

/-- LIFE-2 -/
def queueEntry : Table where
  name := "queue_entry"
  states := ["waiting", "testing", "passed", "merged", "removed"]
  start := [0]
  final := [3, 4]
  moves := [(0, [1, 4]), (1, [0, 2, 4]), (2, [0, 3, 4])]

/-- LIFE-3. Finished tickets can be reopened, so no state is final. -/
def ticket : Table where
  name := "ticket"
  states := ["triage", "backlog", "not_started", "in_progress", "in_review", "done", "cancelled", "duplicate"]
  start := [0, 1, 2]
  final := []
  moves := [(0, [1, 2, 4, 5, 6, 7]), (1, [2, 4, 5, 6, 7]), (2, [1, 3, 4, 5, 6, 7]),
    (3, [2, 3, 4, 5, 6, 7]), (4, [2, 3, 5, 6, 7]), (5, [2]), (6, [2]), (7, [2])]

/-- LIFE-4 -/
def run : Table where
  name := "run"
  states := ["queued", "running", "waiting", "paused", "cancelling", "succeeded", "failed", "cancelled"]
  start := [0]
  final := [5, 6, 7]
  moves := [(0, [1, 3, 4, 7]), (1, [2, 3, 4, 5, 6]), (2, [1, 3, 4]), (3, [0, 4, 7]), (4, [3, 7])]

/-- LIFE-5. A failed step can be retried, and an unknown one can stay unknown
when its run was cancelled. -/
def runStep : Table where
  name := "step"
  states := ["pending", "running", "waiting", "succeeded", "failed", "unknown", "skipped", "cancelled"]
  start := [0]
  final := [3, 6, 7]
  moves := [(0, [1, 6, 7]), (1, [0, 2, 3, 4, 5, 7]), (2, [1, 7]), (4, [0]), (5, [0, 3, 4])]

/-- LIFE-6 -/
def decision : Table where
  name := "decision"
  states := ["open", "answered", "expired", "withdrawn"]
  start := [0]
  final := [1, 2, 3]
  moves := [(0, [1, 2, 3])]

/-- LIFE-7. A live deployment stays live until something replaces it. -/
def deployment : Table where
  name := "deployment"
  states := ["waiting", "awaiting_approval", "in_progress", "paused", "live", "rolling_back",
    "rolled_back", "failed", "replaced", "rejected", "withdrawn"]
  start := [0]
  final := [6, 7, 9, 10]
  moves := [(0, [1, 2, 10]), (1, [2, 9, 0, 10]), (2, [3, 4, 5, 7]), (3, [2, 5, 7]), (4, [5, 8]),
    (5, [6, 7]), (8, [4])]

/-- LIFE-8. Paused stays paused while one of several causes remains. -/
def agent : Table where
  name := "agent"
  states := ["waiting", "active", "paused", "retired"]
  start := [0, 1]
  final := [3]
  moves := [(0, [1, 3]), (1, [2, 3]), (2, [1, 2, 3])]

/-- LIFE-9 -/
def rule : Table where
  name := "rule"
  states := ["proposed", "in_force", "declined", "dropped", "replaced", "ended", "carried_out"]
  start := [0, 1]
  final := [2, 3, 4, 5, 6]
  moves := [(0, [1, 2, 3, 6]), (1, [4, 5])]

/-- LIFE-10. A person can change the outcome at any time, so no state is final. -/
def flag : Table where
  name := "flag"
  states := ["open", "harmless", "problem", "repaired"]
  start := [0]
  final := []
  moves := [(0, [1, 2]), (1, [2]), (2, [1, 3]), (3, [2, 3])]

def all : List Table :=
  [pullRequest, queueEntry, ticket, run, runStep, decision, deployment, agent, rule, flag]

theorem pullRequest_sound : pullRequest.sound = true := by decide
theorem queueEntry_sound : queueEntry.sound = true := by decide
theorem ticket_sound : ticket.sound (rest := [5, 6, 7]) = true := by decide
theorem run_sound : run.sound = true := by decide
theorem runStep_sound : runStep.sound (rest := [4, 5]) = true := by decide
theorem decision_sound : decision.sound = true := by decide
theorem deployment_sound : deployment.sound (rest := [4, 8]) = true := by decide

theorem agent_sound : agent.sound = true := by decide
theorem rule_sound : rule.sound = true := by decide
theorem flag_sound : flag.sound (rest := [1, 3]) = true := by decide

/-- Check a move by the names of the states. -/
def allowed (table a b : String) : Option Bool := do
  let t ← all.find? (·.name = table)
  let i ← t.states.idxOf? a
  let j ← t.states.idxOf? b
  return t.allows i j

end Plumbline.Life
