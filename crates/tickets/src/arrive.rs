//! Tickets that come from another service, with who wrote them there and when (ADM-4).
//!
//! An import says what a ticket is, and not what happened to it, so nobody is told and nothing is
//! set off: `ticket.imported` is the only event. Call all of this as the system.

pub mod plans;

use crate::flow::{Flow, StatusDef, TypeDef};
use crate::life;
use crate::links::{self, On};
use crate::model::*;
use crate::ops;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What a ticket is, in this product's words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arriving {
    /// The member who wrote it, or who stands for them.
    pub by: String,
    pub title: String,
    pub description: String,
    pub criteria: Vec<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub category: Category,
    /// What it is called there. The team gets a status of that name.
    pub status: Option<String>,
    pub priority: u8,
    pub assignee: Option<String>,
    pub labels: Vec<String>,
    pub estimate: Option<u32>,
    pub start: Option<String>,
    pub due: Option<String>,
    pub put_off: Option<u64>,
    pub project: Option<String>,
    pub milestone: Option<String>,
    pub cycle: Option<String>,
    /// Why it was closed.
    pub reason: Option<String>,
    pub closed_at: Option<u64>,
}

/// Who wrote it there and when, which stays as it is.
#[derive(Clone, Debug)]
pub struct Beginning {
    pub import: String,
    pub team: String,
    pub by: Author,
    pub at: u64,
}

/// The ticket as an import would describe it now.
pub fn now(v: &View, id: &str) -> Result<Option<Arriving>, Fault> {
    let Some(t) = v.get::<Ticket>(&id.to_owned())?.map(|t| t.at(v.now())) else { return Ok(None) };
    let status = Flow::of(v, &t.team)?.status(&t.status).ok().map(|s| s.name.clone());
    Ok(Some(Arriving {
        by: t.created_by.member,
        title: t.title,
        description: t.description,
        criteria: t.criteria.into_iter().map(|c| c.text).collect(),
        kind: t.kind,
        category: t.category,
        status,
        priority: t.priority,
        assignee: t.assignee,
        labels: t.labels,
        estimate: t.estimate,
        start: t.start,
        due: t.due,
        put_off: t.put_off,
        project: t.project,
        milestone: t.milestone,
        cycle: t.cycle,
        reason: t.reason,
        closed_at: t.closed_at,
    }))
}

fn slug(name: &str) -> String {
    let words = name.to_lowercase();
    let words = words.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty());
    let id: String = words.collect::<Vec<_>>().join("_").chars().take(36).collect();
    if id.is_empty() { "other".into() } else { id }
}
fn free(id: String, taken: impl Fn(&str) -> bool) -> String {
    let mut n = 2;
    let mut out = id.clone();
    while taken(&out) {
        out = format!("{id}_{n}");
        n += 1;
    }
    out
}
/// The team's status of this name in this category, made if there is none.
fn status(tx: &mut Tx, flow: &mut Flow, category: Category, name: Option<&String>) -> Result<String, Fault> {
    let Some(name) = name.map(|n| n.trim()).filter(|n| !n.is_empty()) else { return Ok(flow.first(category)) };
    let same = |s: &&StatusDef| s.category == category && s.name.eq_ignore_ascii_case(name);
    if let Some(s) = flow.statuses.iter().find(same) {
        return Ok(s.id.clone());
    }
    let id = free(slug(name), |id| flow.statuses.iter().any(|s| s.id == id));
    let new = StatusDef { id: id.clone(), name: name.chars().take(60).collect(), category };
    // After the others of its category, so that Plumbline goes on using the first.
    let at = flow.statuses.iter().rposition(|s| s.category == category).map_or(flow.statuses.len(), |i| i + 1);
    flow.statuses.insert(at, new);
    save_flow(tx, flow)?;
    Ok(id)
}
fn kind(tx: &mut Tx, flow: &mut Flow, name: &str) -> Result<String, Fault> {
    let found = flow.types.iter().find(|t| t.id == name || t.name.eq_ignore_ascii_case(name));
    if let Some(t) = found {
        return Ok(t.id.clone());
    }
    if name.trim().is_empty() {
        return Ok(flow.types.first().map(|t| t.id.clone()).unwrap_or_default());
    }
    let id = free(slug(name), |id| flow.types.iter().any(|t| t.id == id));
    flow.types.push(TypeDef::new(id.clone(), name.trim().chars().take(60).collect()));
    save_flow(tx, flow)?;
    Ok(id)
}
fn save_flow(tx: &mut Tx, flow: &Flow) -> Result<(), Fault> {
    tx.put(flow)?;
    let e = crate::flow::said::FlowChanged { team: flow.team.clone() };
    tx.emit(&flow.scope(), &format!("team:{}", flow.team), &e)
}

