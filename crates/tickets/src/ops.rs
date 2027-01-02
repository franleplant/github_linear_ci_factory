//! Creating, reading, editing and linking tickets.

use crate::flow::Flow;
use crate::life::{self, load, may_move, mine};
use crate::links::{self, On, check, refresh, ripple};
use crate::model::*;
use crate::temporary::StepDone;
use crate::{dates, operation};
use kernel::trust::How;
use kernel::tx::{Happened, Page};
use kernel::*;
use rules::graph::Change;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Which {
    pub ticket: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Changed {}

pub fn check_title(title: &str) -> Result<String, Fault> {
    let title = title.trim();
    if title.is_empty() || title.chars().count() > 500 {
        return Err(Fault::invalid("A title has 1 to 500 characters."));
    }
    Ok(title.into())
}
/// Lower case, with - between words, so that one label is not written in three ways.
pub(crate) fn tidy(words: &[String]) -> Vec<String> {
    let mut all: Vec<String> = words
        .iter()
        .map(|w| w.split_whitespace().collect::<Vec<_>>().join("-").to_lowercase())
        .filter(|w| !w.is_empty())
        .map(|w| w.chars().take(60).collect())
        .collect();
    all.sort();
    all.dedup();
    all
}
/// Someone active who can be given work in `team`. Whoever may change its tickets knows of those who
/// can read them, even if they do not see the other members, like an agent with one team.
pub(crate) fn check_member(tx: &Tx, id: &str, team: &str) -> Result<(), Fault> {
    if tx.get::<Member>(&id.to_owned())?.is_some_and(|m| m.active) {
        return Ok(());
    }
    let view: &View = tx;
    let reads = view.as_system("whether someone works in the team whose ticket this is", |v| {
        let active = v.get::<Member>(&id.to_owned())?.is_some_and(|m| m.active);
        Ok(active && v.explain(&Actor::member(id, "web"), &Scope::team(team))?.standing.level >= Level::Read)
    })?;
    if reads { Ok(()) } else { Err(Fault::not_found("such active member")) }
}

/// What can be set on a ticket, whether new or not. What is left out stays as it is.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Fields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// `task`, `bug`, `feature`, `epic`, `chore`, or one of the team's own.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// 0 is urgent, 4 is lowest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<u8>,
    /// A member's identifier. Someone who only assigns a ticket does not hold it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assignee: Option<String>,
    /// All of its labels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate: Option<u32>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// `YYYY-MM-DD`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// Its identifier, as in `projects.list`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    /// Its identifier, as in `projects.get`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<String>,
    /// Its identifier, as in `cycles.list`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cycle: Option<String>,
    /// Repositories the work is in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repositories: Option<Vec<String>>,
    /// What someone needs to be able to do to take it, such as `rust` or `design`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub needs: Option<Vec<String>>,
    /// The team's own fields. `null` clears one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<BTreeMap<String, Value>>,
    /// All of its acceptance criteria, one sentence each. Those whose words do not change keep
    /// their evidence.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub criteria: Option<Vec<String>>,
    /// What the ticket asks of its criteria before it is done.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proof: Option<Proof>,
}

