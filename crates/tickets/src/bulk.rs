//! Many changes in one request that happens as a whole or not at all (TKT-22). Templates and
//! proposals are made of the same changes.

use crate::model::*;
use crate::operation;
use crate::ops::{self, CreateIn, Fields, LinkIn, LinkKind, PutOffIn, UpdateIn, briefs};
use crate::work::{self, CancelIn, ReopenIn, SetStatusIn};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A ticket to create as part of something larger.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct NewTicket {
    /// What to call it in the changes after this one, as `$name`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub title: String,
    #[serde(flatten)]
    pub set: Fields,
    /// The team of the request, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<String>,
    #[serde(default)]
    pub backlog: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub blocked_by: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
}
/// One change to tickets. Wherever a ticket is named, `$name` means one created earlier in the
/// same list.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    Create(Box<NewTicket>),
    Update(Box<UpdateIn>),
    Link(LinkIn),
    Unlink(LinkIn),
    PutOff(PutOffIn),
    SetStatus(SetStatusIn),
    Cancel(CancelIn),
    Reopen(ReopenIn),
}
impl Change {
    /// Every place where it names a ticket.
    fn tickets(&mut self) -> Vec<&mut String> {
        match self {
            Change::Create(c) => c.blocked_by.iter_mut().chain(c.parent.as_mut()).collect(),
            Change::Update(u) => vec![&mut u.ticket],
            Change::Link(l) | Change::Unlink(l) => {
                let mut all = vec![&mut l.ticket];
                if !matches!(l.kind, LinkKind::PullRequest | LinkKind::Run | LinkKind::Decision) {
                    all.push(&mut l.other);
                }
                all
            }
            Change::PutOff(p) => vec![&mut p.ticket],
            Change::SetStatus(s) => vec![&mut s.ticket],
            Change::Cancel(c) => vec![&mut c.ticket],
            Change::Reopen(r) => vec![&mut r.ticket],
        }
    }
}
const MOST: usize = 500;

/// Finds mistakes that need no look at any ticket: names used before they exist, or twice.
pub fn check(changes: &[Change]) -> Result<(), Fault> {
    if changes.is_empty() || changes.len() > MOST {
        return Err(Fault::invalid(format!("Send from 1 to {MOST} changes at once.")));
    }
    let mut names = Vec::new();
    for (i, c) in changes.iter().enumerate() {
        let mut c = c.clone();
        for t in c.tickets() {
            if let Some(name) = t.strip_prefix('$').filter(|n| !names.iter().any(|x| x == n)) {
                return Err(Fault::invalid(format!(
                    "Change {} names ${name}, which no change before it creates. Create it first.",
                    i + 1
                )));
            }
        }
        if let Change::Create(new) = c
            && let Some(name) = new.name
        {
            if names.contains(&name) {
                return Err(Fault::invalid(format!("Two changes create a ticket called {name}. Rename one.")));
            }
            names.push(name);
        }
    }
    Ok(())
}

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
pub struct Applied {
    /// Every ticket that was created or changed, as it is now, in the order of the changes.
    pub tickets: Vec<Brief>,
    /// The identifiers of the tickets that were given a name.
    pub names: BTreeMap<String, String>,
}
/// Carries the changes out in order. The first that is refused stops everything, and the refusal
/// says which one it was.
pub fn apply(tx: &mut Tx, team: Option<&String>, changes: Vec<Change>) -> Result<Applied, Fault> {
    check(&changes)?;
    let mut names = BTreeMap::<String, String>::new();
    let mut touched = Vec::<String>::new();
    for (i, mut change) in changes.into_iter().enumerate() {
        for t in change.tickets() {
            if let Some(id) = t.strip_prefix('$').and_then(|n| names.get(n)) {
                t.clone_from(id);
            }
        }
        let name = if let Change::Create(c) = &change { c.name.clone() } else { None };
        // An update says which ticket it is, because whoever chose them in a list does not count them.
        let to =
            if matches!(change, Change::Create(_)) { None } else { change.tickets().first().map(|t| (*t).clone()) };
        let id = one(tx, team, change).map_err(|e| numbered(i + 1, to, e))?;
        if let Some(name) = name {
            names.insert(name, id.clone());
        }
        if !touched.contains(&id) {
            touched.push(id);
        }
    }
    Ok(Applied { tickets: briefs(tx, touched)?, names })
}
fn numbered(n: usize, to: Option<String>, e: Fault) -> Fault {
    match e {
        Fault::Refused(mut r) => {
            let to = to.map(|t| format!(", to {t}")).unwrap_or_default();
            r.message = format!("Change {n}{to}: {} Nothing was changed.", r.message);
            Fault::Refused(r)
        }
        other => other,
    }
}
fn one(tx: &mut Tx, team: Option<&String>, change: Change) -> Result<String, Fault> {
    Ok(match change {
        Change::Create(c) => {
            let team = c.team.or_else(|| team.cloned());
            let team = team.ok_or_else(|| Fault::invalid("Say which team the new ticket is for."))?;
            tx.require(&Scope::team(&team), Level::Write)?;
            let new = CreateIn {
                team,
                title: c.title,
                set: c.set,
                backlog: c.backlog,
                blocked_by: c.blocked_by,
                parent: c.parent,
                found_while: None,
                // A plan is not something found along the way.
                unrelated: true,
                temporary_hours: None,
            };
            ops::create_whole(tx, new)?.id
        }
        Change::Update(u) => ops::update(tx, *u)?.id,
        Change::Link(l) => {
            let id = l.ticket.clone();
            ops::link(tx, l)?;
            id
        }
        Change::Unlink(l) => {
            let id = l.ticket.clone();
            ops::unlink(tx, l)?;
            id
        }
        Change::PutOff(p) => ops::put_off(tx, p)?.id,
        Change::SetStatus(s) => work::set_status(tx, s)?.id,
        Change::Cancel(c) => work::cancel(tx, c)?.id,
        Change::Reopen(r) => work::reopen(tx, r)?.id,
    })
}

operation!(Apply: ApplyIn => Applied, "tickets.apply", "Change many tickets", "Creates, edits and links up to 500 tickets in one request. Either all of it happens or none of it. Give a new ticket a name to link others to it, as $name.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ApplyIn {
    /// Where new tickets go that do not say otherwise.
    #[serde(default)]
    pub team: Option<String>,
    /// In order. A change can name tickets that those before it create.
    pub changes: Vec<Change>,
}
impl Command for Apply {
    fn run(tx: &mut Tx, i: ApplyIn) -> Result<Applied, Fault> {
        apply(tx, i.team.as_ref(), i.changes)
    }
}