/// Makes a ticket of what arrived, or brings the one that did before up to date. Gives its
/// identifier.
pub fn save(tx: &mut Tx, id: Option<&str>, b: &Beginning, a: Arriving) -> Result<String, Fault> {
    let mut flow = Flow::of(tx, &b.team)?;
    let old = id.map(|id| tx.get::<Ticket>(&id.to_owned())).transpose()?.flatten();
    let mut t = match &old {
        Some(t) => t.clone(),
        None => empty(tx, b, &flow)?,
    };
    if old.is_some() {
        // It can have moved to another team here, which has ways of its own.
        flow = Flow::of(tx, &t.team)?;
    }
    if a.by != t.created_by.member {
        t.created_by = b.by.clone();
    }
    t.title = cut(a.title.trim(), 500);
    if t.title.is_empty() {
        t.title = "Without a title".into();
    }
    t.description = a.description;
    let mut had = std::mem::take(&mut t.criteria);
    for text in a.criteria.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
        t.criteria.push(match had.iter().position(|c| c.text == text) {
            Some(i) => had.remove(i),
            None => Criterion { id: tx.new_id()[..6].into(), text: text.into(), supported: false, accepted: false },
        });
    }
    t.kind = kind(tx, &mut flow, &a.kind)?;
    t.priority = a.priority.min(4);
    t.labels = ops::tidy(&a.labels);
    t.estimate = a.estimate;
    // What another service lets people write need not make sense here.
    let date = |d: Option<String>| d.filter(|d| crate::dates::parse(d).is_ok());
    (t.start, t.due) = (date(a.start), date(a.due));
    if t.start.is_some() && t.due.is_some() && t.start > t.due {
        t.start = None;
    }
    t.put_off = a.put_off;
    (t.project, t.milestone, t.cycle) = (a.project, a.milestone, a.cycle);
    t.reason = a.reason;

    let person = a.assignee.as_ref().map(|m| tx.get::<Member>(m)).transpose()?.flatten().filter(|m| m.active);
    let mut to = a.category;
    let mut named = a.status.as_ref();
    let holder = person.as_ref().filter(|m| !m.is_agent()).map(|m| m.id.clone());
    if to.is_held() && holder.is_none() {
        // Nobody here is on it, so it is there for whoever wants it.
        (to, named) = (Category::NotStarted, None);
    }
    let was = old.as_ref().map(|o| (o.category, o.hold.as_ref().map(|h| h.holder.clone())));
    if was.as_ref().is_none_or(|(c, h)| *c != to || (to.is_held() && *h != holder)) {
        t.hold = None;
        t.home = String::new();
        if let (true, Some(m)) = (to.is_held(), holder) {
            t.home = flow.first(Category::NotStarted);
            let length = life::duration(tx, &t, &m, None)?;
            life::give(tx, &mut t, m, length, true)?;
        }
        t.category = to;
    }
    if !t.category.is_held() {
        t.assignee = person.map(|m| m.id);
    }
    t.status = status(tx, &mut flow, t.category, named)?;
    t.closed_at = t.category.is_closed().then(|| a.closed_at.unwrap_or(tx.now()));
    if t.category != Category::Duplicate {
        t.duplicate_of = None;
    }

    // Exactly as it was before: nothing to write down.
    if old.as_ref() == Some(&t) {
        return Ok(t.id);
    }
    t.origin = tx.origin(&t.scope(), &t.content(), old.as_ref().map(|o| &o.origin))?;
    t.updated_at = if old.is_some() { tx.now() } else { t.closed_at.unwrap_or(0).max(b.at) };
    t.changed = changed(tx, old.as_ref(), &t)?;
    tx.put(&t)?;
    crate::triage::titled(tx, &t)?;
    crate::insights::planned(tx, old.as_ref(), &t)?;
    plans::count(tx, old.as_ref(), &t)?;
    match &old {
        // Reports then show when it was opened and closed there.
        None => {
            let end = std::mem::replace(&mut t.category, Category::NotStarted);
            life::record(tx, &t, None, None, b.at, &b.by.member)?;
            t.category = end;
            if end != Category::NotStarted {
                let at = t.closed_at.unwrap_or(b.at);
                life::record(tx, &t, Some(Category::NotStarted), Some(Cause::ByHand), at, &b.by.member)?;
            }
        }
        Some(o) if (o.category, &o.status) != (t.category, &t.status) => {
            let now = tx.now();
            life::record(tx, &t, Some(o.category), Some(Cause::ByHand), now, &b.by.member)?;
        }
        Some(_) => {}
    }
    let e = said::Imported {
        ticket: t.id.clone(),
        import: b.import.clone(),
        category: t.category,
        holder: t.hold.as_ref().map(|h| h.holder.clone()),
        epoch: t.claims,
    };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    if t.category.is_closed() && old.as_ref().is_none_or(|o| !o.category.is_closed()) {
        crate::compact::closed(tx, &t)?;
    }
    if old.as_ref().map_or(t.put_off.is_some(), |o| o.put_off != t.put_off) {
        links::refresh(tx, &[&t.id])?;
    }
    if old.is_some_and(|o| o.category.is_closed() != t.category.is_closed()) {
        links::ripple(tx, On::Ticket(t.id.clone()))?;
    }
    Ok(t.id)
}

