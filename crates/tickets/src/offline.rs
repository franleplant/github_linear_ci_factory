//! Tickets for a clone with no connection, and bringing back what was changed there (TKT-21).
//!
//! A clone remembers the log position it was last brought up to. An edit says which position it was
//! made at. A field nobody changed since then takes the edit. A field someone did change keeps what
//! it says, and the edit is kept beside it as a conflict for someone to settle.

use crate::life::mine;
use crate::model::*;
use crate::operation;
use crate::ops::{self, Changed, CreateIn, Fields, LinkIn, LinkKind, UpdateIn};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::tickets::{Combine, combine};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

operation!(Pull: PullIn => Pulled, "tickets.pull", "Get tickets for offline use", "Every ticket of a team with its links, or only what changed since you last asked. Keep `position` and send it next time, and with edits made in between.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PullIn {
    pub team: String,
    /// Only tickets for this repository.
    #[serde(default)]
    pub repository: Option<String>,
    /// From the last answer. Leave it out to get everything.
    #[serde(default)]
    pub since: Option<u64>,
    /// From the last answer, if it said that there is more.
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Copied {
    pub ticket: Ticket,
    pub blocked_by: Vec<String>,
    /// Links that hold nothing up: the kind, and the other ticket.
    pub relations: Vec<(RelationKind, String)>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Pulled {
    pub tickets: Vec<Copied>,
    /// Tickets to forget: removed, moved to another team, or no longer yours to see.
    pub gone: Vec<String>,
    /// Send this as `since` next time. When fetching in pages, keep the one from the first page.
    pub position: u64,
    /// There is more. Ask again with this as `after`, or if it is `now`, with `position` as `since`.
    pub next: Option<String>,
}
fn copy(v: &View, ticket: Ticket) -> Result<Copied, Fault> {
    let blocked_by = v.list::<Block>(&(&ticket.id,), None, 1000)?.items.into_iter().map(|b| b.blocker).collect();
    let relations = v.list::<Relation>(&(&ticket.id,), None, 1000)?.items;
    Ok(Copied { blocked_by, relations: relations.into_iter().map(|r| (r.kind, r.other)).collect(), ticket })
}
impl Query for Pull {
    fn run(v: &View, i: PullIn) -> Result<Pulled, Fault> {
        const PAGE: usize = 200;
        v.require(&Scope::team(&i.team), Level::Read)?;
        let wanted = |t: &Ticket| {
            t.team == i.team
                && t.temporary_until.is_none()
                && i.repository.as_ref().is_none_or(|r| t.repositories.contains(r))
        };
        let mut out = Pulled { tickets: vec![], gone: vec![], position: v.position()?, next: None };
        let Some(since) = i.since else {
            // Open ones, and then the closed ones.
            let (closed, after) = match i.after.as_deref() {
                Some(a) => match a.strip_prefix('c') {
                    Some(rest) => (true, Some(rest).filter(|a| !a.is_empty())),
                    None => (false, a.strip_prefix('o').filter(|a| !a.is_empty())),
                },
                None => (false, None),
            };
            let page = v.by::<Ticket>("listed", &(&i.team, closed), after, PAGE)?;
            for t in page.items.into_iter().filter(wanted) {
                out.tickets.push(copy(v, t.at(v.now()))?);
            }
            out.next = match (page.next, closed) {
                (Some(n), _) => Some(format!("{}{n}", if closed { 'c' } else { 'o' })),
                (None, false) => Some("c".into()),
                (None, true) => None,
            };
            return Ok(out);
        };
        let (events, upto) = v.events(since, 2000)?;
        let mut ids = BTreeSet::new();
        for e in &events {
            ids.extend(e.event.subject.strip_prefix("ticket:").map(str::to_owned));
        }
        for id in ids {
            match v.get::<Ticket>(&id)?.filter(|t| wanted(t)) {
                Some(t) => out.tickets.push(copy(v, t.at(v.now()))?),
                None => out.gone.push(id),
            }
        }
        out.next = (upto < out.position).then(|| "now".into());
        out.position = upto;
        Ok(out)
    }
}

/// Something done to a ticket without a connection.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Edit {
    /// A ticket created there. `ticket` is the identifier it was given, which it keeps: 10 to 26
    /// letters and digits, made at random.
    Create {
        ticket: String,
        new: Box<CreateIn>,
    },
    /// Fields that were changed, from the copy as it was at `position`.
    Update {
        change: Box<UpdateIn>,
    },
    Link {
        link: LinkIn,
    },
    Unlink {
        link: LinkIn,
    },
}
/// An edit that could not be combined with what others did meanwhile. Neither is lost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Conflict {
    pub id: String,
    pub ticket: String,
    pub team: String,
    /// The field, or `link` for a link that would close a circle.
    pub field: String,
    /// What the edit made offline says.
    pub theirs: Value,
    /// Who made it.
    pub by: Author,
    pub at: u64,
    /// Why it was held back.
    pub why: String,
    pub origin: Origin,
}
impl Record for Conflict {
    const TABLE: &'static str = "ticket_conflict";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("team", (&self.team, self.at)), index("ticket", (&self.ticket, self.at))]
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

operation!(Sync: SyncIn => Synced, "tickets.sync", "Send offline edits", "Brings in what was done to tickets without a connection. Edits to different fields combine. An edit to a field that someone else changed meanwhile, or a link that would close a circle, is kept as a conflict to settle.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SyncIn {
    /// The log position the copy was up to when the edits were made.
    pub position: u64,
    /// Log positions of your own earlier syncs since then, so that they do not count as changes by
    /// someone else.
    #[serde(default)]
    pub own: Vec<u64>,
    /// In the order they were made. 500 at most.
    pub edits: Vec<Edit>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Synced {
    /// How many edits were taken in full.
    pub taken: usize,
    pub conflicts: Vec<Conflict>,
    /// Edits that were refused for another reason, such as a ticket that is gone. The number of
    /// the edit, from 1, and why.
    pub refused: Vec<(usize, String)>,
}
impl Command for Sync {
    fn run(tx: &mut Tx, i: SyncIn) -> Result<Synced, Fault> {
        if i.edits.len() > 500 {
            return Err(Fault::invalid("Send at most 500 edits at once."));
        }
        let mut out = Synced { taken: 0, conflicts: vec![], refused: vec![] };
        // What these edits change themselves is not a change by someone else.
        let mut own = BTreeSet::<(String, String)>::new();
        for (n, e) in i.edits.into_iter().enumerate() {
            let before = out.conflicts.len();
            match one(tx, (i.position, &i.own), e, &mut own, &mut out.conflicts) {
                Ok(()) if out.conflicts.len() == before => out.taken += 1,
                Ok(()) => {}
                Err(Fault::Refused(r)) => out.refused.push((n + 1, r.message)),
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}
fn one(
    tx: &mut Tx,
    since: (u64, &[u64]),
    e: Edit,
    own: &mut BTreeSet<(String, String)>,
    conflicts: &mut Vec<Conflict>,
) -> Result<(), Fault> {
    match e {
        Edit::Create { ticket, new } => {
            let fits = (10..=26).contains(&ticket.len())
                && ticket.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
            if !fits {
                return Err(Fault::invalid(
                    "A ticket created offline needs an identifier of 10 to 26 letters and digits.",
                ));
            }
            if tx.is_taken::<Ticket>(&ticket)? {
                return Err(Fault::conflict(
                    "There is already a ticket with this identifier. Create it with another one, or change the one that is there.",
                ));
            }
            // Links can close a circle with what others linked meanwhile, so they come after.
            let mut new = *new;
            let team = Scope::team(&new.team);
            tx.require(&team, Level::Write)?;
            let (blocked_by, parent) = (std::mem::take(&mut new.blocked_by), new.parent.take());
            new.unrelated = true;
            // Checked before anything is saved, so that a refusal leaves nothing behind.
            ops::create_as(tx, new, true, Some(ticket.clone()))?;
            let link = |kind, other| LinkIn { ticket: ticket.clone(), kind, other, epoch: None };
            // The ticket is there from here on, so a link that is refused for any reason is kept.
            let links = blocked_by.into_iter().map(|b| link(LinkKind::BlockedBy, b));
            for link in links.chain(parent.map(|p| link(LinkKind::ChildOf, p))) {
                if let Err(e) = ops::link(tx, link.clone()) {
                    let Fault::Refused(r) = e else { return Err(e) };
                    let t = mine(tx, &ticket)?;
                    conflicts.push(hold_back(tx, &t, "link".into(), serde_json::to_value(&link)?, r.message)?);
                }
            }
            own.insert((ticket, "*".into()));
            Ok(())
        }
        Edit::Update { change } => fields(tx, since, *change, own, conflicts),
        Edit::Link { link } => match ops::link(tx, link.clone()) {
            // `link` looks for circles before it saves anything.
            Err(Fault::Refused(r)) if r.code == RefusalCode::Conflict => {
                let t = mine(tx, &link.ticket)?;
                conflicts.push(hold_back(tx, &t, "link".into(), serde_json::to_value(&link)?, r.message)?);
                Ok(())
            }
            other => other.map(|_| ()),
        },
        Edit::Unlink { link } => ops::unlink(tx, link).map(|_| ()),
    }
}
fn fields(
    tx: &mut Tx,
    (position, sent): (u64, &[u64]),
    change: UpdateIn,
    own: &mut BTreeSet<(String, String)>,
    conflicts: &mut Vec<Conflict>,
) -> Result<(), Fault> {
    let t = mine(tx, &change.ticket)?;
    let now = serde_json::to_value(&t)?;
    let mut given = Map::new();
    if let Some(title) = change.title {
        given.insert("title".into(), title.into());
    }
    let mut set = serde_json::to_value(&change.set)?;
    // A team's own fields are fields too, each for itself.
    if let Some(Value::Object(custom)) = set.as_object_mut().and_then(|o| o.remove("fields")) {
        given.extend(custom.into_iter().map(|(k, v)| (format!("fields.{k}"), v)));
    }
    given.extend(set.as_object_mut().map(std::mem::take).unwrap_or_default());
    given.extend(change.clear.into_iter().map(|c| (c, Value::Null)));

    let mut good = BTreeMap::new();
    for (name, v) in given {
        let has = match name.strip_prefix("fields.") {
            Some(k) => &now["fields"][k],
            None => &now[&name],
        };
        let is_same = if name == "criteria" {
            v.as_array().is_some_and(|new| {
                let old = t.criteria.iter().map(|c| c.text.as_str());
                new.iter().filter_map(Value::as_str).eq(old)
            })
        } else {
            *has == v
        };
        let mine = own.contains(&(t.id.clone(), name.clone())) || own.contains(&(t.id.clone(), "*".into()));
        let changed_at = t.changed.get(&name).copied().unwrap_or(t.created_seq);
        let changed_at = if mine || sent.contains(&changed_at) { 0 } else { changed_at };
        match combine(position, changed_at, is_same) {
            Combine::Take => {
                good.insert(name, v);
            }
            Combine::Nothing => {}
            Combine::Conflict => {
                let why = "Someone else changed this field while you were offline.".to_owned();
                conflicts.push(hold_back(tx, &t, name, v, why)?);
            }
        }
    }
    if good.is_empty() {
        return Ok(());
    }
    own.extend(good.keys().map(|name| (t.id.clone(), name.clone())));
    ops::update(tx, as_update(&t.id, good)?)?;
    Ok(())
}
/// Turns field names and values back into an edit.
fn as_update(ticket: &str, given: BTreeMap<String, Value>) -> Result<UpdateIn, Fault> {
    let (mut set, mut custom, mut clear) = (Map::new(), BTreeMap::new(), Vec::new());
    for (name, v) in given {
        match name.strip_prefix("fields.") {
            Some(k) => {
                custom.insert(k.to_owned(), v);
            }
            None if v.is_null() => clear.push(name),
            None => {
                set.insert(name, v);
            }
        }
    }
    let title = set.remove("title").and_then(|t| Some(t.as_str()?.to_owned()));
    let mut set: Fields = serde_json::from_value(Value::Object(set))
        .map_err(|e| Fault::invalid(format!("This edit does not make sense: {e}.")))?;
    set.fields = (!custom.is_empty()).then_some(custom);
    Ok(UpdateIn { ticket: ticket.into(), title, set, clear })
}
fn hold_back(tx: &mut Tx, t: &Ticket, field: String, theirs: Value, why: String) -> Result<Conflict, Fault> {
    let c = Conflict {
        id: tx.new_id()[..10].to_owned(),
        ticket: t.id.clone(),
        team: t.team.clone(),
        origin: tx.origin(&t.scope(), &[&theirs.to_string()], None)?,
        field,
        theirs,
        by: tx.actor().author(),
        at: tx.now(),
        why,
    };
    tx.put(&c)?;
    let e = said::ConflictFound { ticket: t.id.clone(), conflict: c.id.clone(), field: c.field.clone() };
    tx.emit(&t.scope(), &t.subject(), &e)?;
    Ok(c)
}

operation!(List: ListIn => Page<Conflict>, "tickets.conflicts", "Conflicts", "Edits made offline that could not be combined with what others did, oldest first. Nothing of them is lost.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub ticket: Option<String>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Conflict>, Fault> {
        match (&i.ticket, &i.team) {
            (Some(t), _) => v.by::<Conflict>("ticket", &(t,), i.after.as_deref(), 100),
            (None, Some(team)) => v.by::<Conflict>("team", &(team,), i.after.as_deref(), 100),
            (None, None) => Err(Fault::invalid("Name a team or a ticket.")),
        }
    }
}

operation!(Settle: SettleIn => Changed, "tickets.settle_conflict", "Settle conflict", "Decides an edit made offline: take it, or keep what the ticket says now.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettleIn {
    pub conflict: String,
    /// Take the edit. Otherwise the ticket stays as it is.
    pub take: bool,
}
impl Command for Settle {
    fn run(tx: &mut Tx, i: SettleIn) -> Result<Changed, Fault> {
        let c = tx.get::<Conflict>(&i.conflict)?.ok_or_else(|| Fault::not_found("such conflict"))?;
        let t = mine(tx, &c.ticket)?;
        if i.take && c.field == "link" {
            // Still refused if it would still close a circle.
            ops::link(tx, serde_json::from_value(c.theirs.clone())?)?;
        } else if i.take {
            ops::update(tx, as_update(&c.ticket, BTreeMap::from([(c.field.clone(), c.theirs.clone())]))?)?;
        }
        tx.remove(&c)?;
        let e = said::ConflictSettled { ticket: t.id.clone(), conflict: c.id, field: c.field, taken: i.take };
        tx.emit(&t.scope(), &t.subject(), &e)?;
        Ok(Changed {})
    }
}
