//! How soon tickets have to be answered and resolved, and a flag before that is missed (PLAN-12).
//! Also pull requests that others let wait for too long (TKT-24).

use crate::flow::{Flow, WhichTeam};
use crate::model::*;
use crate::operation;
use kernel::record::index;
use kernel::*;
use rules::target::{self, Stage};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const HOUR: u64 = 3_600_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Promised {
    /// Someone of the team responds: takes it, plans it, changes it, or comments.
    Answer,
    /// It is closed.
    Resolve,
    /// The pull request that closes it gets what it waits for from others.
    Review,
}
/// What a ticket was promised, and whether that was kept.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Watch {
    pub ticket: String,
    pub team: String,
    pub promise: Promised,
    /// The name of the team's target, or the pull request that waits.
    pub target: String,
    pub since: u64,
    pub due: u64,
    /// When it was flagged as at risk.
    pub flagged: Option<u64>,
    /// When it was missed.
    pub missed: Option<u64>,
    /// When what was promised happened.
    pub kept: Option<u64>,
}
impl Record for Watch {
    const TABLE: &'static str = "ticket_watch";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), slot(self.promise, &self.target))
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // Only what needs someone now, the most pressing first.
        if self.kept.is_none() && self.flagged.is_some() {
            vec![index("flagged", (&self.team, self.due))]
        } else {
            vec![]
        }
    }
}
/// A ticket has one promise of each kind, but one for each pull request that waits.
fn slot(p: Promised, target: &str) -> String {
    match p {
        Promised::Answer => "answer".into(),
        Promised::Resolve => "resolve".into(),
        Promised::Review => format!("review {target}"),
    }
}
crate::events! {
    AtRisk "ticket.at_risk" "A ticket is close to missing a target of its team." { ticket: String, promise: Promised, due: u64 }
    Late "ticket.late" "A ticket missed a target of its team." { ticket: String, promise: Promised, due: u64 }
    ReviewWaits "ticket.review_waits" "The pull request of a ticket has waited on others for longer than its team wants." { ticket: String, pull: String }
    Kept "ticket.promise_kept" "What a ticket was flagged for happened, or is not wanted any more." { ticket: String, promise: Promised, target: String }
}

/// Looks again at what a ticket was promised, after it was made or something about it changed.
pub fn set(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    if t.temporary_until.is_some() {
        return Ok(());
    }
    let flow = Flow::of(tx, &t.team)?;
    let fits = |x: &&crate::flow::Target| {
        t.priority <= x.priority
            && x.kind.as_ref().is_none_or(|k| *k == t.kind)
            && x.label.as_ref().is_none_or(|l| t.labels.contains(l))
    };
    for promise in [Promised::Answer, Promised::Resolve] {
        // The first that says something about this is the one that counts.
        let found = flow.targets.iter().filter(fits).find_map(|x| {
            let hours = if promise == Promised::Answer { x.answer_hours } else { x.resolve_hours };
            Some((x.name.clone(), u64::from(hours?) * HOUR))
        });
        let old = tx.get::<Watch>(&(t.id.clone(), slot(promise, "")))?;
        match (old, found) {
            (Some(o), _) if o.kept.is_some() && !(promise == Promised::Resolve && !t.category.is_closed()) => {}
            (None, _) if t.category.is_closed() => {}
            (Some(o), None) => {
                tx.remove(&o)?;
                lifted(tx, &o)?;
            }
            (None, None) => {}
            (old, Some((target, length))) => {
                let since = old.as_ref().map_or(t.created_at, |o| if o.kept.is_some() { tx.now() } else { o.since });
                let due = since + length;
                if old.as_ref().is_some_and(|o| o.kept.is_none() && (o.due, &o.target) == (due, &target)) {
                    continue;
                }
                // Counted anew, and told again if that is missed too.
                if let Some(o) = old.filter(|o| o.kept.is_none()) {
                    lifted(tx, &o)?;
                }
                put(
                    tx,
                    Watch {
                        ticket: t.id.clone(),
                        team: t.team.clone(),
                        promise,
                        target,
                        since,
                        due,
                        flagged: None,
                        missed: None,
                        kept: None,
                    },
                )?;
            }
        }
    }
    Ok(())
}
fn put(tx: &mut Tx, w: Watch) -> Result<(), Fault> {
    tx.put(&w)?;
    let (ticket, slot) = w.key();
    // Now, if its time to be flagged is already past.
    let first = target::next(w.since, w.due, tx.now()).unwrap_or(tx.now());
    tx.at("tickets.target", &w.scope(), json!({ "ticket": ticket, "slot": slot, "due": w.due }), first)?;
    Ok(())
}
fn keep(tx: &mut Tx, ticket: &str, slot: String) -> Result<(), Fault> {
    if let Some(mut w) = tx.get::<Watch>(&(ticket.to_owned(), slot))?.filter(|w| w.kept.is_none()) {
        w.kept = Some(tx.now());
        // It may be over before the timer rang.
        w.missed = w.missed.or((w.due < tx.now()).then_some(w.due));
        tx.put(&w)?;
        lifted(tx, &w)?;
    }
    Ok(())
}
/// Whoever was told that it needs someone does not have to do anything any more.
fn lifted(tx: &mut Tx, w: &Watch) -> Result<(), Fault> {
    if w.flagged.is_none() {
        return Ok(());
    }
    let e = Kept { ticket: w.ticket.clone(), promise: w.promise, target: w.target.clone() };
    tx.emit(&w.scope(), &format!("ticket:{}", w.ticket), &e)
}
/// Someone responded to a ticket. Counts when they are of the team.
pub fn answered(tx: &mut Tx, t: &Ticket, by: &Actor) -> Result<(), Fault> {
    // Teams without targets are not slowed down by them.
    if by.member.is_empty() || Flow::of(tx, &t.team)?.targets.is_empty() || tx.level_for(by, &t.scope())? < Level::Write
    {
        return Ok(());
    }
    tx.as_system("an answer is an answer, whoever may change the record of it", |tx| {
        keep(tx, &t.id, slot(Promised::Answer, ""))
    })
}
/// A ticket was closed or opened again.
pub fn moved(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    tx.as_system("what was promised follows from what happens to the ticket", |tx| {
        if t.category.is_closed() {
            keep(tx, &t.id, slot(Promised::Resolve, ""))?;
            // Closing it is an answer too.
            keep(tx, &t.id, slot(Promised::Answer, ""))
        } else {
            set(tx, t)
        }
    })
}
/// A pull request that closes this ticket began to wait on others, or no longer does.
pub fn review(tx: &mut Tx, t: &Ticket, pull: &Pull) -> Result<(), Fault> {
    let key = (t.id.clone(), slot(Promised::Review, &pull.id));
    let old = tx.get::<Watch>(&key)?;
    let hours = Flow::of(tx, &t.team)?.review_hours;
    match (pull.waiting_since, hours) {
        (Some(since), Some(hours)) if !t.category.is_closed() => {
            let due = since + u64::from(hours) * HOUR;
            if old.as_ref().is_some_and(|o| (o.since, o.due) == (since, due) && o.kept.is_none()) {
                return Ok(());
            }
            let w = Watch {
                ticket: t.id.clone(),
                team: t.team.clone(),
                promise: Promised::Review,
                target: pull.id.clone(),
                since,
                due,
                flagged: None,
                missed: None,
                kept: None,
            };
            put(tx, w)
        }
        // The team no longer wants to know.
        (Some(_), None) => match old.filter(|o| o.kept.is_none()) {
            Some(o) => {
                tx.remove(&o)?;
                lifted(tx, &o)
            }
            None => Ok(()),
        },
        _ => keep(tx, &t.id, key.1),
    }
}