fn cut(s: &str, most: usize) -> String {
    s.chars().take(most).collect()
}
fn changed(tx: &Tx, old: Option<&Ticket>, t: &Ticket) -> Result<BTreeMap<String, u64>, Fault> {
    let Some(old) = old else { return Ok(BTreeMap::new()) };
    let before = serde_json::to_value(old)?;
    let mut t = t.clone();
    ops::differences(tx, &mut t, &before)?;
    Ok(t.changed)
}
fn empty(tx: &mut Tx, b: &Beginning, flow: &Flow) -> Result<Ticket, Fault> {
    let place = Scope::team(&b.team);
    Ok(Ticket {
        agreed: None,
        hidden: None,
        id: ops::short_id(tx)?,
        team: b.team.clone(),
        title: String::new(),
        description: String::new(),
        kind: String::new(),
        category: Category::NotStarted,
        status: flow.first(Category::NotStarted),
        priority: 2,
        assignee: None,
        labels: vec![],
        estimate: None,
        start: None,
        due: None,
        project: None,
        milestone: None,
        cycle: None,
        rolled_over: 0,
        repositories: vec![],
        needs: vec![],
        fields: BTreeMap::new(),
        criteria: vec![],
        proof: Proof::None,
        created_by: b.by.clone(),
        created_at: b.at,
        created_seq: tx.seq(),
        created_nth: 0,
        updated_at: b.at,
        closed_at: None,
        parent: None,
        duplicate_of: None,
        hold: None,
        had: None,
        claims: 0,
        put_off: None,
        waiting: false,
        later: 0,
        wanted: 0,
        reopened: 0,
        reason: None,
        completed_anyway: false,
        word: None,
        shaken: None,
        reopened_why: None,
        temporary_until: None,
        summary: None,
        origin: tx.origin(&place, &[], None)?,
        home: String::new(),
        changed: BTreeMap::new(),
    })
}

/// Says that a closed ticket is a duplicate, which it was before it came here.
pub fn duplicate(tx: &mut Tx, id: &str, original: &str) -> Result<(), Fault> {
    let mut t = life::mine(tx, id)?;
    if !t.category.is_closed() {
        return Err(Fault::conflict("It is not closed, so it is not a duplicate yet."));
    }
    let change = rules::graph::Change::Duplicate { duplicate: id.to_owned(), original: original.to_owned() };
    links::check(tx, &change)?;
    let old = t.clone();
    t.duplicate_of = Some(original.into());
    t.category = Category::Duplicate;
    t.status = Flow::of(tx, &t.team)?.first(Category::Duplicate);
    tx.put(&t)?;
    let e = said::Linked { ticket: t.id.clone(), other: original.into(), kind: ops::LinkKind::DuplicateOf.name() };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    crate::insights::planned(tx, Some(&old), &t)?;
    links::ripple(tx, On::Ticket(t.id))
}
