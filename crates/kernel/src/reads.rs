//! What a run read, so that what it writes cannot be read by people who could not (FAC-13, FAC-27).
//!
//! The kernel notes the place of every record that a run is shown. When the run then saves something
//! elsewhere, everyone who can read that has to be able to read all of those places too. Areas do
//! nothing for this, except to say with [`Tx::has_read`] what they gave a run from elsewhere, such
//! as the event that started it.

use crate::access::{self, Actor, Grant, LetIn, Member, Scope, Subject};
use crate::key::encode;
use crate::op::{Fault, RefusalCode};
use crate::record::Record;
use crate::tx::{State, Tx, View};
use rules::access::{self as rule, Level};
use rules::reads::{self, Putting};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Someone who manages a place lets one workflow publish what it learns there to another place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Publishing {
    pub from: Scope,
    pub workflow: String,
    pub to: Scope,
    pub by: crate::Author,
    pub at: u64,
}
impl Record for Publishing {
    const TABLE: &'static str = "publishing";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.from.0.clone(), self.workflow.clone(), self.to.0.clone())
    }
    fn scope(&self) -> Scope {
        self.from.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![crate::record::index("workflow", (&self.workflow,))]
    }
}

fn place_read(run: &str, scope: &Scope) -> Vec<u8> {
    encode(&("run read", run, &scope.0))
}
fn workflow_of(run: &str) -> Vec<u8> {
    encode(&("workflow of run", run))
}
pub(crate) fn is_known(state: &State, run: &str, scope: &Scope) -> Result<bool, Fault> {
    Ok(state.get_raw(&place_read(run, scope))?.is_some())
}
fn all(state: &State, run: &str) -> Result<BTreeSet<Scope>, Fault> {
    let found = state.scan_raw(&encode(&("run read", run)), None, usize::MAX)?;
    Ok(found.into_iter().map(|(_, v)| serde_json::from_slice(&v)).collect::<Result<_, _>>()?)
}

/// Whether everyone who can read `to` can read `from`.
fn covers(state: &State, from: &Scope, to: &Scope) -> Result<bool, Fault> {
    Ok(unseen_by(state, from, to)?.is_none())
}
/// Someone who can read `to` and not `from`: `None` if there is nobody, and `Some(None)` if those are
/// not anyone in particular.
pub(crate) fn unseen_by(state: &State, from: &Scope, to: &Scope) -> Result<Option<Option<Subject>>, Fault> {
    let (seen_from, seen_to) = (access::visibility_of(state, from)?, access::visibility_of(state, to)?);
    if let Some(known) = reads::covers(seen_from, seen_to) {
        return Ok((!known).then_some(None));
    }
    let mut ask = BTreeSet::new();
    if let Some(own) = to.0.strip_prefix("member:") {
        ask.insert(own.to_owned());
    }
    for g in state.list::<Grant>(&(&to.0,))? {
        match g.subject {
            Subject::Member(m) => drop(ask.insert(m)),
            Subject::Team(t) => ask.extend(access::everyone_in(state, &t)?),
        }
    }
    ask.extend(state.list::<LetIn>(&(&to.0,))?.into_iter().map(|l| l.member));
    if seen_to != rule::Visibility::Sealed {
        for role in [rule::Role::Owner, rule::Role::Admin] {
            let all = state.by::<Member>("role", &(u64::from(u8::MAX - rule::rank(role)),), None, usize::MAX)?;
            ask.extend(all.items.into_iter().map(|m| m.id));
        }
    }
    for id in ask {
        let who = Actor::member(&id, "system");
        if access::decide(state, &who, to)?.standing.level >= Level::Read
            && access::decide(state, &who, from)?.standing.level < Level::Read
        {
            return Ok(Some(Some(Subject::Member(id))));
        }
    }
    Ok(None)
}

