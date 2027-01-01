//! Work in progress that overlaps with other work, noticed before the two meet as a merge conflict
//! (TKT-25). It stops nobody. The rules are in `rules::overlap`.
//!
//! What changes the same code is worked out from the changes themselves by `crates/app`, which
//! reports it here. That two tickets ask for the same thing is a guess from their titles.

use crate::life;
use crate::model::*;
use crate::operation;
use crate::ops::{self, LinkIn, LinkKind, PutOffIn};
use crate::triage;
use kernel::record::index;
use kernel::*;
use rules::overlap::{self as rule, Common, Hears, Stand};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A change that is not merged: an open pull request, or a branch that somebody works on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Underway {
    /// `pull:12`, or `branch:REPOSITORY/NAME`.
    pub id: String,
    pub repo: String,
    pub head: String,
    /// What it is work on: its tickets, or itself, or the run that made it.
    pub sides: Vec<String>,
    pub by: Author,
    /// The files it changes.
    pub files: Vec<String>,
    pub at: u64,
}
impl Record for Underway {
    const TABLE: &'static str = "underway";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all: Vec<_> = self.files.iter().map(|f| index("file", (&self.repo, f))).collect();
        all.extend(self.sides.iter().map(|s| index("side", (s,))));
        all
    }
}
/// A branch that someone pushed for a ticket.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PushedBranch")]
pub struct Pushed {
    /// The id of its repository.
    pub repo: String,
    pub branch: String,
    /// Who pushed to it last.
    pub by: Author,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// The branches with work for a ticket that no pull request was opened for, as far as they can be
/// seen, the latest first.
pub fn pushed(v: &View, ticket: &str) -> Result<Vec<Pushed>, Fault> {
    let mut all = Vec::new();
    for u in v.by::<Underway>("side", &(ticket,), None, 50)?.items {
        if let Some((_, branch)) = u.id.strip_prefix("branch:").and_then(|n| n.split_once('/'))
            && !u.files.is_empty()
        {
            all.push(Pushed { branch: branch.to_owned(), repo: u.repo, by: u.by, at: u.at });
        }
    }
    all.sort_by(|a, b| (b.at, &a.branch).cmp(&(a.at, &b.branch)));
    Ok(all)
}
/// A place in the code that two changes both touch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SameCode {
    pub repo: String,
    pub path: String,
    /// The first and the last line, counted from 1, as they were before either change. Absent for
    /// a file that is new, gone or not text.
    pub from: Option<u32>,
    pub to: Option<u32>,
}
/// The same, with the changes it was found in.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct FoundIn {
    code: SameCode,
    changes: (String, String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SettledHow {
    /// Both go on.
    GoOn,
    /// The two tickets were linked, so whoever opens one sees the other.
    Link,
    /// One of them waits until a later time.
    PutOff,
    /// One of them goes in first. The pull requests of the other cannot merge before that.
    OneFirst,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OverlapSettled {
    pub how: SettledHow,
    pub by: Author,
    pub at: u64,
}
/// Two pieces of work that have something in common. Shown only through [`shown`], because each
/// side may be somewhere that others cannot see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Overlap {
    id: String,
    a: String,
    b: String,
    code: Vec<FoundIn>,
    /// How alike their titles are, in percent.
    asks: Option<u32>,
    at: u64,
    settled: Option<OverlapSettled>,
    /// What was there when it was settled, and when those involved were last told.
    settled_for: Option<Looked>,
    told_of: Option<Looked>,
    /// The side that lets the other go in first, if someone said so.
    #[serde(default)]
    waits: Option<String>,
    /// The side that was finished while the other, which seems to ask for the same, goes on.
    #[serde(default)]
    done: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Looked {
    code: BTreeSet<(String, String)>,
    asks: bool,
}
impl Record for Overlap {
    const TABLE: &'static str = "overlap";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("side", (&self.a, u64::MAX - self.at)), index("side", (&self.b, u64::MAX - self.at))];
        for (is_so, what) in [(self.meets(), CODE), (self.is_twice(), ASKS)] {
            if is_so {
                all.push(index(MEET, (what, u64::MAX - self.at)));
            }
        }
        all
    }
}
/// The index of overlaps that nobody has looked at and that a person hears of: two pull requests that
/// change the same lines, and two tickets with nearly the same title.
pub(crate) const MEET: &str = "overlaps for a person";
const CODE: &str = "code";
const ASKS: &str = "asks";
/// From here on two titles say the same in other words. Below it they often name two of a kind, such as
/// one page and the next, which those at work can tell apart by themselves.
pub const TWICE: u32 = 90;
fn sealed() -> Scope {
    Scope("overlap".into())
}
crate::events! {
    Found "overlap.found" "Two pieces of work in progress change the same code or seem to ask for the same thing. Those involved are told what they may know." { overlap: String, side: String }
    Settled "overlap.settled" "Someone involved looked at an overlap and said how both go on. `waited` is the side that had to wait before that." { overlap: String, how: SettledHow, waited: Option<String> }
}
impl Looked {
    fn all(&self) -> usize {
        self.code.len() + usize::from(self.asks)
    }
}
impl Overlap {
    fn subject(&self) -> String {
        format!("overlap:{}", self.id)
    }
    fn now(&self) -> Looked {
        let code = self.code.iter().map(|f| (f.code.repo.clone(), f.code.path.clone())).collect();
        Looked { code, asks: self.asks.is_some() }
    }
    /// Against what was looked at before, by the rule.
    fn against(&self, before: Option<&Looked>) -> Stand {
        let now = self.now();
        // One bit for each file. Beyond 63 files the last bit stands for the rest.
        let mut names: Vec<&(String, String)> = now.code.iter().collect();
        if let Some(b) = before {
            // Files that are new come first, so that none of them hides in the last bit.
            names.sort_by_key(|n| b.code.contains(*n));
            names.extend(b.code.iter().filter(|n| !now.code.contains(*n)));
        }
        let bits = |of: &Looked| {
            let has = |(i, n): (usize, &&(String, String))| if of.code.contains(*n) { 1u64 << i.min(63) } else { 0 };
            Common { code: names.iter().enumerate().map(has).fold(0, |a, b| a | b), asks: of.asks }
        };
        rule::stand(bits(&now), before.map(bits))
    }
    fn is_open(&self) -> bool {
        self.against(self.settled_for.as_ref()) == Stand::Open
    }
    /// Both are proposed, change the same lines, and nobody has said how they go on.
    fn meets(&self) -> bool {
        self.is_open() && self.code.iter().any(|f| pull_of(&f.changes.0).is_some() && pull_of(&f.changes.1).is_some())
    }
    fn is_twice(&self) -> bool {
        self.is_open() && self.done.is_none() && self.asks.is_some_and(|p| p >= TWICE)
    }
    fn other(&self, side: &str) -> &String {
        if self.a == side { &self.b } else { &self.a }
    }
}

/// The number of a pull request that stands for a change.
fn pull_of(change: &str) -> Option<u64> {
    change.strip_prefix("pull:")?.parse().ok()
}

const WHY: &str = "overlaps are worked out over everything, and each reader is shown what they may see";

/// What someone may know about a piece of work.
struct Side {
    title: String,
    place: Scope,
    holder: Option<String>,
    /// It is not over.
    open: bool,
}
fn side(v: &View, subject: &str) -> Result<Option<Side>, Fault> {
    let (kind, id) = subject.split_once(':').unwrap_or_default();
    Ok(match kind {
        "ticket" => v.get::<Ticket>(&id.to_owned())?.map(|t| {
            let t = t.at(v.now());
            Side {
                place: t.scope(),
                holder: t.hold.as_ref().map(|h| h.holder.clone()).or_else(|| t.assignee.clone()),
                open: !t.category.is_closed(),
                title: t.title,
            }
        }),
        "pull" => match (v.get::<Pull>(&id.to_owned())?, v.get::<Underway>(&subject.to_owned())?) {
            (Some(p), Some(u)) => Some(Side { title: p.title, place: p.scope, holder: Some(u.by.member), open: true }),
            _ => None,
        },
        _ => v.by::<Underway>("side", &(subject,), None, 1)?.items.pop().map(|u| Side {
            title: u.id.split_once('/').map_or_else(|| u.id.clone(), |(_, branch)| branch.to_owned()),
            place: Scope::repo(&u.repo),
            holder: Some(u.by.member),
            open: true,
        }),
    })
}
/// Whether not even that something is there may be said to those who cannot see it (TKT-25).
pub fn is_private(v: &View, place: &Scope) -> Result<bool, Fault> {
    v.as_system(WHY, |v| Ok(v.get::<Place>(&place.0)?.is_none_or(|p| p.visibility != Visibility::Organization)))
}

fn id_of(a: &str, b: &str) -> String {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    kernel::log::sha256_hex(format!("{a}\n{b}").as_bytes())[..16].to_owned()
}
/// The overlap of two pieces of work, new if there was none.
fn pair(tx: &Tx, a: &str, b: &str) -> Result<Overlap, Fault> {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    let id = id_of(a, b);
    Ok(tx.get::<Overlap>(&id)?.unwrap_or(Overlap {
        id,
        a: a.into(),
        b: b.into(),
        code: vec![],
        asks: None,
        at: tx.now(),
        settled: None,
        settled_for: None,
        told_of: None,
        waits: None,
        done: None,
    }))
}
/// Keeps it, and tells those involved if there is more than they know of.
fn keep(tx: &mut Tx, mut o: Overlap) -> Result<(), Fault> {
    let old = tx.get::<Overlap>(&o.id)?;
    if o.now().all() == 0 && o.settled.is_none() {
        return if old.is_some() { tx.remove(&o) } else { Ok(()) };
    }
    let news = o.against(o.settled_for.as_ref()) == Stand::Open && o.against(o.told_of.as_ref()) == Stand::Open;
    if news {
        let mut told = o.now();
        if let Some(before) = o.told_of.take() {
            told.code.extend(before.code);
            told.asks |= before.asks;
        }
        o.told_of = Some(told);
    }
    if old.as_ref() != Some(&o) {
        tx.put(&o)?;
    }
    if news {
        // Where nobody reads it. Each side is told by `crates/app` what it may know.
        for side in [&o.a, &o.b] {
            tx.emit(&sealed(), &o.subject(), &Found { overlap: o.id.clone(), side: side.clone() })?;
        }
    }
    Ok(())
}

/// The changes that touch one of the files of this one, other than those for the same work.
/// Reported by `crates/app` before it compares them.
pub fn underway(tx: &mut Tx, new: Underway) -> Result<Vec<Underway>, Fault> {
    tx.as_system(WHY, |tx| {
        let old = tx.get::<Underway>(&new.id)?;
        if old.as_ref() != Some(&new) {
            tx.put(&new)?;
        }
        let mut others = BTreeMap::new();
        for f in &new.files {
            for u in tx.by::<Underway>("file", &(&new.repo, f), None, usize::MAX)?.items {
                if u.id != new.id && !u.sides.iter().any(|s| new.sides.contains(s)) {
                    others.insert(u.id.clone(), u);
                }
            }
        }
        // What it had in common with those that no longer share a file is over.
        let mut sides: BTreeSet<&String> = new.sides.iter().collect();
        sides.extend(old.iter().flat_map(|o| &o.sides));
        for s in sides {
            for mut o in of_side(tx, s)? {
                let gone = |f: &FoundIn| {
                    let (x, y) = &f.changes;
                    let with = if *x == new.id { Some(y) } else { (*y == new.id).then_some(x) };
                    with.is_some_and(|w| !others.contains_key(w) || !new.sides.contains(s))
                };
                if o.code.iter().any(gone) {
                    o.code.retain(|f| !gone(f));
                    keep(tx, o)?;
                }
            }
        }
        Ok(others.into_values().collect())
    })
}
fn of_side(v: &View, side: &str) -> Result<Vec<Overlap>, Fault> {
    Ok(v.by::<Overlap>("side", &(side,), None, usize::MAX)?.items)
}
/// What two changes have in common, which takes the place of what they had before.
pub fn same_code(tx: &mut Tx, x: &Underway, y: &Underway, code: &[SameCode]) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        for a in &x.sides {
            for b in y.sides.iter().filter(|b| *b != a) {
                let mut o = pair(tx, a, b)?;
                let ours = |f: &FoundIn| {
                    (f.changes.0 == x.id && f.changes.1 == y.id) || (f.changes.0 == y.id && f.changes.1 == x.id)
                };
                o.code.retain(|f| !ours(f));
                let changes = (x.id.clone(), y.id.clone());
                o.code.extend(code.iter().map(|c| FoundIn { code: c.clone(), changes: changes.clone() }));
                keep(tx, o)?;
            }
        }
        Ok(())
    })
}
/// A change was merged or given up.
pub fn no_longer(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let Some(u) = tx.get::<Underway>(&id.to_owned())? else { return Ok(()) };
        tx.remove(&u)?;
        for s in &u.sides {
            let is_over = !s.starts_with("ticket:");
            for mut o in of_side(tx, s)? {
                o.code.retain(|f| f.changes.0 != id && f.changes.1 != id);
                if is_over { tx.remove(&o)? } else { keep(tx, o)? }
            }
        }
        Ok(())
    })
}