/// Sets what is given, after checking it.
fn apply(tx: &mut Tx, t: &mut Ticket, title: Option<String>, f: Fields) -> Result<(), Fault> {
    let flow = Flow::of(tx, &t.team)?;
    if let Some(title) = title {
        t.title = check_title(&title)?;
    }
    if let Some(d) = f.description {
        if d.len() > 200_000 {
            return Err(Fault::invalid("A description has at most 200,000 bytes. Put longer text in a document."));
        }
        t.description = d;
    }
    if let Some(k) = f.kind {
        flow.check_type(&k)?;
        t.kind = k;
    }
    if let Some(p) = f.priority {
        if p > 4 {
            return Err(Fault::invalid("Priority goes from 0, urgent, to 4, lowest."));
        }
        t.priority = p;
    }
    if let Some(a) = f.assignee {
        check_member(tx, &a, &t.team)?;
        if let Some(h) = t.hold.as_ref().filter(|h| h.holder != a) {
            return Err(Fault::conflict(format!(
                "{} holds this ticket. Wait until they release it, or take it over if you manage the team.",
                crate::life::holder_name(tx, &h.holder)
            )));
        }
        t.assignee = Some(a);
    }
    if let Some(l) = f.labels {
        t.labels = tidy(&l);
    }
    if let Some(e) = f.estimate {
        t.estimate = Some(e);
    }
    for (to, date) in [(&mut t.start, f.start), (&mut t.due, f.due)] {
        if let Some(d) = date {
            dates::parse(&d)?;
            *to = Some(d);
        }
    }
    if let (Some(s), Some(d)) = (&t.start, &t.due)
        && s > d
    {
        return Err(Fault::invalid("The start date is after the due date. Correct one of them."));
    }
    if let Some(p) = f.project
        && t.project.as_ref() != Some(&p)
    {
        crate::projects::check(tx, &t.team, &p)?;
        (t.project, t.milestone) = (Some(p), None);
    }
    if let Some(m) = f.milestone {
        crate::projects::check_milestone(tx, t.project.as_ref(), &m)?;
        t.milestone = Some(m);
    }
    if let Some(c) = f.cycle
        && t.cycle.as_ref() != Some(&c)
    {
        crate::cycles::check(tx, &t.team, &c)?;
        t.cycle = Some(c);
    }
    if let Some(mut r) = f.repositories {
        r.sort();
        r.dedup();
        t.repositories = r;
    }
    if let Some(n) = f.needs {
        t.needs = tidy(&n);
    }
    for (id, v) in f.fields.unwrap_or_default() {
        if v.is_null() {
            t.fields.remove(&id);
        } else {
            flow.check_field(&id, &v)?;
            let person = flow.fields.iter().any(|d| d.id == id && d.kind == crate::flow::FieldType::Member);
            if person {
                check_member(tx, v.as_str().unwrap_or_default(), &t.team)?;
            }
            t.fields.insert(id, v);
        }
    }
    if let Some(texts) = f.criteria {
        let mut old = std::mem::take(&mut t.criteria);
        for text in texts.iter().map(|c| c.trim()).filter(|c| !c.is_empty()) {
            // The same words are the same criterion, wherever it is moved to in the list.
            t.criteria.push(match old.iter().position(|c| c.text == text) {
                Some(i) => old.remove(i),
                None => Criterion { id: tx.new_id()[..6].into(), text: text.into(), supported: false, accepted: false },
            });
        }
        if t.criteria.len() > 100 {
            return Err(Fault::invalid("A ticket has at most 100 acceptance criteria. Split the work."));
        }
    }
    if let Some(p) = f.proof {
        t.proof = p;
    }
    Ok(())
}
/// The parts of a ticket that say what is asked for.
pub const ASKS: [&str; 3] = ["title", "description", "criteria"];
/// Notes which fields differ from `before`, and when they changed.
pub(crate) fn differences(tx: &Tx, t: &mut Ticket, before: &Value) -> Result<Vec<String>, Fault> {
    let after = serde_json::to_value(&*t)?;
    let mut changed = Vec::new();
    for (name, v) in after.as_object().into_iter().flatten() {
        if before.get(name) == Some(v)
            || ["changed", "updated_at", "hold", "waiting", "later", "origin"].contains(&name.as_str())
        {
            continue;
        }
        // Each of the team's own fields is a field, so that edits to two of them combine.
        if name == "fields" {
            let (old, new) = (&before["fields"], v);
            let keys: BTreeSet<&String> =
                old.as_object().into_iter().chain(new.as_object()).flat_map(|o| o.keys()).collect();
            changed.extend(keys.into_iter().filter(|k| old[*k] != new[*k]).map(|k| format!("fields.{k}")));
        } else {
            changed.push(name.clone());
        }
    }
    for name in &changed {
        t.changed.insert(name.clone(), tx.seq());
    }
    if !changed.is_empty() {
        t.updated_at = tx.now();
    }
    if changed.iter().any(|f| ASKS.contains(&f.as_str()))
        && let Some(h) = t.hold.as_mut().filter(|h| h.holder != tx.actor().member)
    {
        // It has to say what it makes of that before it finishes.
        h.changed |= View::as_system(tx, "only what kind of member it is", |v| v.get::<Member>(&h.holder))?
            .is_some_and(|m| m.is_agent());
    }
    Ok(changed)
}

