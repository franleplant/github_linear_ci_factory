//! What brought a fault to the people who depend on the code (TKT-10, CI-13): which version had it, which
//! change in that version is the likely one and why, and what someone said about it.
//!
//! What went out and what was in it is known to other areas, and comes from `crates/app`. That a change
//! is the likely one is a guess from words that it shares with the ticket. Whoever reads it decides.

use crate::model::Ticket;
use crate::operation;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Whether someone says that this merged pull request brought a fault, as far as the reader can see.
pub fn brought_a_fault(v: &View, pull: u64) -> Result<bool, Fault> {
    Ok(!v.by::<NamedCause>("pull", &(pull,), None, 1)?.items.is_empty())
}

/// Somebody said that this merged pull request brought what the ticket is about.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NamedCause {
    pub ticket: String,
    pub team: String,
    pub pull: u64,
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for NamedCause {
    const TABLE: &'static str = "ticket_cause";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("pull", (self.pull, u64::MAX - self.at))]
    }
}
crate::events! {
    CauseNamed "ticket.cause_named" "Someone said which merged pull request brought what a ticket is about, or that it was not that one." { ticket: String, pull: u64, brought: bool }
}

/// Critical code that a change touches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SuspectTouches {
    pub path: String,
    /// In the words of the repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
/// A merged pull request that may have brought it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Suspect {
    /// Such as `pull:12`.
    pub pull: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// Words that both the ticket, or a customer who reported it, and this change use, and that few of
    /// the other changes use. Empty if nothing points at this one.
    pub words: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub critical: Vec<SuspectTouches>,
    /// What its author assumed because nobody had said, and nobody confirmed since. What shares words with the
    /// ticket comes first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// Who merged it, or asked for it to merge by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub let_in_by: Option<Author>,
    /// When it merged. Milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merged_at: Option<u64>,
    /// The pull request that takes it back, or that did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revert: Option<String>,
    /// That one is merged.
    #[serde(default)]
    pub taken_back: bool,
    /// You may take it back with `pulls.revert`, and nobody has begun to.
    #[serde(default)]
    pub can_revert: bool,
}
/// The version that a deployment brought to people, or that was released. Without a `deployment` and a `release`, what
/// merged in the two weeks before, in a repository that is neither deployed nor released from here.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WentOut {
    pub repo: String,
    /// When people began to get it. Milliseconds since 1970.
    pub at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment: Option<String>,
    /// Where it was deployed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// You may roll the deployment back, and there is a version to go back to.
    #[serde(default)]
    pub can_go_back: bool,
    /// It went back already.
    #[serde(default)]
    pub went_back: bool,
    /// The release of this version, such as `v1.5.0`, and its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<String>,
    /// The likely ones first.
    pub changes: Vec<Suspect>,
}
/// What brought it, as someone said or as the pull request that took it back shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KnownCause {
    pub change: Suspect,
    /// Who said so. Absent if it follows from a pull request that takes the change back and closes the ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_by: Option<Author>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_at: Option<u64>,
}

/// Another change whose author assumed the same, and nobody confirmed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SameGuess {
    /// Such as `pull:12`.
    pub pull: String,
    pub title: String,
    pub by: Author,
    /// In the words of that change.
    pub assumed: String,
    /// It is merged. Otherwise it is still open.
    pub merged: bool,
}

/// The changes that rest on a guess, as far as the reader may see them.
#[derive(Default)]
pub struct Alike {
    pub seen: Vec<SameGuess>,
    /// There are others.
    pub more: bool,
}

/// What other areas know. Filled in by `crates/app`.
#[derive(Clone, Copy)]
pub struct Causes {
    /// What went out before this time, newest first, with the likely changes first.
    pub went_out: fn(&View, &Ticket, u64) -> Result<Vec<WentOut>, Fault>,
    /// A merged pull request that the reader may see.
    pub change: fn(&View, u64) -> Result<Option<Suspect>, Fault>,
    /// What a pull request that closes this ticket takes back.
    pub taken_back: fn(&View, &Ticket) -> Result<Option<u64>, Fault>,
    /// Changes that rest on the same guess as this one, as far as the reader may see them, and whether there are more.
    pub same_guess: fn(&View, u64) -> Result<Alike, Fault>,
    /// The tickets that are closed by what takes this pull request back.
    pub settled: fn(&View, u64) -> Result<Vec<String>, Fault>,
}

fn ticket(v: &View, id: &str) -> Result<Ticket, Fault> {
    v.get::<Ticket>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such ticket"))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CausesIn")]
