/-!
# Who is in charge of an organization (ACC-12, ACC-13)

An organization always has an owner who is a person, and an agent cannot take
manage access away from a person. Teams, repositories and guests are left out:
`manage` stands for being an administrator.
-/
namespace Plumbline.Members

inductive Role where
  | out | member | manage | owner
  deriving DecidableEq, Repr

def Role.rank : Role → Nat
  | .out => 0 | .member => 1 | .manage => 2 | .owner => 3

inductive By where
  /-- A person with their own sign-in. -/
  | person (id : Nat)
  /-- An agent, or a token or client acting for a person (ACC-11). -/
  | program (id : Nat)
  /-- An identity provider keeping members in step (ACC-1). -/
  | provider
  deriving DecidableEq, Repr

structure State where
  /-- Everyone who was ever given a role. -/
  ids : List Nat
  isPerson : Nat → Bool
  role : Nat → Role
  deleted : Bool := false

inductive Cmd where
  /-- Invite, promote, demote, hand over, remove or leave. -/
  | set (member : Nat) (role : Role)
  | delete
  deriving DecidableEq, Repr

inductive Refusal where
  | gone | notAllowed | takesFromPerson | lastOwner
  deriving DecidableEq, Repr

def owned (s : State) : Bool := s.ids.any fun t => s.isPerson t && s.role t = .owner

/-- Whether `by_` has the standing to give `t` the role `r`. Everyone may step
down. Nobody gives what they do not have (ACC-12), and only owners change owners. -/
def mayGive (s : State) (by_ : By) (t : Nat) (r : Role) : Bool :=
  match by_ with
  | .provider => true
  | .person w | .program w =>
    (w = t && r.rank ≤ (s.role t).rank) ||
      (2 ≤ (s.role w).rank && r.rank ≤ (s.role w).rank && (s.role t).rank ≤ (s.role w).rank)

/-- An agent taking manage access from a person other than the one it acts for. -/
def takes (s : State) (by_ : By) (t : Nat) (r : Role) : Bool :=
  match by_ with
  | .program w => w ≠ t && s.isPerson t && 2 ≤ (s.role t).rank && r.rank < 2
  | _ => false

def give (s : State) (t : Nat) (r : Role) : State :=
  { s with ids := if s.ids.contains t then s.ids else t :: s.ids, role := fun u => if u = t then r else s.role u }

def step (s : State) (by_ : By) : Cmd → Except Refusal State
  | .set t r =>
    if s.deleted then .error .gone
    else if !mayGive s by_ t r then .error .notAllowed
    else if takes s by_ t r then .error .takesFromPerson
    else if !owned (give s t r) then .error .lastOwner
    else .ok (give s t r)
  | .delete =>
    if s.deleted then .error .gone
    else match by_ with
      | .person w => if s.role w = .owner then .ok { s with deleted := true } else .error .notAllowed
      | _ => .error .notAllowed

/-- A person founds an organization and owns it. -/
def founded (isPerson : Nat → Bool) (founder : Nat) : State :=
  { ids := [founder], isPerson, role := fun t => if t = founder then .owner else .out }

inductive Reachable : State → Prop where
  | init {isPerson founder} : isPerson founder = true → Reachable (founded isPerson founder)
  | step {s s'} (by_ : By) (c : Cmd) : Reachable s → step s by_ c = .ok s' → Reachable s'

/-- ACC-13: whatever members, agents and an identity provider do, an owner who is
a person remains. -/
theorem always_owned {s : State} (h : Reachable s) :
    ∃ t, s.isPerson t = true ∧ s.role t = .owner := by
  have : owned s = true := by
    induction h with
    | init hp => simp [owned, founded, hp]
    | step by_ c _ hs ih =>
      cases c <;> simp only [step] at hs <;> repeat' split at hs
      all_goals first
        | (cases hs; done)
        | (cases hs; exact ih)
        | (cases hs; simp_all; done)
  obtain ⟨t, _, ht⟩ := List.any_eq_true.1 this
  simp only [Bool.and_eq_true, decide_eq_true_eq] at ht
  exact ⟨t, ht⟩

/-- ACC-13: nothing an agent does takes manage access from another person. -/
theorem agent_takes_nothing {s s' : State} {w t : Nat} {c : Cmd} (hs : step s (.program w) c = .ok s')
    (hp : s.isPerson t = true) (hw : w ≠ t) (hm : 2 ≤ (s.role t).rank) : 2 ≤ (s'.role t).rank := by
  cases c <;> simp only [step] at hs <;> repeat' split at hs
  all_goals first
    | (cases hs; done)
    | skip
  rename_i u r _ _ ht _
  cases hs
  simp only [give]
  split
  · rename_i he
    subst he
    simp [takes, hp, hm, hw] at ht
    omega
  · exact hm

/-- ACC-12: nobody ends up above whoever gave them their role. -/
theorem gives_no_more {s s' : State} {w t : Nat} {r : Role}
    (hs : step s (.program w) (.set t r) = .ok s') (hw : w ≠ t) : r.rank ≤ (s.role w).rank := by
  simp only [step] at hs
  repeat (split at hs; · cases hs)
  rename_i hg _ _
  simp_all [mayGive]

/-! ## Examples -/

def run (cs : List (By × Cmd)) : Except Refusal State :=
  cs.foldlM (fun s (b, c) => step s b c) (founded (· < 10) 1)

def refused : Except Refusal State → Option Refusal
  | .ok _ => none
  | .error r => some r

-- People are numbered below 10 and agents from 10.
def staffed : List (By × Cmd) :=
  [(.person 1, .set 2 .manage), (.person 1, .set 10 .manage), (.person 1, .set 11 .owner), (.person 1, .set 3 .member)]
#guard refused (run staffed) = none
#guard refused (run (staffed ++ [(.program 10, .set 3 .out)])) = none
#guard refused (run (staffed ++ [(.program 11, .set 2 .out)])) = some .takesFromPerson
#guard refused (run (staffed ++ [(.program 10, .set 3 .owner)])) = some .notAllowed
-- An owner that is an agent does not count.
#guard refused (run (staffed ++ [(.person 1, .set 1 .out)])) = some .lastOwner
#guard refused (run (staffed ++ [(.provider, .set 1 .out)])) = some .lastOwner
#guard refused (run (staffed ++ [(.program 11, .set 1 .manage)])) = some .lastOwner
#guard refused (run (staffed ++ [(.person 1, .set 2 .owner), (.person 1, .set 1 .out)])) = none
#guard refused (run (staffed ++ [(.person 1, .delete)])) = none
#guard refused (run (staffed ++ [(.program 11, .delete)])) = some .notAllowed

end Plumbline.Members