operation!(Create: CreateIn => Ticket, "tickets.create", "New ticket", "Creates a ticket in a team, ready to start unless you put it in the backlog. From someone without write access it waits in triage. While you hold another ticket, the new one is linked to it as found along the way.");
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CreateIn {
    pub team: String,
    pub title: String,
    #[serde(flatten)]
    pub set: Fields,
    /// Accepted but not wanted yet, so not ready.
    #[serde(default)]
    pub backlog: bool,
    /// Tickets that have to finish before this one can start.
    #[serde(default)]
    pub blocked_by: Vec<String>,
    /// The ticket this is a part of.
    #[serde(default)]
    pub parent: Option<String>,
    /// The ticket someone was working on when they found this. Worked out from what you hold if
    /// left out.
    #[serde(default)]
    pub found_while: Option<String>,
    /// It has nothing to do with the ticket you hold.
    #[serde(default)]
    pub unrelated: bool,
    /// Yours alone for this many hours, then removed, leaving a line on the parent, which it needs.
    /// For an agent's own steps.
    #[serde(default)]
    pub temporary_hours: Option<u32>,
}
impl Command for Create {
    fn run(tx: &mut Tx, i: CreateIn) -> Result<Ticket, Fault> {
        let place = Scope::team(&i.team);
        tx.allow(kernel::Action::Comment, &place)?;
        let inside = tx.level(&place)? >= Level::Write;
        let given =
            !i.blocked_by.is_empty() || i.parent.is_some() || i.set.assignee.is_some() || i.temporary_hours.is_some();
        if !inside && given {
            return Err(Fault::conflict(
                "Without write access to this team you can say what the ticket is, and the team decides the rest. Leave out links, assignee and temporary_hours.",
            ));
        }
        if inside { create_whole(tx, i) } else { create(tx, i, false) }
    }
}
pub fn create(tx: &mut Tx, i: CreateIn, inside: bool) -> Result<Ticket, Fault> {
    create_as(tx, i, inside, None)
}
/// Whether text can be the identifier of a ticket that people type, such as `k3f9a` in `#k3f9a`.
pub fn is_short_id(s: &str) -> bool {
    (5..=12).contains(&s.len())
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        // `#facade` is more often a color than a ticket, and `#12345` is a pull request.
        && s.bytes().any(|b| b.is_ascii_digit())
        && s.bytes().any(|b| b.is_ascii_lowercase())
}
/// Short to read out loud, longer only when a short one is taken, and never one that reads as something
/// else when it is typed (TKT-4).
pub(crate) fn short_id(tx: &mut Tx) -> Result<String, Fault> {
    let mut n = 5;
    let mut long = tx.new_id();
    while !is_short_id(&long[..n]) {
        long = tx.new_id();
    }
    while n < long.len() && tx.is_taken::<Ticket>(&long[..n].to_owned())? {
        n += 1;
    }
    let id = long[..n].to_owned();
    tx.is_new(&id);
    Ok(id)
}
/// The ticket that would be created, and what it was found while working on. Writes nothing.
fn draft(
    tx: &mut Tx,
    i: &mut CreateIn,
    inside: bool,
    known_as: Option<String>,
) -> Result<(Ticket, Option<String>), Fault> {
    let (title, place) = (check_title(&i.title)?, Scope::team(&i.team));
    let flow = Flow::of(tx, &i.team)?;
    let short = short_id(tx)?;
    let category = match (inside, i.backlog) {
        (false, _) => Category::Triage,
        (true, true) => Category::Backlog,
        (true, false) => Category::NotStarted,
    };
    let working_on = match (&i.found_while, i.unrelated || !inside) {
        (Some(t), _) => {
            Some(tx.get::<Ticket>(t)?.ok_or_else(|| Fault::not_found("such ticket to have found this in"))?.id)
        }
        (None, true) => None,
        // A step of the ticket at hand is a part of it, and not something found along the way.
        (None, false) => held_by_actor(tx)?.filter(|t| i.parent.as_ref() != Some(t)),
    };
    let mut t = Ticket {
        agreed: None,
        hidden: None,
        id: known_as.unwrap_or(short),
        team: i.team.clone(),
        title,
        description: String::new(),
        kind: flow.types.first().map(|t| t.id.clone()).unwrap_or_default(),
        category,
        status: flow.first(category),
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
        proof: flow.proof,
        created_by: tx.actor().author(),
        created_at: tx.now(),
        created_seq: tx.seq(),
        created_nth: tx.made(),
        updated_at: tx.now(),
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
    };
    if inside && i.temporary_hours.is_none() {
        // What the team wants to know of this type of ticket is in the text, to be filled in.
        let kind = i.set.kind.as_ref().unwrap_or(&t.kind);
        if let Some(of) = flow.types.iter().find(|k| k.id == *kind) {
            if i.set.description.as_deref().unwrap_or_default().trim().is_empty() && !of.description.is_empty() {
                i.set.description = Some(of.description.clone());
            }
            if i.set.criteria.is_none() && !of.criteria.is_empty() {
                i.set.criteria = Some(of.criteria.clone());
            }
        }
    }
    apply(tx, &mut t, None, std::mem::take(&mut i.set))?;
    if inside && i.temporary_hours.is_none() && !flow.lacks(&t).is_empty() {
        // Whoever creates it refuses this, if someone is there to fill it in. If not, it waits in
        // triage until someone does.
        (t.category, t.status) = (Category::Triage, flow.first(Category::Triage));
    }
    t.origin = tx.origin(&place, &t.content(), None)?;
    t.changed.clear();
    Ok((t, working_on))
}
/// Refuses what creating the ticket would refuse, and writes nothing.
pub fn check_new(tx: &mut Tx, mut i: CreateIn) -> Result<(), Fault> {
    let (t, _) = draft(tx, &mut i, true, None)?;
    is_whole(tx, &t)
}
fn is_whole(tx: &Tx, t: &Ticket) -> Result<(), Fault> {
    let flow = Flow::of(tx, &t.team)?;
    flow.refuse_without(t, &flow.lacks(t))
}
/// Creates a ticket for someone who can fill in what its type requires, and refuses it without (TKT-18).
pub fn create_whole(tx: &mut Tx, i: CreateIn) -> Result<Ticket, Fault> {
    let t = create(tx, i, true)?;
    is_whole(tx, &t)?;
    Ok(t)
}
/// The same, for a ticket that was given its identifier without a connection.
pub fn create_as(tx: &mut Tx, mut i: CreateIn, inside: bool, known_as: Option<String>) -> Result<Ticket, Fault> {
    let (mut t, working_on) = draft(tx, &mut i, inside, known_as)?;
    if let Some(hours) = i.temporary_hours {
        if i.parent.is_none() {
            return Err(Fault::invalid(
                "A temporary ticket needs a parent, where its result is kept when it is removed.",
            ));
        }
        if !(1..=24 * 30).contains(&hours) {
            return Err(Fault::invalid("A temporary ticket lasts from 1 to 720 hours."));
        }
        let until = tx.now() + u64::from(hours) * 3_600_000;
        t.temporary_until = Some(until);
        tx.at("tickets.temporary", &t.scope(), serde_json::json!({ "ticket": t.id }), until)?;
    }
    let save = |tx: &mut Tx| {
        tx.put(&t)?;
        life::record_new(tx, &t)?;
        crate::triage::titled(tx, &t)?;
        crate::insights::planned(tx, None, &t)?;
        crate::targets::set(tx, &t)
    };
    if inside {
        save(tx)?;
    } else {
        tx.as_system("anyone who can read a team may ask it for something, and it lands in triage", save)?;
    }
    tx.emit(&t.scope(), &t.subject(), &said::Created { ticket: t.id.clone() })?;
    labelled(tx, &t, &[])?;
    if let Some(member) = &t.assignee {
        tx.emit(&t.scope(), &t.subject(), &said::Assigned { ticket: t.id.clone(), member: Some(member.clone()) })?;
    }
    let link = |tx: &mut Tx, kind, other| link(tx, LinkIn { ticket: t.id.clone(), kind, other, epoch: None });
    for other in i.blocked_by {
        link(tx, LinkKind::BlockedBy, other)?;
    }
    if let Some(p) = i.parent {
        link(tx, LinkKind::ChildOf, p)?;
    }
    if let Some(other) = working_on {
        link(tx, LinkKind::FoundWhile, other)?;
    }
    tx.get::<Ticket>(&t.id)?.ok_or_else(|| Fault::not_found("such ticket"))
}
/// What the actor is working on: the ticket they hold and claimed last.
fn held_by_actor(tx: &Tx) -> Result<Option<String>, Fault> {
    let me = tx.actor().member.clone();
    let held = tx.by::<Ticket>("holder", &(&me,), None, 100)?.items;
    let now = tx.now();
    Ok(held.into_iter().filter(|t| !t.has_expired(now)).max_by_key(|t| t.changed.get("status").copied()).map(|t| t.id))
}