pub struct CausesIn {
    pub ticket: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CausesOut")]
pub struct CausesOut {
    /// When it was first reported, by the ticket or by a customer. What went out later is left out.
    pub reported_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<KnownCause>,
    /// The last versions that reached people before then, newest first.
    pub went_out: Vec<WentOut>,
    /// You may say what brought it.
    pub can_name: bool,
}
operation!(MayHave: CausesIn => CausesOut, "tickets.causes", "What may have brought it", "For a bug, the versions that reached people shortly before it was reported, with their changes, or what merged in the two weeks before where nothing is deployed or released from here. Those that share words with the ticket come first, with the words. That is a guess: read the change before you take it back with `pulls.revert`.");
impl Query for MayHave {
    fn run(v: &View, i: CausesIn) -> Result<CausesOut, Fault> {
        let t = ticket(v, &i.ticket)?;
        let subject = t.subject();
        let asked = v.by::<crate::customers::CustomerRequest>("about", &(&subject,), None, 200)?.items;
        let reported_at = asked.iter().map(|r| r.at).chain([t.created_at]).min().unwrap_or(t.created_at);
        let can_name = v.level(&t.scope())? >= Level::Write;
        let Ok(others) = v.service::<Causes>() else {
            return Ok(CausesOut { reported_at, cause: None, went_out: vec![], can_name });
        };
        let named = v.get::<NamedCause>(&t.id)?;
        let cause = match (&named, (others.taken_back)(v, &t)?) {
            (Some(n), _) => (others.change)(v, n.pull)?.map(|change| KnownCause {
                change,
                said_by: Some(n.by.clone()),
                said_at: Some(n.at),
            }),
            (None, Some(pull)) => {
                (others.change)(v, pull)?.map(|change| KnownCause { change, said_by: None, said_at: None })
            }
            (None, None) => None,
        };
        Ok(CausesOut { reported_at, cause, went_out: (others.went_out)(v, &t, reported_at)?, can_name })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NameCauseIn")]
pub struct NameCauseIn {
    pub ticket: String,
    /// The number of the merged pull request.
    pub pull: u64,
    /// It was not that one after all. Takes back what was said.
    #[serde(default)]
    pub not: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NameCauseOut")]
pub struct NameCauseOut {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cause: Option<NamedCause>,
}
operation!(Name: NameCauseIn => NameCauseOut, "tickets.name_cause", "Say what brought it", "Says which merged pull request brought what a ticket is about. Both pages show it, and whoever made the change hears of it. It changes no code: use `pulls.revert` for that.");
impl Command for Name {
    fn run(tx: &mut Tx, i: NameCauseIn) -> Result<NameCauseOut, Fault> {
        let t = ticket(tx, &i.ticket)?;
        tx.require(&t.scope(), Level::Write)?;
        let before = tx.get::<NamedCause>(&t.id)?;
        if i.not {
            let Some(before) = before.filter(|b| b.pull == i.pull) else {
                return Err(Fault::conflict("Nobody said that this pull request brought it."));
            };
            tx.remove(&before)?;
        } else {
            let known = tx.service::<Causes>()?.change;
            if known(tx, i.pull)?.is_none() {
                return Err(Fault::not_found("such merged pull request"));
            }
            if before.as_ref().is_some_and(|b| b.pull == i.pull) {
                return Ok(NameCauseOut { cause: before });
            }
            if let Some(other) = &before {
                // It was not that one, then.
                let e = CauseNamed { ticket: t.id.clone(), pull: other.pull, brought: false };
                tx.emit(&t.scope(), &t.subject(), &e)?;
            }
            let (by, at) = (tx.actor().author(), tx.now());
            tx.put(&NamedCause { ticket: t.id.clone(), team: t.team.clone(), pull: i.pull, by, at })?;
        }
        let e = CauseNamed { ticket: t.id.clone(), pull: i.pull, brought: !i.not };
        tx.emit(&t.scope(), &t.subject(), &e)?;
        Ok(NameCauseOut { cause: tx.get::<NamedCause>(&t.id)? })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "BroughtByIn")]
pub struct BroughtByIn {
    /// The number of a pull request.
    pub pull: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "BroughtByOut")]
pub struct BroughtByOut {
    /// Such as `ticket:k3f9`, as far as you may see them.
    pub tickets: Vec<String>,
    /// Once something speaks against it, because it brought one of these or is being taken back: the other changes
    /// whose author assumed the same. They may be wrong in the same way.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub same_guess: Vec<SameGuess>,
    /// There are more of those that you cannot see. Nothing says so of what is in a private place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub same_guess_unseen: bool,
}
operation!(BroughtBy: BroughtByIn => BroughtByOut, "tickets.brought_by", "What a change brought", "The tickets whose cause is this merged pull request, as someone said or because taking it back closes them. Also names the other changes that rest on the same guess.");
impl Query for BroughtBy {
    fn run(v: &View, i: BroughtByIn) -> Result<BroughtByOut, Fault> {
        let mut all: Vec<String> =
            v.by::<NamedCause>("pull", &(i.pull,), None, 100)?.items.into_iter().map(|n| n.ticket).collect();
        let mut alike = Alike::default();
        if let Ok(others) = v.service::<Causes>() {
            for id in (others.settled)(v, i.pull)? {
                // Someone may have said that it was another one.
                if !all.contains(&id) && v.get::<NamedCause>(&id)?.is_none() {
                    all.push(id);
                }
            }
            let taken_back = (others.change)(v, i.pull)?.is_some_and(|c| c.revert.is_some());
            if taken_back || !all.is_empty() {
                alike = (others.same_guess)(v, i.pull)?;
            }
        }
        let mut tickets = Vec::new();
        for id in all {
            tickets.extend(v.get::<Ticket>(&id)?.map(|t| t.subject()));
        }
        Ok(BroughtByOut { tickets, same_guess: alike.seen, same_guess_unseen: alike.more })
    }
}