/// A ticket was begun, handed on, renamed or closed: looks for others in progress that seem to ask
/// for the same thing.
pub(crate) fn asks(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    /// As for suggesting that a new ticket is a duplicate.
    const SAME: u32 = 60;
    tx.as_system(WHY, |tx| {
        let me = t.subject();
        let mut alike = BTreeMap::new();
        if t.category.is_held() {
            for a in triage::alike_in_progress(tx, &t.title, &t.id, 10)? {
                // Also those of which one says "not": then the two that work on them have even more to talk about.
                if a.percent >= SAME && !belongs(tx, t, &a.ticket.id)? {
                    alike.insert(subject(&a.ticket.id), a.percent);
                }
            }
        }
        for mut o in of_side(tx, &me)? {
            let there = o.other(&me).clone();
            if t.category.is_closed() {
                // Whoever goes on with the same has to know now more than before.
                if t.category == Category::Done && o.asks.is_some() && o.done.is_none() && o.is_open() {
                    o.done = Some(me.clone());
                    o.code.clear();
                    tx.put(&o)?;
                    tx.emit(&sealed(), &o.subject(), &Found { overlap: o.id.clone(), side: there })?;
                } else {
                    tx.remove(&o)?;
                }
                continue;
            }
            match &o.done {
                // The other one was, and that stays so whatever is done here.
                Some(d) if *d == there && t.category.is_held() => continue,
                Some(_) => o.done = None,
                None => {}
            }
            let now = alike.remove(&there);
            if o.asks != now || tx.get::<Overlap>(&o.id)?.is_some_and(|old| old.done != o.done) {
                o.asks = now;
                keep(tx, o)?;
            }
        }
        for (other, percent) in alike {
            let mut o = pair(tx, &me, &other)?;
            o.asks = Some(percent);
            keep(tx, o)?;
        }
        Ok(())
    })
}
/// Another ticket with nearly the same title that `counts` and that nobody said is something else. Before one of
/// the two is begun this costs nothing, and afterwards both were done. In the same team, or in progress anywhere.
/// `known` is for all tickets of the team that are asked about at once.
pub fn same_as(
    v: &View,
    t: &Ticket,
    known: &triage::Known,
    counts: impl Fn(&Ticket) -> bool,
) -> Result<Option<Ticket>, Fault> {
    Ok(all_same_as(v, t, known, counts, 1)?.pop())
}
/// The first `most` of them.
pub(crate) fn all_same_as(
    v: &View,
    t: &Ticket,
    known: &triage::Known,
    counts: impl Fn(&Ticket) -> bool,
    most: usize,
) -> Result<Vec<Ticket>, Fault> {
    const LOOK: usize = 10;
    let mut out: Vec<Ticket> = Vec::new();
    let mut all = triage::alike_to(v, &t.team, &t.title, &t.id, LOOK, known)?;
    let elsewhere = "which there are, and each is then read as the reader";
    all.extend(v.as_system(elsewhere, |v| triage::alike_in_progress(v, &t.title, &t.id, LOOK))?);
    let same = |a: &triage::Alike| a.percent >= TWICE && !rules::fleet::differs(&t.title, &a.ticket.title);
    for a in all.into_iter().filter(same) {
        let Some(o) = v.get::<Ticket>(&a.ticket.id)?.map(|o| o.at(v.now())) else { continue };
        if o.category.is_closed() || !counts(&o) || belongs(v, t, &o.id)? {
            continue;
        }
        let id = id_of(&t.subject(), &o.subject());
        let settled = v.as_system(WHY, |v| Ok(v.get::<Overlap>(&id)?.is_some_and(|o| o.settled.is_some())))?;
        if !settled && out.iter().all(|x| x.id != o.id) {
            out.push(o);
        }
        if out.len() == most {
            break;
        }
    }
    Ok(out)
}
/// Someone has it.
pub fn is_taken(t: &Ticket) -> bool {
    t.hold.is_some() || t.assignee.is_some()
}
/// The two are linked already, so whoever works on one knows of the other.
fn belongs(v: &View, t: &Ticket, other: &str) -> Result<bool, Fault> {
    let o = v.get::<Ticket>(&other.to_owned())?;
    let family = t.parent.as_deref() == Some(other)
        || o.is_some_and(|o| o.parent.as_ref() == Some(&t.id) || (o.parent.is_some() && o.parent == t.parent));
    let waits = |a: &str, b: &str| Ok::<_, Fault>(v.get::<Block>(&(a.to_owned(), b.to_owned()))?.is_some());
    let mut linked = family || waits(&t.id, other)? || waits(other, &t.id)?;
    for (a, b) in [(t.id.as_str(), other), (other, t.id.as_str())] {
        linked |= v.list::<Relation>(&(a,), None, usize::MAX)?.items.iter().any(|r| r.other == b);
    }
    Ok(linked)
}