operation!(Get: GetIn => Detail, "tickets.get", "Ticket", "One ticket with what it waits on, what waits on it, its parts, its pull requests, and where the work stands.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GetIn {
    pub ticket: String,
    /// The original text of a ticket that was summarized, which is left out otherwise.
    #[serde(default)]
    pub full: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Detail {
    pub ticket: Ticket,
    /// It can be started now.
    pub ready: bool,
    pub parent: Option<Brief>,
    pub blocked_by: Vec<Brief>,
    pub blocks: Vec<Brief>,
    pub children: Vec<Brief>,
    /// Links that carry information and hold nothing up, from this ticket and to it.
    pub relations: Vec<Related>,
    /// Pull requests, runs, and decisions it was told to wait on.
    pub waits_on: Vec<links::Shown>,
    /// Pull requests that close it.
    pub pulls: Vec<Pull>,
    /// Branches named after it that were pushed, and that nobody has opened a pull request for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<crate::overlap::Pushed>,
    /// What is left of temporary tickets that were removed.
    pub steps: Vec<StepDone>,
    /// The latest note for whoever works on it next.
    pub note: Option<Note>,
    /// It was closed long ago, and only its summary is here. Ask with `full` for the original.
    pub compact: bool,
    /// Done, although not all of its criteria are supported by evidence (PLAN-8).
    pub done_without_support: bool,
    /// An agent finished it. What it said at the end, and what there is of its work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word: Option<crate::word::WordOut>,
    /// What it was built on and was opened again, after this was finished.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub built_on: Option<crate::shaken::Opened>,
    /// The agent that had finished it, if someone opened it again since and said why.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub had_finished: Option<Author>,
    /// Its text is from outside the team, or from a run that read such text, and nobody here has
    /// accepted it (ACC-14).
    pub untrusted: bool,
    /// An agent or a program changed what a person had asked for here, and no person said that this is right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reworded: Option<crate::wording::Reworded>,
    /// What it was promised by the team's targets, and whether that was kept (PLAN-12).
    pub promises: Vec<crate::targets::Watch>,
    /// It was sent through the public form or by email, and this was said since (PLAN-15).
    pub from_outside: Option<crate::intake::FromOutside>,
    /// The agent it was given to, and the run that began because of it.
    pub given: Option<crate::given::Given>,
    /// Pass as `expect` when changing the ticket, to be refused if it changed in between.
    pub version: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Related {
    pub kind: RelationKind,
    /// The link is from this ticket to the other. Otherwise it is the other way round.
    pub outgoing: bool,
    pub ticket: Brief,
}
pub fn briefs(v: &View, ids: Vec<String>) -> Result<Vec<Brief>, Fault> {
    let mut out = Vec::new();
    for id in ids {
        out.extend(v.get::<Ticket>(&id)?.map(|t| t.brief(v.now())));
    }
    Ok(out)
}
impl Query for Get {
    fn run(v: &View, i: GetIn) -> Result<Detail, Fault> {
        const MANY: usize = 1000;
        let now = v.now();
        let mut ticket = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?.at(now);
        Flow::of(v, &ticket.team)?.fit(&mut ticket);
        ticket.had = crate::standing::last_had(v, &ticket)?;
        let id = ticket.id.clone();
        let done_without_support = ticket.done_without_support();
        let word = crate::word::show(v, &ticket)?;
        let compact = !i.full && ticket.summary.is_some();
        if compact {
            ticket.description = String::new();
            ticket.criteria.clear();
        }
        let up = v.list::<Block>(&(&id,), None, MANY)?.items;
        let down = v.by::<Block>("blocker", &(&id,), None, MANY)?.items;
        let mut relations = Vec::new();
        for (outgoing, all) in
            [(true, v.list::<Relation>(&(&id,), None, MANY)?), (false, v.by::<Relation>("other", &(&id,), None, MANY)?)]
        {
            for r in all.items {
                let other = if outgoing { r.other } else { r.ticket };
                if let Some(t) = v.get::<Ticket>(&other)? {
                    relations.push(Related { kind: r.kind, outgoing, ticket: t.brief(now) });
                }
            }
        }
        for t in v.by::<Ticket>("duplicate", &(&id,), None, MANY)?.items {
            relations.push(Related { kind: RelationKind::Duplicates, outgoing: false, ticket: t.brief(now) });
        }
        if let Some(t) = ticket.duplicate_of.as_ref().map(|d| v.get::<Ticket>(d)).transpose()?.flatten() {
            relations.push(Related { kind: RelationKind::Duplicates, outgoing: true, ticket: t.brief(now) });
        }
        let outside =
            v.list::<Await>(&(&id,), None, MANY)?.items.into_iter().map(|a| (On::Outside(a.on, a.id), a.ticket));
        Ok(Detail {
            ready: ticket.is_ready(now),
            parent: briefs(v, ticket.parent.iter().cloned().collect())?.pop(),
            blocked_by: briefs(v, up.into_iter().map(|b| b.blocker).collect())?,
            blocks: briefs(v, down.into_iter().map(|b| b.blocked).collect())?,
            children: v.by::<Ticket>("parent", &(&id,), None, MANY)?.items.iter().map(|t| t.brief(now)).collect(),
            relations,
            waits_on: links::show(v, &id, outside)?.0,
            pulls: v.by::<Pull>("closes", &(&id,), None, MANY)?.items,
            branches: crate::overlap::pushed(v, &ticket.subject())?,
            steps: v.list::<StepDone>(&(&id,), None, MANY)?.items,
            note: if compact { None } else { v.list::<Note>(&(&id,), None, 1)?.items.pop() },
            compact,
            done_without_support,
            word,
            built_on: crate::shaken::show(v, &ticket)?,
            had_finished: crate::sent_back::before(v, &ticket)?,
            reworded: if compact { None } else { crate::wording::reworded(v, &ticket)? },
            promises: crate::targets::of(v, &id)?,
            from_outside: crate::intake::of(v, &id)?,
            given: crate::given::of(v, &id)?,
            untrusted: !v.is_trusted(&ticket.scope(), &ticket.origin)?,
            version: v.version(&ticket.subject())?,
            ticket,
        })
    }
}

/// What to leave out of a list. Everything given has to match.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct Filter {
    /// Only these categories.
    pub categories: Vec<Category>,
    /// Only these of the team's statuses.
    pub statuses: Vec<String>,
    /// Only these types.
    pub types: Vec<String>,
    /// All of these labels.
    pub labels: Vec<String>,
    pub assignee: Option<String>,
    /// Only tickets nobody is assigned to.
    pub unassigned: bool,
    pub repository: Option<String>,
    pub project: Option<String>,
    pub cycle: Option<String>,
    pub parent: Option<String>,
    /// At least this urgent. 0 is urgent, 4 is lowest.
    pub priority: Option<u8>,
    /// Words that are all in the title or description.
    pub text: String,
    /// Only what can be started now.
    pub ready: bool,
    /// Only what waits on something.
    pub waiting: bool,
}
impl Filter {
    pub fn matches(&self, t: &Ticket, now: u64) -> bool {
        let is = |want: &Option<String>, has: &Option<String>| want.is_none() || want == has;
        let any = |want: &[String], has: &String| want.is_empty() || want.contains(has);
        let words = || {
            let all = format!("{} {} {}", t.id, t.title, t.description).to_lowercase();
            self.text.to_lowercase().split_whitespace().all(|w| all.contains(w))
        };
        (self.categories.is_empty() || self.categories.contains(&t.category))
            && any(&self.statuses, &t.status)
            && any(&self.types, &t.kind)
            && self.labels.iter().all(|l| t.labels.contains(l))
            && is(&self.assignee, &t.assignee)
            && !(self.unassigned && t.assignee.is_some())
            && self.repository.as_ref().is_none_or(|r| t.repositories.contains(r))
            && is(&self.project, &t.project)
            && is(&self.cycle, &t.cycle)
            && is(&self.parent, &t.parent)
            && self.priority.is_none_or(|p| t.priority <= p)
            && (!self.ready || t.is_ready(now))
            && (!self.waiting || t.waiting)
            && words()
    }
}

operation!(List: ListIn => Page<Brief>, "tickets.list", "Tickets", "Tickets without their texts: open ones most urgent first and then oldest first, or closed ones latest first. Name a team, a project, a cycle, a parent, or an assignee to look in.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// Look in this team. It can be left out if `filter` names a project, cycle, parent, or assignee.
    #[serde(default)]
    pub team: Option<String>,
    /// Closed tickets instead of open ones.
    #[serde(default)]
    pub closed: bool,
    #[serde(default)]
    pub filter: Filter,
    /// Temporary tickets, which agents make for their own steps, instead of the others.
    #[serde(default)]
    pub temporary: bool,
    /// About how many to return. 100 if left out, 500 at most.
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Brief>, Fault> {
        /// How many to look at before answering with what there is so far.
        const LOOK: usize = 5000;
        let limit = i.limit.unwrap_or(100).clamp(1, 500);
        let f = &i.filter;
        let narrow = [("parent", &f.parent), ("cycle", &f.cycle), ("project", &f.project), ("assignee", &f.assignee)];
        let by = narrow.into_iter().find_map(|(name, id)| Some((name, id.clone()?)));
        let flow = i.team.as_ref().map(|t| {
            v.require(&Scope::team(t), Level::Read)?;
            Flow::of(v, t)
        });
        let flow = flow.transpose()?;
        let (index, within) = match (by, &i.team) {
            (Some(by), _) => by,
            (None, Some(team)) => (if i.temporary { "temporary" } else { "listed" }, team.clone()),
            (None, None) => {
                return Err(Fault::invalid(
                    "Say where to look: a team, or a project, cycle, parent or assignee in the filter.",
                ));
            }
        };
        let (mut items, mut after, mut looked) = (Vec::new(), i.after, 0);
        loop {
            let page = v.by::<Ticket>(index, &(&within, i.closed), after.as_deref(), limit)?;
            looked += page.items.len();
            for t in page.items {
                let mut t = t.at(v.now());
                if let Some(flow) = &flow {
                    flow.fit(&mut t);
                }
                let here = i.team.as_ref().is_none_or(|team| *team == t.team);
                if here && i.temporary == t.temporary_until.is_some() && f.matches(&t, v.now()) {
                    // Otherwise it looks like one that nobody has begun yet.
                    let free = t.category == Category::NotStarted;
                    let stopped = if free { crate::standing::stopped_by(v, &t)? } else { None };
                    items.push(Brief { stopped, ..t.brief(v.now()) });
                }
            }
            after = page.next;
            if after.is_none() || items.len() >= limit || looked >= LOOK {
                return Ok(Page { items, next: after });
            }
        }
    }
}

operation!(History: HistoryIn => Vec<Happened>, "tickets.history", "Ticket history", "Everything that happened to a ticket, latest first, with who did it, for whom, and through which route.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HistoryIn {
    pub ticket: String,
    /// Continue after this log position, from the last one you saw.
    #[serde(default)]
    pub before: Option<u64>,
}
impl Query for History {
    fn run(v: &View, i: HistoryIn) -> Result<Vec<Happened>, Fault> {
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        v.history(&t.subject(), i.before, 50)
    }
}

operation!(Update: UpdateIn => Ticket, "tickets.update", "Edit ticket", "Changes what a ticket says. Only what you send changes, and anyone with write access can do it while someone else holds the ticket.");
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct UpdateIn {
    pub ticket: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(flatten)]
    pub set: Fields,
    /// Fields to empty: `assignee`, `estimate`, `start`, `due`, `project`, `milestone`, or `cycle`.
    #[serde(default)]
    pub clear: Vec<String>,
}
impl Command for Update {
    fn run(tx: &mut Tx, i: UpdateIn) -> Result<Ticket, Fault> {
        update(tx, i)
    }
}
pub fn update(tx: &mut Tx, i: UpdateIn) -> Result<Ticket, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    let (old, assignee) = (t.clone(), t.assignee.clone());
    let before = serde_json::to_value(&t)?;
    for name in &i.clear {
        match name.as_str() {
            "assignee" if t.hold.is_some() => {
                return Err(Fault::conflict("The assignee of a held ticket is its holder. Release it instead."));
            }
            "assignee" => t.assignee = None,
            "estimate" => t.estimate = None,
            "start" => t.start = None,
            "due" => t.due = None,
            "project" => (t.project, t.milestone) = (None, None),
            "milestone" => t.milestone = None,
            "cycle" => t.cycle = None,
            other => {
                return Err(Fault::invalid(format!("\"{other}\" cannot be emptied. Set it to something instead.")));
            }
        }
    }
    apply(tx, &mut t, i.title, i.set)?;
    let fields = differences(tx, &mut t, &before)?;
    if fields.is_empty() {
        return Ok(t);
    }
    // What was missing before may stay so: whoever changes something else is not the one to ask.
    if t.category != Category::Triage {
        let (flow, had) = (Flow::of(tx, &t.team)?, Flow::of(tx, &old.team)?.lacks(&old));
        let lacks: Vec<String> = flow.lacks(&t).into_iter().filter(|x| !had.contains(x)).collect();
        flow.refuse_without(&t, &lacks)?;
    }
    life::sign_of_life(tx, &mut t);
    if fields.iter().any(|f| ASKS.contains(&f.as_str())) {
        t.origin = tx.origin(&t.scope(), &t.content(), Some(&t.origin))?;
    }
    tx.put(&t)?;
    crate::wording::keep(tx, &old, &t)?;
    if t.title != old.title {
        crate::triage::titled(tx, &t)?;
        crate::overlap::asks(tx, &t)?;
    }
    crate::insights::planned(tx, Some(&old), &t)?;
    if (t.priority, &t.kind, &t.labels) != (old.priority, &old.kind, &old.labels) && !t.category.is_closed() {
        crate::targets::set(tx, &t)?;
    }
    let actor = tx.actor().clone();
    // Whoever corrects their own ticket has not answered it.
    if actor.member != t.created_by.member {
        crate::targets::answered(tx, &t, &actor)?;
    }
    if t.assignee != assignee {
        let e = said::Assigned { ticket: t.id.clone(), member: t.assignee.clone() };
        tx.emit(&t.scope(), &t.subject(), &e)?;
    }
    let settles = fields.iter().any(|f| f == "criteria" || f == "proof");
    tx.emit(&t.scope(), &t.subject(), &said::Changed { ticket: t.id.clone(), fields })?;
    labelled(tx, &t, &old.labels)?;
    // Asking less of a ticket can be what completes it.
    if settles && tx.as_system("what an edit leads to", |tx| life::settle(tx, &t.id, false))? {
        ripple(tx, On::Ticket(t.id.clone()))?;
    }
    load(tx, &t.id)
}