/// Rings when a promise is at risk, and again when it is missed.
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let word = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
    let Some(mut w) = tx.get::<Watch>(&(word("ticket"), word("slot")))? else { return Ok(()) };
    // Kept, or changed since, which set a timer of its own.
    if w.kept.is_some() || payload["due"] != json!(w.due) {
        return Ok(());
    }
    let Some(t) = tx.get::<Ticket>(&w.ticket)? else { return tx.remove(&w) };
    let stage = target::stage(w.since, w.due, tx.now());
    if stage >= Stage::AtRisk && w.flagged.is_none() {
        w.flagged = Some(tx.now());
        if w.promise == Promised::Review {
            // Waiting is flagged once it was too long, and not before.
        } else if stage == Stage::AtRisk {
            tx.emit(&t.scope(), &t.subject(), &AtRisk { ticket: t.id.clone(), promise: w.promise, due: w.due })?;
        }
    }
    if stage == Stage::Late && w.missed.is_none() {
        w.missed = Some(tx.now());
        if w.promise == Promised::Review {
            tx.emit(&t.scope(), &t.subject(), &ReviewWaits { ticket: t.id.clone(), pull: w.target.clone() })?;
        } else {
            tx.emit(&t.scope(), &t.subject(), &Late { ticket: t.id.clone(), promise: w.promise, due: w.due })?;
        }
    }
    tx.put(&w)?;
    if let Some(at) = target::next(w.since, w.due, tx.now()) {
        tx.at("tickets.target", &w.scope(), payload.clone(), at)?;
    }
    Ok(())
}

/// A ticket that needs someone now, and why.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Flagged {
    pub ticket: Brief,
    pub promise: Promised,
    /// The name of the team's target, or the pull request that waits.
    pub target: String,
    pub due: u64,
    pub late: bool,
}
operation!(ListFlagged: WhichTeam => Vec<Flagged>, "tickets.flagged", "Needs someone now", "Tickets that are about to miss a target of the team or already did, and those whose pull request has waited on others for too long. The most pressing first.");
impl Query for ListFlagged {
    fn run(v: &View, i: WhichTeam) -> Result<Vec<Flagged>, Fault> {
        v.require(&Scope::team(&i.team), Level::Read)?;
        let mut out = Vec::new();
        for w in v.by::<Watch>("flagged", &(&i.team,), None, 200)?.items {
            let late = v.now() >= w.due;
            if w.promise == Promised::Review && !late {
                continue;
            }
            if let Some(t) = v.get::<Ticket>(&w.ticket)? {
                out.push(Flagged { ticket: t.brief(v.now()), promise: w.promise, target: w.target, due: w.due, late });
            }
        }
        Ok(out)
    }
}
/// The promises about one ticket, for its page.
pub fn of(v: &View, ticket: &str) -> Result<Vec<Watch>, Fault> {
    Ok(v.list::<Watch>(&(ticket,), None, 50)?.items)
}