/// The other piece of work, as far as the reader may know it.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct OtherWork {
    /// Such as `ticket:k3f9`, `pull:12`, or `run:…`.
    pub subject: String,
    pub title: String,
    pub holder: Option<String>,
    /// What was last noted as done, if anything was.
    pub progress: Option<String>,
    pub noted_at: Option<u64>,
    /// Pull requests with its changes.
    pub pulls: Vec<String>,
    /// How many files it has changed so far.
    pub files: u32,
    /// It is done already, so this may be the same work a second time.
    pub done: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct OverlapOut {
    pub id: String,
    /// The piece of work that was asked about.
    pub this: String,
    pub other: OtherWork,
    /// Code that both change, by file. Worked out from the changes.
    pub code: Vec<SameCode>,
    /// How alike the titles are, in percent, if they seem to ask for the same thing. Only a suggestion.
    pub alike: Option<u32>,
    pub since: u64,
    /// Nobody has looked at it, or there is more than when someone did.
    pub open: bool,
    pub settled: Option<OverlapSettled>,
    /// The piece of work that lets the other go in first, if someone said so.
    pub waits: Option<String>,
    /// The reader can say how both go on.
    pub can_settle: bool,
}
fn done_so_far(v: &View, subject: &str, s: Side) -> Result<OtherWork, Fault> {
    let note = match subject.strip_prefix("ticket:") {
        Some(t) => v.list::<Note>(&(t,), None, 1)?.items.pop(),
        None => None,
    };
    let mut changes = v.by::<Underway>("side", &(subject,), None, 50)?.items;
    changes.retain(|c| !c.files.is_empty());
    let mut pulls: Vec<String> = changes.iter().filter(|c| c.id.starts_with("pull:")).map(|c| c.id.clone()).collect();
    if !s.open
        && let Some(t) = subject.strip_prefix("ticket:")
    {
        let merged =
            v.by::<Pull>("closes", &(t,), None, 20)?.items.into_iter().filter(|p| p.state == PullState::Merged);
        pulls = merged.map(|p| format!("pull:{}", p.id)).collect();
    }
    let files: BTreeSet<(&String, &String)> =
        changes.iter().flat_map(|c| c.files.iter().map(move |f| (&c.repo, f))).collect();
    Ok(OtherWork {
        subject: subject.into(),
        title: s.title,
        holder: s.holder,
        noted_at: note.as_ref().map(|n| n.at),
        progress: note.map(|n| n.progress).filter(|p| !p.is_empty()),
        files: u32::try_from(files.len()).unwrap_or(u32::MAX),
        pulls,
        done: !s.open,
    })
}
/// An overlap from one side, for whoever reads it: all of it, only that it is there, or nothing.
fn shown(v: &View, o: &Overlap, this: &str) -> Result<(Hears, Option<OverlapOut>), Fault> {
    let other = o.other(this).clone();
    let is_done = o.done.as_ref() == Some(&other);
    let Some(there) = v.as_system(WHY, |v| side(v, &other))?.filter(|s| s.open != is_done) else {
        return Ok((Hears::Nothing, None));
    };
    let seen = side(v, &other)?;
    let h = rule::hears(seen.is_some(), is_private(v, &there.place)?);
    let Some(s) = seen.filter(|_| h == Hears::Everything) else { return Ok((h, None)) };
    let mut code: Vec<SameCode> = Vec::new();
    for f in &o.code {
        if !code.contains(&f.code) && v.level(&Scope::repo(&f.code.repo))? >= Level::Read {
            code.push(f.code.clone());
        }
    }
    let mine = side(v, this)?;
    let writes = |s: Option<&Side>| s.map_or(Ok(false), |s| Ok::<_, Fault>(v.level(&s.place)? >= Level::Write));
    let can_settle = writes(mine.as_ref())? || writes(Some(&s))?;
    let out = OverlapOut {
        id: o.id.clone(),
        this: this.into(),
        other: done_so_far(v, &other, s)?,
        code,
        alike: o.asks,
        since: o.at,
        open: o.is_open(),
        settled: o.settled.clone(),
        waits: o.waits.clone(),
        can_settle,
    };
    Ok((h, Some(out)))
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Overlaps {
    /// Those that nobody has looked at come first.
    pub items: Vec<OverlapOut>,
    /// Other work that overlaps, in places the reader cannot see and that are not private.
    pub hidden: u32,
}
/// Everything that overlaps with a ticket, a pull request or a run.
pub fn overlaps(v: &View, about: &str) -> Result<Overlaps, Fault> {
    let mut out = Overlaps::default();
    if side(v, about)?.is_none() && !about.starts_with("pull:") {
        return Ok(out);
    }
    // A pull request for a ticket is a part of the work on that ticket.
    let of = v.get::<Underway>(&about.to_owned())?.map(|u| u.sides);
    for this in of.unwrap_or_else(|| vec![about.to_owned()]) {
        for o in v.as_system(WHY, |v| of_side(v, &this))? {
            if o.now().all() == 0 || o.done.as_ref() == Some(&this) {
                continue;
            }
            match shown(v, &o, &this)? {
                (_, Some(o)) => out.items.push(o),
                (Hears::ThatThereIsSome, None) => out.hidden += 1,
                _ => {}
            }
        }
    }
    out.items.sort_by_key(|o| (!o.open, u64::MAX - o.since));
    Ok(out)
}
/// Whether another change, in a place the reader cannot see and that is not private, has the same lines as this pull
/// request or seems to do the same, and nobody has said how both go on.
pub fn unseen(v: &View, pull: &str) -> Result<bool, Fault> {
    for this in v.get::<Underway>(&pull.to_owned())?.map(|u| u.sides).unwrap_or_default() {
        for o in v.as_system(WHY, |v| of_side(v, &this))? {
            let other = o.other(&this).clone();
            let counts = o.is_open()
                && o.done.as_ref() != Some(&this)
                && (!o.code.is_empty() || o.asks.is_some_and(|a| a >= TWICE));
            let proposed = |v: &View| {
                let all = v.by::<Underway>("side", &(&other,), None, 50)?.items;
                Ok(all.iter().any(|c| c.id.starts_with("pull:")))
            };
            if counts
                && matches!(shown(v, &o, &this)?, (Hears::ThatThereIsSome, None))
                && v.as_system("only that there is one", proposed)?
            {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OverlapsIn")]
pub struct ListIn {
    /// A ticket, pull request or run, such as `ticket:k3f9`.
    pub about: String,
}
operation!(List: ListIn => Overlaps, "overlaps.list", "Overlapping work", "Other work in progress that changes the same code as this, or seems to ask for the same thing, with who does it and what they have done so far.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Overlaps, Fault> {
        v.place_of(&i.about)?.ok_or_else(|| Fault::not_found("such work"))?;
        overlaps(v, &i.about)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OverlapSettleIn")]
pub struct SettleIn {
    pub overlap: String,
    pub how: SettledHow,
    /// Which of the two waits, for `put_off`.
    #[serde(default)]
    pub ticket: Option<String>,
    /// Until when it waits, in milliseconds since 1970, for `put_off`.
    #[serde(default)]
    pub until: Option<u64>,
    /// Which of the two lets the other go in first, such as `ticket:k3f9`, for `one_first`.
    #[serde(default)]
    pub waits: Option<String>,
    /// More overlaps to settle in the same way, such as when several changes go in one after the other.
    #[serde(default)]
    pub also: Vec<AlsoSettle>,
}
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct AlsoSettle {
    pub overlap: String,
    /// Which of these two waits, for `one_first`.
    #[serde(default)]
    pub waits: Option<String>,
}
operation!(Settle: SettleIn => OverlapOut, "overlaps.settle", "Settle an overlap", "Says how two pieces of work that overlap go on: both as they are, one of them in first, linked to each other, or one of them later. Whoever works on them is told. It is not raised again unless more overlaps.");
impl Command for Settle {
    fn run(tx: &mut Tx, mut i: SettleIn) -> Result<OverlapOut, Fault> {
        const MANY: usize = 500;
        if i.also.len() > MANY || (i.how == SettledHow::PutOff && !i.also.is_empty()) {
            return Err(Fault::invalid(format!("Settle at most {MANY} at once, and put tickets off one at a time.")));
        }
        for a in std::mem::take(&mut i.also) {
            Settle::one(
                tx,
                SettleIn { overlap: a.overlap, how: i.how, ticket: None, until: None, waits: a.waits, also: vec![] },
            )?;
        }
        Settle::one(tx, i)
    }
}
impl Settle {
    fn one(tx: &mut Tx, i: SettleIn) -> Result<OverlapOut, Fault> {
        let missing = || Fault::not_found("such overlap");
        let mut o = tx.as_system(WHY, |tx| tx.get::<Overlap>(&i.overlap))?.ok_or_else(missing)?;
        let this = if side(tx, &o.a)?.is_some() { o.a.clone() } else { o.b.clone() };
        let (_, out) = shown(tx, &o, &this)?;
        if side(tx, &this)?.is_none() {
            return Err(missing());
        }
        if !out.ok_or_else(missing)?.can_settle {
            return Err(Fault::refuse(
                op::RefusalCode::Forbidden,
                "Only someone who can change one of the two can say how they go on.",
            ));
        }
        let ids = (o.a.strip_prefix("ticket:"), o.b.strip_prefix("ticket:"));
        match i.how {
            SettledHow::GoOn => {}
            SettledHow::Link => {
                let (Some(a), Some(b)) = ids else {
                    return Err(Fault::invalid("Only two tickets can be linked. Say that both go on instead."));
                };
                let writes = tx.get::<Ticket>(&a.to_owned())?.map(|t| tx.level(&t.scope())).transpose()?;
                let (a, b) = if writes >= Some(Level::Write) { (a, b) } else { (b, a) };
                ops::link(tx, LinkIn { ticket: a.into(), kind: LinkKind::RelatedTo, other: b.into(), epoch: None })?;
            }
            SettledHow::PutOff => {
                let (Some(t), Some(until)) = (&i.ticket, i.until.filter(|u| *u > tx.now())) else {
                    return Err(Fault::invalid("Say which ticket waits, and until when."));
                };
                if ids.0 != Some(t) && ids.1 != Some(t) {
                    return Err(Fault::invalid("Only one of these two can be put off."));
                }
                rest(tx, t)?;
                ops::put_off(tx, PutOffIn { ticket: t.clone(), until: Some(until) })?;
            }
            SettledHow::OneFirst => {
                let waits = i.waits.as_ref().filter(|w| **w == o.a || **w == o.b);
                let waits = waits.ok_or_else(|| {
                    Fault::invalid(format!("Say in `waits` which of the two waits: {} or {}.", o.a, o.b))
                })?;
                let place = side(tx, waits)?.filter(|s| s.open).ok_or_else(missing)?.place;
                if tx.level(&place)? < Level::Write {
                    return Err(Fault::refuse(
                        op::RefusalCode::Forbidden,
                        "Only someone who can change a piece of work can let it wait. You can let yours wait.",
                    ));
                }
            }
        }
        // What the change above led to is part of it.
        o = tx.as_system(WHY, |tx| tx.get::<Overlap>(&i.overlap))?.unwrap_or(o);
        o.settled = Some(OverlapSettled { how: i.how, by: tx.actor().author(), at: tx.now() });
        o.settled_for = Some(o.now());
        let waited = std::mem::replace(&mut o.waits, i.waits.filter(|_| i.how == SettledHow::OneFirst));
        tx.as_system("they may change one of the two", |tx| {
            tx.put(&o)?;
            tx.emit(&sealed(), &o.subject(), &Settled { overlap: o.id.clone(), how: i.how, waited })
        })?;
        shown(tx, &o, &this)?.1.ok_or_else(missing)
    }
}
/// Whoever works on a ticket that has to wait stops, and gives it back.
fn rest(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let mut t = life::mine(tx, id)?;
    let Some(h) = t.hold.clone() else { return Ok(()) };
    let own = h.holder == tx.actor().member;
    life::may_move(tx, &t, own.then_some(h.epoch))?;
    let home = Some(t.home.clone()).filter(|h| !h.is_empty());
    life::enter(tx, &mut t, Category::NotStarted, Cause::HoldEnded, home)?;
    tx.emit(&t.scope(), &t.subject(), &said::Released { ticket: t.id.clone(), holder: h.holder })
}

/// Someone to tell about an overlap, and how much they may know.
pub struct ToTell {
    pub side: String,
    pub place: Scope,
    pub holder: String,
    pub everything: bool,
    pub code: bool,
    /// The other work is done already.
    pub done: bool,
}
/// Whoever works on one side of an overlap, unless they do the other work too. Called as the system.
pub fn to_tell(v: &View, overlap: &str, this: &str) -> Result<Option<ToTell>, Fault> {
    let Some(o) = v.get::<Overlap>(&overlap.to_owned())? else { return Ok(None) };
    if !o.is_open() {
        return Ok(None);
    }
    let (Some(here), Some(there)) = (side(v, this)?, side(v, o.other(this))?) else { return Ok(None) };
    let done = o.done.as_ref() == Some(o.other(this));
    let goes_on = here.open && there.open != done;
    let Some(holder) = here.holder.filter(|h| goes_on && there.holder.as_ref() != Some(h)) else {
        return Ok(None);
    };
    let may_read = v.level_for(&Actor::member(&holder, "system"), &there.place)? >= Level::Read;
    let h = rule::hears(may_read, is_private(v, &there.place)?);
    let everything = h == Hears::Everything;
    Ok((h != Hears::Nothing).then(|| ToTell {
        side: this.into(),
        place: here.place,
        holder,
        everything,
        code: !o.code.is_empty(),
        done,
    }))
}

/// How an overlap was settled, for one side of it.
pub struct Said {
    pub place: Scope,
    pub holder: Option<String>,
    pub how: SettledHow,
    /// This is the side that waits.
    pub waits: bool,
}
/// The two sides of an overlap that somebody settled. Called as the system.
pub fn said_of(v: &View, overlap: &str) -> Result<Vec<(String, Said)>, Fault> {
    let Some(o) = v.get::<Overlap>(&overlap.to_owned())? else { return Ok(vec![]) };
    let Some(how) = o.settled.as_ref().map(|s| s.how) else { return Ok(vec![]) };
    let mut all = Vec::new();
    for s in [&o.a, &o.b] {
        if let Some(it) = side(v, s)?.filter(|it| it.open) {
            let waits = o.waits.as_ref() == Some(s);
            all.push((s.clone(), Said { place: it.place, holder: it.holder, how, waits }));
        }
    }
    Ok(all)
}
/// The open pull requests of either side of an overlap: those that wait, and those that go first.
/// `waited` is asked about instead of who waits now, to end that. Called as the system.
pub fn in_order(v: &View, overlap: &str, waited: Option<&str>) -> Result<(Vec<u64>, Vec<u64>), Fault> {
    let Some(o) = v.get::<Overlap>(&overlap.to_owned())? else { return Ok(Default::default()) };
    let Some(waits) = waited.or(o.waits.as_deref()) else { return Ok(Default::default()) };
    let pulls = |side: &str| -> Result<Vec<u64>, Fault> {
        let all = v.by::<Underway>("side", &(side,), None, 50)?.items;
        Ok(all.iter().filter_map(|u| pull_of(&u.id)).collect())
    };
    Ok((pulls(waits)?, pulls(o.other(waits))?))
}
/// Overlaps of this change in which one side goes first. Called as the system.
pub fn ordered(v: &View, u: &Underway) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for s in &u.sides {
        all.extend(of_side(v, s)?.into_iter().filter(|o| o.waits.is_some()).map(|o| o.id));
    }
    Ok(all)
}

/// Two proposed changes to the same lines about which nobody has said anything yet. Whichever
/// merges second will not go together with the branch any more.
pub struct Meeting {
    pub id: String,
    pub at: u64,
    pub path: String,
    /// The one that was proposed first comes first.
    pub sides: [Meets; 2],
}
pub struct Meets {
    pub side: String,
    pub pull: u64,
    pub title: String,
    pub place: Scope,
    pub holder: Option<String>,
}
/// Those that the reader can see and settle, the latest first. What already waits for the other, or
/// is about to merge, needs nobody.
pub fn meeting(v: &View, most: usize) -> Result<Vec<Meeting>, Fault> {
    let mut all = Vec::new();
    for o in v.as_system(WHY, |v| v.by::<Overlap>(MEET, &(CODE,), None, most))?.items {
        let both = |f: &FoundIn| Some((pull_of(&f.changes.0)?, pull_of(&f.changes.1)?));
        let Some(((x, y), path)) = o.code.iter().find_map(|f| Some((both(f)?, f.code.path.clone()))) else {
            continue;
        };
        let Some(out) = shown(v, &o, &o.a)?.1.filter(|out| out.can_settle) else { continue };
        let mut sides = Vec::new();
        for pull in [x, y] {
            let id = format!("pull:{pull}");
            let (p, u) = (v.get::<Pull>(&pull.to_string())?, v.as_system(WHY, |v| v.get::<Underway>(&id))?);
            let Some((p, u)) = p.filter(|p| p.state == PullState::Open).zip(u) else { break };
            let side = if u.sides.contains(&o.a) { out.this.clone() } else { out.other.subject.clone() };
            sides.push((p.after, Meets { side, pull, title: p.title, place: p.scope, holder: Some(u.by.member) }));
        }
        sides.sort_by_key(|(_, m)| m.pull);
        let Ok([(a, first), (b, second)]) = <[_; 2]>::try_from(sides) else { continue };
        if !a.contains(&second.pull.to_string()) && !b.contains(&first.pull.to_string()) {
            all.push(Meeting { id: o.id, at: o.at, path, sides: [first, second] });
        }
    }
    Ok(all)
}
/// Pairs of tickets that different members work on and that have nearly the same title, as far as the
/// reader can see and settle them, the latest first.
pub fn twice(v: &View, most: usize) -> Result<Vec<(OverlapOut, Option<String>)>, Fault> {
    let mut all = Vec::new();
    for o in v.as_system(WHY, |v| v.by::<Overlap>(MEET, &(ASKS,), None, most))?.items {
        let mine = side(v, &o.a)?.and_then(|s| s.holder);
        let Some(out) = shown(v, &o, &o.a)?.1 else { continue };
        if out.can_settle && out.other.holder != mine {
            all.push((out, mine));
        }
    }
    Ok(all)
}
/// What is done already and seems to be the same as this ticket, which goes on.
pub fn done_twin(v: &View, ticket: &str) -> Result<Option<OverlapOut>, Fault> {
    Ok(overlaps(v, &subject(ticket))?.items.into_iter().find(|o| o.other.done && o.open))
}
/// An overlap in a few lines, for whoever begins or is at work.
pub fn in_words(o: &OverlapOut) -> String {
    let files: Vec<String> = o
        .code
        .iter()
        .take(10)
        .map(|c| match (c.from, c.to) {
            (Some(f), Some(t)) if f != t => format!("{} (lines {f} to {t})", c.path),
            (Some(f), _) => format!("{} (line {f})", c.path),
            _ => c.path.clone(),
        })
        .collect();
    let mut text = format!("{} ({})", o.other.title, o.other.subject);
    if !files.is_empty() {
        text += &format!("\nBoth change: {}", files.join(", "));
    }
    if o.other.done {
        text += "\nIt is done, and seems to be what this asks for. That is a guess from the titles. Look at it before you go on, and close this as a duplicate if it is.";
    } else if o.alike.is_some() {
        text += "\nIt seems to ask for the same thing. That is a guess from the titles.";
    }
    if let Some(p) = &o.other.progress {
        text += &format!("\nDone there so far: {p}");
    }
    match &o.settled {
        Some(_) if !o.open => {
            text += match &o.waits {
                Some(w) if *w == o.this => "\nIt was decided that the other goes in first. This waits for it.",
                Some(_) => "\nIt was decided that this goes in first. The other waits for it.",
                None => "\nSomeone looked at this, and both go on.",
            }
        }
        _ => {
            text += "\nSettle it with overlaps.settle: say which goes in first, link the two, put one off, or say that both go on."
        }
    }
    text
}