/// Says which labels are new, so that a workflow can start from one and not from every edit after it.
fn labelled(tx: &mut Tx, t: &Ticket, before: &[String]) -> Result<(), Fault> {
    let labels: Vec<u64> = (0..).zip(&t.labels).filter(|(_, l)| !before.contains(l)).map(|(i, _)| i).collect();
    if labels.is_empty() {
        return Ok(());
    }
    tx.emit(&t.scope(), &t.subject(), &said::Labelled { ticket: t.id.clone(), labels })
}

/// A change that follows from something else and that nobody typed. Call as the system.
pub fn edit(tx: &mut Tx, mut t: Ticket, f: impl FnOnce(&mut Ticket)) -> Result<(), Fault> {
    let (old, before) = (t.clone(), serde_json::to_value(&t)?);
    f(&mut t);
    let fields = differences(tx, &mut t, &before)?;
    if fields.is_empty() {
        return Ok(());
    }
    tx.put(&t)?;
    crate::insights::planned(tx, Some(&old), &t)?;
    tx.emit(&t.scope(), &t.subject(), &said::Changed { ticket: t.id.clone(), fields })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind {
    /// `ticket` waits until `other` is finished.
    BlockedBy,
    /// `other` becomes the parent of `ticket`, and waits until it is finished.
    ChildOf,
    /// `ticket` is closed, and counts as finished when `other` does.
    DuplicateOf,
    /// `ticket` was found while someone worked on `other`. Holds nothing up.
    FoundWhile,
    /// Holds nothing up.
    RelatedTo,
    /// `ticket` takes the place of `other`. Holds nothing up.
    Replaces,
    /// `ticket` waits until the pull request `other` is merged.
    PullRequest,
    /// `ticket` waits until the run `other` is over.
    Run,
    /// `ticket` waits until the decision `other` is made.
    Decision,
}
impl LinkKind {
    fn relation(self) -> Option<RelationKind> {
        match self {
            LinkKind::FoundWhile => Some(RelationKind::FoundWhile),
            LinkKind::RelatedTo => Some(RelationKind::RelatedTo),
            LinkKind::Replaces => Some(RelationKind::Replaces),
            _ => None,
        }
    }
    fn outside(self) -> Option<OutsideKind> {
        match self {
            LinkKind::PullRequest => Some(OutsideKind::PullRequest),
            LinkKind::Run => Some(OutsideKind::Run),
            LinkKind::Decision => Some(OutsideKind::Decision),
            _ => None,
        }
    }
    pub(crate) fn name(self) -> String {
        serde_json::to_value(self).ok().and_then(|v| Some(v.as_str()?.to_owned())).unwrap_or_default()
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LinkIn {
    pub ticket: String,
    pub kind: LinkKind,
    pub other: String,
    /// `hold.epoch` of the ticket. Needed to close one you hold as a duplicate.
    #[serde(default)]
    pub epoch: Option<u64>,
}

operation!(Link: LinkIn => Changed, "tickets.link", "Link tickets", "Links a ticket to another, or makes it wait on a pull request, a run, or a decision. Refused if work would then wait on itself in a circle.");
impl Command for Link {
    fn run(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
        link(tx, i)
    }
}
pub fn link(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    let (place, id) = (t.scope(), t.id.clone());
    let done = |tx: &mut Tx, other: String| {
        tx.emit(&place, &subject(&id), &said::Linked { ticket: id.clone(), other, kind: i.kind.name() })
    };
    if let Some(on) = i.kind.outside() {
        let key = (on.name().to_owned(), i.other.clone());
        let seen = if on == OutsideKind::PullRequest {
            tx.get::<Pull>(&i.other)?.is_some()
        } else {
            tx.get::<Outside>(&key)?.is_some()
        };
        if !seen {
            return Err(Fault::not_found(&format!("such {}", on.words())));
        }
        let new = Await { ticket: t.id.clone(), on, id: i.other.clone(), team: t.team.clone() };
        if tx.get::<Await>(&new.key())?.is_some() {
            return Ok(Changed {});
        }
        if on == OutsideKind::PullRequest {
            check(tx, &Change::Awaits { ticket: t.id.clone(), pull: i.other.clone() })?;
        }
        tx.put(&new)?;
        done(tx, i.other)?;
        refresh(tx, &[&t.id])?;
        return Ok(Changed {});
    }
    let other = tx.get::<Ticket>(&i.other)?.ok_or_else(|| Fault::not_found("such other ticket"))?;
    if let Some(kind) = i.kind.relation() {
        if other.id == t.id {
            return Err(Fault::invalid("A ticket cannot be linked to itself. Choose another one."));
        }
        let new = Relation { ticket: t.id.clone(), kind, other: other.id.clone(), team: t.team.clone() };
        if tx.get::<Relation>(&new.key())?.is_none() {
            tx.put(&new)?;
            done(tx, other.id)?;
        }
        return Ok(Changed {});
    }
    match i.kind {
        LinkKind::BlockedBy => {
            let new = Block { blocker: other.id.clone(), blocked: t.id.clone(), team: t.team.clone() };
            if tx.get::<Block>(&new.key())?.is_some() {
                return Ok(Changed {});
            }
            check(tx, &Change::Blocks { blocker: other.id.clone(), blocked: t.id.clone() })?;
            tx.put(&new)?;
            done(tx, other.id)?;
            refresh(tx, &[&t.id])?;
        }
        LinkKind::ChildOf => {
            if t.parent.as_ref() == Some(&other.id) {
                return Ok(Changed {});
            }
            if t.parent.is_some() {
                return Err(Fault::conflict("This ticket already has a parent. Remove that link first."));
            }
            tx.require(&other.scope(), Level::Write)?;
            check(tx, &Change::Parent { parent: other.id.clone(), child: t.id.clone() })?;
            t.parent = Some(other.id.clone());
            t.changed.insert("parent".into(), tx.seq());
            tx.put(&t)?;
            done(tx, other.id.clone())?;
            refresh(tx, &[&t.id, &other.id])?;
        }
        _ => {
            may_move(tx, &t, i.epoch)?;
            if t.category.is_closed() {
                return Err(Fault::conflict("This ticket is already closed. Reopen it first.")
                    .with(serde_json::json!({ "category": t.category })));
            }
            check(tx, &Change::Duplicate { duplicate: t.id.clone(), original: other.id.clone() })?;
            t.duplicate_of = Some(other.id.clone());
            let e = said::Linked { ticket: t.id.clone(), other: other.id, kind: i.kind.name() };
            tx.emit(&t.scope(), &t.subject(), &e)?;
            let t = life::close(tx, t, Category::Duplicate, Cause::MarkedDuplicate, None, i.epoch)?;
            refresh(tx, &[&t.id])?;
        }
    }
    Ok(Changed {})
}

operation!(Unlink: LinkIn => Changed, "tickets.unlink", "Remove link", "Removes a link of a ticket. A ticket closed as a duplicate is reopened instead.");
impl Command for Unlink {
    fn run(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
        unlink(tx, i)
    }
}
pub fn unlink(tx: &mut Tx, i: LinkIn) -> Result<Changed, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    if let Some(on) = i.kind.outside() {
        match tx.get::<Await>(&(t.id.clone(), on.name().into(), i.other.clone()))? {
            Some(a) => tx.remove(&a)?,
            None => return Ok(Changed {}),
        }
    } else if let Some(kind) = i.kind.relation() {
        let gone = Relation { ticket: t.id.clone(), kind, other: i.other.clone(), team: t.team.clone() };
        match tx.get::<Relation>(&gone.key())? {
            Some(r) => tx.remove(&r)?,
            None => return Ok(Changed {}),
        }
    } else {
        match i.kind {
            LinkKind::BlockedBy => match tx.get::<Block>(&(t.id.clone(), i.other.clone()))? {
                Some(b) => tx.remove(&b)?,
                None => return Ok(Changed {}),
            },
            LinkKind::ChildOf if t.parent.as_ref() == Some(&i.other) => {
                if t.temporary_until.is_some() {
                    return Err(Fault::conflict("A temporary ticket stays with its parent, where its result is kept."));
                }
                t.parent = None;
                t.changed.insert("parent".into(), tx.seq());
                tx.put(&t)?;
            }
            LinkKind::DuplicateOf if t.duplicate_of.as_ref() == Some(&i.other) => {
                return Err(Fault::conflict("This ticket was closed as a duplicate. Reopen it to take that back."));
            }
            _ => return Ok(Changed {}),
        }
    }
    let e = said::Unlinked { ticket: t.id.clone(), other: i.other.clone(), kind: i.kind.name() };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    refresh(tx, &[&t.id])?;
    if i.kind == LinkKind::ChildOf {
        refresh(tx, &[&i.other])?;
    }
    Ok(Changed {})
}

operation!(PutOff: PutOffIn => Ticket, "tickets.put_off", "Put off", "Keeps a ticket and its parts from being ready until a time. Anyone who holds it keeps it.");
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct PutOffIn {
    pub ticket: String,
    /// Milliseconds since 1970. Leave it out to take the date away.
    #[serde(default)]
    pub until: Option<u64>,
}
impl Command for PutOff {
    fn run(tx: &mut Tx, i: PutOffIn) -> Result<Ticket, Fault> {
        put_off(tx, i)
    }
}
pub fn put_off(tx: &mut Tx, i: PutOffIn) -> Result<Ticket, Fault> {
    let mut t = mine(tx, &i.ticket)?;
    if t.put_off == i.until {
        return Ok(t);
    }
    t.put_off = i.until;
    t.updated_at = tx.now();
    t.changed.insert("put_off".into(), tx.seq());
    tx.put(&t)?;
    tx.emit(&t.scope(), &t.subject(), &said::Changed { ticket: t.id.clone(), fields: vec!["put_off".into()] })?;
    refresh(tx, &[&t.id])?;
    load(tx, &t.id)
}

operation!(Accept: Which => Ticket, "tickets.accept", "Accept text", "Says that a ticket's text, exactly as it is now, can be relied on, although it came from outside. Runs that read it may then use secrets. Takes a person with write access.");
impl Command for Accept {
    fn run(tx: &mut Tx, i: Which) -> Result<Ticket, Fault> {
        let t = mine(tx, &i.ticket)?;
        if !tx.is_trusted(&t.scope(), &t.origin)? {
            tx.accept(&t.scope(), &t.origin, How::Directly)?;
            tx.emit(&t.scope(), &t.subject(), &said::Accepted { ticket: t.id.clone() })?;
        }
        Ok(t)
    }
}

operation!(Move: MoveIn => Ticket, "tickets.move", "Move to another team", "Moves a ticket to another team. Its identifier, links and history stay. Fields the new team does not have are dropped.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MoveIn {
    pub ticket: String,
    pub team: String,
    /// `hold.epoch` of the ticket. Needed when you hold it.
    #[serde(default)]
    pub epoch: Option<u64>,
}
impl Command for Move {
    fn run(tx: &mut Tx, i: MoveIn) -> Result<Ticket, Fault> {
        let mut t = mine(tx, &i.ticket)?;
        tx.require(&Scope::team(&i.team), Level::Write)?;
        may_move(tx, &t, i.epoch)?;
        if t.team == i.team {
            return Ok(t);
        }
        let from = std::mem::replace(&mut t.team, i.team.clone());
        let flow = Flow::of(tx, &i.team)?;
        flow.fit(&mut t);
        if t.hold.is_some() {
            t.home = flow.first(Category::NotStarted);
        }
        if flow.check_type(&t.kind).is_err() {
            t.kind = flow.types.first().map(|t| t.id.clone()).unwrap_or_default();
        }
        t.fields.retain(|id, v| flow.check_field(id, v).is_ok());
        t.cycle = None;
        if let Some(p) = t.project.clone()
            && crate::projects::check(tx, &t.team, &p).is_err()
        {
            (t.project, t.milestone) = (None, None);
        }
        t.updated_at = tx.now();
        t.changed.insert("team".into(), tx.seq());
        tx.put(&t)?;
        // What belongs to the ticket goes where the ticket is, so that who can see it stays the same.
        let id = &t.id;
        for mut b in tx.list::<Block>(&(id,), None, usize::MAX)?.items {
            b.team.clone_from(&i.team);
            tx.put(&b)?;
        }
        for mut r in tx.list::<Relation>(&(id,), None, usize::MAX)?.items {
            r.team.clone_from(&i.team);
            tx.put(&r)?;
        }
        for mut a in tx.list::<Await>(&(id,), None, usize::MAX)?.items {
            a.team.clone_from(&i.team);
            tx.put(&a)?;
        }
        for mut n in tx.list::<Note>(&(id,), None, usize::MAX)?.items {
            n.team.clone_from(&i.team);
            tx.put(&n)?;
        }
        crate::wording::moved(tx, id, &i.team)?;
        for mut m in tx.list::<Moved>(&(id,), None, usize::MAX)?.items {
            m.team.clone_from(&i.team);
            tx.put(&m)?;
        }
        for place in [Scope::team(&from), t.scope()] {
            let e = said::MovedTeam { ticket: t.id.clone(), from: from.clone(), to: i.team.clone() };
            tx.emit(&place, &t.subject(), &e)?;
        }
        Ok(t)
    }
}
