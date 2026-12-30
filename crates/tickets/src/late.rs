//! Telling whoever leads a goal that its day will not hold (PLAN-9), once and while there is time to do
//! something: leave something out, put it first, answer what it waits for, or move the day.
//!
//! Each day it is worked out anew whether a project that aims for a day can still be done by then if the
//! coming weeks go like the good ones. When it no longer can, that is an event, and `crates/app` tells
//! whoever leads it. The rule for saying it again is `rules::plan::says_late`.

use crate::dates;
use crate::model::*;
use crate::operation;
use crate::projects::{self, Project, ProjectState, place};
use crate::slip::{self, Lateness};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// Looks once a day whether a project can still be in time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LookIfLate")]
pub struct Watched {
    pub project: String,
    /// The bell that counts. One that rings for another time has nothing to do.
    pub next: u64,
    pub told: Option<ToldLate>,
}
/// That someone was told, or knew, that a project cannot be done by its target any more.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ToldLate {
    /// The target that will be missed, `YYYY-MM-DD`.
    pub target: String,
    /// Whoever was told.
    pub to: String,
    pub at: u64,
    /// By how many days at the least it was going to be late then.
    pub days: u64,
    /// It could be in time again afterwards.
    pub eased: bool,
    /// Who said that the target stays all the same, and when.
    pub known_by: Option<Author>,
    pub known_at: Option<u64>,
}
impl Record for Watched {
    const TABLE: &'static str = "project_late";
    type Key = String;
    fn key(&self) -> String {
        self.project.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.project)
    }
}
crate::events! {
    IsLate "project.late" "A project cannot be done by its target any more, even if the coming weeks go well." { project: String, target: String }
    InTime "project.in_time" "A project that was going to be late can be done by its target again." { project: String }
    TargetKept "project.target_kept" "Someone said that a project keeps its target, though it will be late." { project: String }
}

/// Begins to look, if nobody does yet. Called whenever something happens to a project or its tickets, so
/// that those from before this was looked at are found too.
pub(crate) fn watch(tx: &mut Tx, project: &str) -> Result<(), Fault> {
    tx.as_system("it only sets a bell", |tx| {
        let old = tx.get::<Watched>(&project.to_owned())?;
        if old.as_ref().is_some_and(|w| w.next > tx.now()) {
            return Ok(());
        }
        match tx.get::<Project>(&project.to_owned())? {
            Some(p) if p.target.is_some() && !p.state.over() => tomorrow(tx, project, old.and_then(|w| w.told)),
            _ => Ok(()),
        }
    })
}
fn tomorrow(tx: &mut Tx, project: &str, told: Option<ToldLate>) -> Result<(), Fault> {
    let next = dates::start(dates::of(tx.now()) + 1);
    let w = Watched { project: project.to_owned(), next, told };
    tx.put(&w)?;
    tx.at("tickets.late", &w.scope(), json!({ "project": project, "at": next }), next).map(drop)
}

/// The person who hears of it: whoever leads the project, or created it if nobody does. Where that is an
/// agent, the person who answers for it.
pub fn hears(v: &View, p: &Project) -> Result<Option<String>, Fault> {
    v.as_system("only names who is told", |v| {
        for id in p.lead.iter().chain([&p.created_by.member]) {
            let Some(m) = v.get::<Member>(id)? else { continue };
            if m.is_active_person() {
                return Ok(Some(m.id));
            }
            if let Some(Subject::Member(s)) = m.sponsor
                && v.get::<Member>(&s)?.is_some_and(|s| s.is_active_person())
            {
                return Ok(Some(s));
            }
        }
        Ok(None)
    })
}

/// By how much it will miss its target, from those of its tickets that `can` be counted.
fn lateness(v: &View, p: &Project, can: impl Fn(&Ticket) -> Result<bool, Fault>) -> Result<Option<Lateness>, Fault> {
    let mut all = Vec::new();
    for t in v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
        if can(&t)? {
            all.push(t);
        }
    }
    let forecast = projects::outlook(v, p, &all, &mut BTreeSet::from([p.id.clone()]))?.0;
    slip::late(v, p, &all, forecast.as_ref())
}

