/-!
# Conversations and records (G12, G13, CHAT-15, CHAT-16, ACC-8)

Both are lists that only grow. Removing a message leaves its place, so the
order never changes and readers can catch up from a position. Lost replies and
crashes are covered by `tla/Messages.tla`.
-/
namespace Plumbline.Log

/-! ## Conversations -/

structure Message where
  /-- Chosen by the sender, the same when sending again. -/
  key : String
  author : Nat
  text : String
  /-- Earlier texts are kept in the record of changes. -/
  removed : Bool := false
  deriving DecidableEq, Repr

abbrev Conversation := List Message

inductive Cmd where
  | send (key : String) (author : Nat) (text : String)
  | edit (position : Nat) (text : String)
  | remove (position : Nat)
  deriving DecidableEq, Repr

def step (c : Conversation) : Cmd → Conversation
  | .send key author text =>
    if c.any fun m => m.key = key && m.author = author then c else c ++ [{ key, author, text }]
  | .edit i text => c.modify i fun m => if m.removed then m else { m with text }
  | .remove i => c.modify i fun m => { m with text := "", removed := true }

/-- What does not change about a message. -/
def ident (m : Message) : String × Nat := (m.key, m.author)

/-- G12: the order of messages is fixed. A later conversation starts with the
same messages in the same places. -/
theorem order_fixed (c : Conversation) (cmd : Cmd) :
    c.map ident <+: (step c cmd).map ident := by
  have hmod : ∀ (i : Nat) (f : Message → Message), (∀ m, ident (f m) = ident m) →
      (c.modify i f).map ident = c.map ident := by
    intro i f hf
    apply List.ext_getElem?
    intro j
    simp only [List.getElem?_map, List.getElem?_modify]
    cases c[j]? <;> simp
    split <;> simp [hf]
  cases cmd with
  | send key author text =>
    simp only [step]
    split
    · exact List.prefix_refl _
    · simp
  | edit i text =>
    simp only [step]
    rw [hmod i _ (by intro m; split <;> rfl)]
    exact List.prefix_refl _
  | remove i =>
    simp only [step]
    rw [hmod i _ (by intro m; rfl)]
    exact List.prefix_refl _

/-- CHAT-16: sending again with the same key adds nothing. -/
theorem send_once (c : Conversation) (key : String) (author : Nat) (text text' : String) :
    step (step c (.send key author text)) (.send key author text') = step c (.send key author text) := by
  simp only [step]
  split
  · simp_all
  · simp

/-- G12: a message goes away only by a command that removes that message. -/
theorem kept_unless_removed (c : Conversation) (cmd : Cmd) (i : Nat) (m : Message)
    (hm : c[i]? = some m) (hr : m.removed = false) (hno : cmd ≠ .remove i) :
    ∃ m', (step c cmd)[i]? = some m' ∧ ident m' = ident m ∧ m'.removed = false := by
  have hi : i < c.length := (List.getElem?_eq_some_iff.1 hm).1
  cases cmd with
  | send key author text =>
    refine ⟨m, ?_, rfl, hr⟩
    simp only [step]
    split
    · exact hm
    · rw [List.getElem?_append_left hi]; exact hm
  | edit j text =>
    simp only [step, List.getElem?_modify, hm]
    by_cases hj : j = i <;> simp [hj, hr, ident]
  | remove j =>
    have hj : j ≠ i := fun h => hno (h ▸ rfl)
    simp only [step, List.getElem?_modify, hm]
    simp [hj, hr]

/-- CHAT-16: a reader who has the first `n` messages and asks for the rest has
exactly the conversation. -/
theorem catch_up (c : Conversation) (n : Nat) : c.take n ++ c.drop n = c := List.take_append_drop n c

/-! ## Records (G13) -/

structure Record where
  by_ : Nat
  onBehalfOf : Option Nat
  time : Nat
  route : String
  change : String
  deriving DecidableEq, Repr

/-- An object is its records and a value. The only way to change the value is
`change`, which writes the record in the same step. -/
structure Object (β : Type) where
  value : β
  records : List (Record × β)

def Object.new {β : Type} (value : β) (r : Record) : Object β := ⟨value, [(r, value)]⟩

def Object.change {β : Type} (o : Object β) (r : Record) (value : β) : Object β :=
  ⟨value, o.records ++ [(r, value)]⟩

inductive Reachable {β : Type} : Object β → Prop where
  | new (value : β) (r : Record) : Reachable (Object.new value r)
  | change {o : Object β} (r : Record) (value : β) : Reachable o → Reachable (o.change r value)

/-- G13: earlier records stay as they were. -/
theorem records_only_grow {β : Type} (o : Object β) (r : Record) (value : β) :
    o.records <+: (o.change r value).records := List.prefix_append _ _

/-- G13: the records explain the value: the last one wrote exactly it. -/
theorem value_is_recorded {β : Type} {o : Object β} (h : Reachable o) :
    ∃ r, o.records.getLast? = some (r, o.value) := by
  cases h with
  | new value r => exact ⟨r, rfl⟩
  | change r value _ => exact ⟨r, by simp [Object.change]⟩

end Plumbline.Log