impl View<'_> {
    /// Notes that the run asking is shown something from a place. Nothing is noted about what anyone
    /// can read, because telling that to anyone harms nobody. The kernel does this for every record
    /// it shows. Areas do it for what they keep elsewhere than where it came from.
    pub fn note_read(&self, scope: &Scope) -> Result<(), Fault> {
        let Some(run) = &self.actor().run else { return Ok(()) };
        if self.newly_read.borrow().contains(scope)
            || is_known(self.state, run, scope)?
            || access::visibility_of(self.state, scope)? == rule::Visibility::Public
        {
            return Ok(());
        }
        self.newly_read.borrow_mut().insert(scope.clone());
        Ok(())
    }
    /// The places that a run read, apart from public ones. For deciding: filter what you show.
    pub fn read_by_run(&self, run: &str) -> Result<BTreeSet<Scope>, Fault> {
        let mut found = all(self.state, run)?;
        if self.actor().run.as_deref() == Some(run) {
            found.extend(self.newly_read.borrow().iter().cloned());
        }
        Ok(found)
    }
    /// Whether the actor can read everything that a run read, and so also its record (FAC-13).
    pub fn may_know_run(&self, run: &str) -> Result<bool, Fault> {
        for scope in self.read_by_run(run)? {
            if self.level(&scope)? < Level::Read {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Whether everyone who can read `to` can read all of `from` (FAC-18, FAC-27).
    pub fn all_readers_can_read(&self, to: &Scope, from: &BTreeSet<Scope>) -> Result<bool, Fault> {
        for scope in from {
            if scope != to && !covers(self.state, scope, to)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    /// Refuses to put what the run asking says where people could read it who cannot read
    /// everything the run read (FAC-27). The kernel asks this about everything a run saves. Areas ask
    /// it, with no place, before they pass something on to an outside service.
    pub fn may_tell(&self, to: Option<&Scope>) -> Result<(), Fault> {
        self.may_pass_on(self.actor(), to, true)
    }
    /// The same for something that is carried out for a run after it asked: to an outside service that
    /// `to` stands for here. `inside` says that only those who can read `to` can read what is there.
    /// Without that, nobody knows who can, so only what came from there itself can go back.
    pub fn may_send(&self, actor: &Actor, to: &Scope, inside: bool) -> Result<(), Fault> {
        self.may_pass_on(actor, Some(to), inside)
    }
    fn may_pass_on(&self, actor: &Actor, to: Option<&Scope>, inside: bool) -> Result<(), Fault> {
        let Some(run) = &actor.run else { return Ok(()) };
        let read = self.read_by_run(run)?;
        if read.is_empty() {
            return Ok(());
        }
        let workflow: Option<String> =
            self.state.get_raw(&workflow_of(run))?.map(|b| serde_json::from_slice(&b)).transpose()?;
        let outside = Scope("outside".into());
        for from in read {
            let allowed = match &workflow {
                Some(w) => {
                    let to = to.unwrap_or(&outside);
                    self.state.get::<Publishing>(&(from.0.clone(), w.clone(), to.0.clone()))?.is_some()
                }
                None => false,
            };
            let approved = match &actor.approved_by {
                Some(p) => {
                    let who = Actor::member(p, "system");
                    self.state.get::<Member>(p)?.is_some_and(|m| m.is_active_person())
                        && access::decide(self.state, &who, &from)?.standing.level >= Level::Read
                }
                None => false,
            };
            let put = Putting {
                same_place: to == Some(&from),
                covered: false,
                workflow_allowed: allowed,
                approved_by_a_reader: approved,
            };
            if reads::may_put(put) {
                continue;
            }
            let covered = match to {
                Some(to) if inside => covers(self.state, &from, to)?,
                _ => false,
            };
            if !reads::may_put(Putting { covered, ..put }) {
                return Err(self.would_leak(actor, &from, to.filter(|_| inside))?);
            }
        }
        Ok(())
    }
    /// Names the source only to those who can see it.
    fn would_leak(&self, actor: &Actor, from: &Scope, to: Option<&Scope>) -> Result<Fault, Fault> {
        let to_name = to.map_or(Ok("an outside service".into()), |s| self.place_name(s))?;
        let details = serde_json::json!({ "leaks": true, "to": to });
        if self.level_for(actor, from)? < Level::Read {
            let why = format!("This run read something that not everyone who can read {to_name} may see.");
            return Ok(Fault::refuse(RefusalCode::Forbidden, why).with(details));
        }
        let from_name = self.place_name(from)?;
        let why = match to {
            Some(_) => format!(
                "This run read something in {from_name}, and not everyone who can read {to_name} can read that. Put it where only they can read it, or ask a person who can read {from_name} to approve it. Someone who manages {from_name} can also allow this workflow to publish there."
            ),
            None => format!(
                "This run read something in {from_name}, which is not public, so it cannot tell an outside service. Ask a person who can read {from_name} to approve it. Someone who manages {from_name} can also allow this workflow to."
            ),
        };
        let mut details = details;
        details["from"] = serde_json::json!(from);
        Ok(Fault::refuse(RefusalCode::Forbidden, why).with(details))
    }
}

impl Tx<'_> {
    /// Says which workflow a run is of, so that what was allowed to that workflow holds for it.
    pub fn begin_run(&mut self, run: &str, workflow: &str) -> Result<(), Fault> {
        self.state.put_raw(workflow_of(run), Some(serde_json::to_vec(workflow)?));
        Ok(())
    }
    /// Notes that a run was given something from a place, where the kernel does not see it read.
    pub fn has_read(&mut self, run: &str, scope: &Scope) -> Result<(), Fault> {
        if access::visibility_of(self.state, scope)? != rule::Visibility::Public {
            self.state.put_raw(place_read(run, scope), Some(serde_json::to_vec(scope)?));
        }
        Ok(())
    }
    /// One run was given what another found out: whatever that read, this has read too.
    pub fn has_read_all(&mut self, run: &str, other: &str) -> Result<(), Fault> {
        for scope in self.read_by_run(other)? {
            self.has_read(run, &scope)?;
        }
        Ok(())
    }
}