/// Rings once a day for each project that aims for a day.
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["project"].as_str().unwrap_or_default().to_owned();
    let Some(w) = tx.get::<Watched>(&id)?.filter(|w| Some(w.next) == payload["at"].as_u64()) else { return Ok(()) };
    let p = tx.get::<Project>(&id)?.filter(|p| !p.state.over());
    let Some((p, target)) = p.and_then(|p| p.target.clone().map(|t| (p, t))) else {
        // It is looked at again once it aims for a day.
        return tx.remove(&w);
    };
    // One that rests is late because someone decided that.
    let to = if p.state == ProjectState::Paused { None } else { hears(tx, &p)? };
    let Some(to) = to else { return tomorrow(tx, &id, w.told) };
    // Another day, or another person, begins anew.
    let mut told = w.told.filter(|t| t.target == target && t.to == to);
    let who = Actor::member(&to, "system");
    // They hear what they could see for themselves.
    let days = lateness(tx, &p, |t| Ok(tx.level_for(&who, &t.scope())? >= Level::Read))?.map_or(0, |l| l.at_least);
    if rules::plan::says_late(told.as_ref().map(|t| t.days), days) {
        let at = tx.now();
        told = Some(ToldLate { target: target.clone(), to, at, days, eased: false, known_by: None, known_at: None });
        tx.emit(&p.scope(), &p.subject(), &IsLate { project: id.clone(), target })?;
    } else if let Some(t) = told.as_mut().filter(|t| t.eased != (days == 0)) {
        t.eased = days == 0;
        if t.eased {
            tx.emit(&p.scope(), &p.subject(), &InTime { project: id.clone() })?;
        }
    }
    tomorrow(tx, &id, told)
}

/// What still needs whoever was told: by how much it will be late, as far as the reader can see, and since
/// when they know.
pub struct NeedsThem {
    pub late: Lateness,
    pub target: String,
    pub since: u64,
}
pub fn needs(v: &View, p: &Project, me: &str) -> Result<Option<NeedsThem>, Fault> {
    let told = v.get::<Watched>(&p.id)?.and_then(|w| w.told);
    let told = told.filter(|t| t.to == me && t.known_at.is_none() && Some(&t.target) == p.target.as_ref());
    let Some(t) = told.filter(|_| !p.state.over() && p.state != ProjectState::Paused) else { return Ok(None) };
    let late = lateness(v, p, |_| Ok(true))?.filter(|l| l.at_least > 0);
    Ok(late.map(|late| NeedsThem { late, target: t.target, since: t.at }))
}
/// Someone knows that it will be late, and said that its target stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeptTarget {
    pub by: Author,
    pub at: u64,
}
pub(crate) fn kept(v: &View, p: &Project) -> Result<Option<KeptTarget>, Fault> {
    let told = v.get::<Watched>(&p.id)?.and_then(|w| w.told).filter(|t| Some(&t.target) == p.target.as_ref());
    Ok(told.and_then(|t| Some(KeptTarget { by: t.known_by?, at: t.known_at? })))
}

operation!(Keep: WhichLate => KeptTarget, "projects.keep_target", "Keep the target", "Says that a project keeps its target although it will be late, so that it no longer needs whoever leads it. Everyone still sees that it is late. It comes back only if the project gets much later or its target changes. Only a person can do it.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichLate {
    pub project: String,
}
impl Command for Keep {
    fn run(tx: &mut Tx, i: WhichLate) -> Result<KeptTarget, Fault> {
        let p = tx.get::<Project>(&i.project)?.ok_or_else(|| Fault::not_found("such project"))?;
        tx.require(&p.scope(), Level::Write)?;
        let me = tx.actor().member.clone();
        if !tx.get::<Member>(&me)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can say that a target stays. Ask whoever leads the project.",
            ));
        }
        let late = lateness(tx, &p, |_| Ok(true))?.filter(|l| l.at_least > 0);
        let (Some(target), Some(late), false) = (p.target.clone(), late, p.state.over()) else {
            return Err(Fault::conflict("This project can still be done by its target, so there is nothing to say."));
        };
        let (by, at) = (tx.actor().author(), tx.now());
        let old = tx.get::<Watched>(&p.id)?;
        let to = hears(tx, &p)?.unwrap_or(me);
        // What was told before counts on, so that it does not come back sooner because of this.
        let days = old.as_ref().and_then(|w| w.told.as_ref()).filter(|t| t.target == target && t.to == to);
        let days = days.map_or(0, |t| t.days).max(late.at_least);
        let told = ToldLate { target, to, at, days, eased: false, known_by: Some(by.clone()), known_at: Some(at) };
        match old.filter(|w| w.next > at) {
            Some(w) => tx.put(&Watched { told: Some(told), ..w })?,
            None => tomorrow(tx, &p.id, Some(told))?,
        }
        tx.emit(&p.scope(), &p.subject(), &TargetKept { project: p.id.clone() })?;
        Ok(KeptTarget { by, at })
    }
}
