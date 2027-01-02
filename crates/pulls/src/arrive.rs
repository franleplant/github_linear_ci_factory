//! Pull requests that come from another service, with what reviewers said there (ADM-4).
//!
//! Nobody is told, and no check runs because of them. An approval given elsewhere is shown and
//! never counts here: whoever imports could have written anything into it. Call all of this as the
//! system.

use crate::change;
use crate::comments::{Lines, Resolved, Side, Thread};
use crate::model::*;
use crate::others::others;
use code::model::Method;
use code::packs::fault;
use code::{gate, model::HEADS};
use kernel::*;
use objects::{Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, JsonSchema)]
pub struct Imported {
    pub pull: u64,
    pub repo: String,
    pub import: String,
}
impl EventType for Imported {
    const KIND: &'static str = "pull.imported";
    const ABOUT: &'static str = "An import brought a pull request from another service, or a change to it.";
}

/// What a pull request is, in this product's words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Arriving {
    /// The member who opened it, or who stands for them.
    pub by: String,
    pub repo: String,
    pub title: String,
    pub description: String,
    pub state: State,
    pub branch: String,
    pub into: String,
    pub head: String,
    pub closes: Vec<String>,
    pub reviewers: Vec<String>,
    pub merged: Option<MergedThere>,
    pub closed_at: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MergedThere {
    pub commit: String,
    /// Where the target branch was before, if that is not the first parent.
    #[serde(default)]
    pub before: Option<String>,
    pub at: u64,
    pub by: String,
}
/// Who opened it there, when, and what brings it here.
#[derive(Clone, Debug)]
pub struct Beginning {
    pub import: String,
    pub by: Author,
    pub at: u64,
}

pub fn now(v: &View, id: u64) -> Result<Option<Arriving>, Fault> {
    let Some(p) = v.get::<Pull>(&id)? else { return Ok(None) };
    let member = |a: Asked| match a.who {
        Subject::Member(m) => Some(m),
        _ => None,
    };
    Ok(Some(Arriving {
        by: p.author.member,
        repo: p.repo,
        title: p.title,
        description: p.description,
        // Being in the queue is a way of being open that only exists here.
        state: if p.state == State::Queued { State::Open } else { p.state },
        branch: p.from.branch,
        into: p.into,
        head: p.head.to_string(),
        closes: p.closes,
        reviewers: p.reviewers.into_iter().filter_map(member).collect(),
        merged: p.landed.map(|l| MergedThere { commit: l.commit.to_string(), before: None, at: l.at, by: l.by.member }),
        closed_at: p.closed_at,
    }))
}

fn commit(s: &impl Source, id: &str) -> Result<Oid, Fault> {
    let missing = || Fault::conflict("Its commits are no longer there, so it cannot be shown.");
    let id: Oid = id.parse().map_err(|_| missing())?;
    match s.header(id).map_err(fault)?.is_some_and(|h| h.0 == objects::Kind::Commit) {
        true => Ok(id),
        false => Err(missing()),
    }
}

/// Makes a pull request of what arrived, or brings the one that did before up to date.
pub fn save(tx: &mut Tx, id: Option<u64>, b: &Beginning, a: Arriving) -> Result<u64, Fault> {
    let repo = change::repo(tx, &a.repo)?;
    let s = repo.reader(tx)?;
    let head = commit(&s, &a.head)?;
    let old = id.map(|id| tx.get::<Pull>(&id)).transpose()?.flatten();
    if old.as_ref().is_some_and(|o| o.state == State::Merged && a.state != State::Merged) {
        return Err(Fault::conflict("It was merged here, so what happens to it there no longer matters."));
    }
    let title: String = match a.title.trim() {
        "" => "Without a title".into(),
        t => t.chars().take(300).collect(),
    };
    let scope = repo.scope();
    let from = Branch { repo: repo.id.clone(), branch: a.branch };
    let here = gate::current(tx, &repo, &format!("{HEADS}{}", from.branch))?;
    let content = match here.filter(|h| h.target() == head) {
        Some(h) => h.origin().clone(),
        None => tx.origin(&scope, &[&head.to_string()], None)?,
    };
    let mut p = match &old {
        Some(p) => p.clone(),
        None => Pull {
            hidden: None,
            id: number(tx)?,
            repo: repo.id.clone(),
            title: String::new(),
            description: String::new(),
            origin: content.clone(),
            author: b.by.clone(),
            asked_by: None,
            state: a.state,
            from: from.clone(),
            into: String::new(),
            head,
            versions: 0,
            content: content.clone(),
            contributors: [Contributor { member: b.by.member.clone(), run: None, asked_by: None }].into(),
            described: head,
            said_unsure: false,
            template: None,
            closes: vec![],
            links_count: false,
            after: vec![],
            reviewers: vec![],
            owners_asked: vec![],
            maker_asked: false,
            auto: None,
            by_hand: false,
            needs_work: a.state == State::Draft,
            waits_for: None,
            rules_accepted: None,
            left_queue: None,
            trial: None,
            created_at: b.at,
            updated_at: b.at,
            closed_at: None,
            landed: None,
            reverts: None,
        },
    };
    if a.by != p.author.member {
        p.author = b.by.clone();
    }
    (p.title, p.description, p.from, p.into) = (title, a.description, from, a.into);
    (p.closes, p.closed_at) = (a.closes, a.closed_at);
    let mut asked = std::mem::take(&mut p.reviewers);
    asked.retain(|x| !matches!(x.who, Subject::Member(_)));
    for m in a.reviewers {
        asked.push(Asked { who: Subject::Member(m), by: b.by.clone(), at: b.at, team: None });
    }
    p.reviewers = asked;
    if old.as_ref().is_none_or(|o| o.state != State::Queued || a.state != State::Open) {
        p.state = a.state;
    }
    if let (State::Merged, Some(m), None) = (a.state, a.merged, &p.landed) {
        let landed = commit(&s, &m.commit)?;
        let parents = s.commit(landed).map_err(fault)?.parents;
        let before = m.before.and_then(|b| commit(&s, &b).ok());
        p.landed = Some(Landed {
            commit: landed,
            tested: None,
            before: before.or(parents.first().copied()).unwrap_or(landed),
            method: if parents.len() > 1 { Method::Merge } else { Method::Squash },
            by: Author { member: m.by, ..b.by.clone() },
            automatic: false,
            at: m.at,
            rules: vec![],
            met: vec![],
            bypass: None,
        });
    }
    if old.is_none() || p.head != head {
        (p.head, p.content) = (head, content);
        p.versions += 1;
        gate::keep(tx, &repo, &p.kept_as("head"), Some(head))?;
        let base = crate::files::base(tx, &s, &p)?;
        tx.put(&Version {
            size: crate::files::size(&s, base, head)?,
            weight: crate::unattended::weigh(&s, crate::files::onto(tx, &p)?, base, head)?,
            pull: p.id,
            repo: p.repo.clone(),
            number: p.versions,
            head,
            base,
            by: b.by.clone(),
            why: if old.is_none() { Why::Opened } else { Why::Pushed },
            at: if old.is_none() { b.at } else { tx.now() },
        })?;
    }
    if old.as_ref() == Some(&p) {
        return Ok(p.id);
    }
    p.origin = tx.origin(&scope, &[&p.title, &p.description], old.as_ref().map(|o| &o.origin))?;
    p.updated_at = if old.is_some() { tx.now() } else { p.closed_at.unwrap_or(b.at) };
    tx.put(&p)?;
    // Lists show how its evidence stands, and would work that out for it at every look.
    (others(tx)?.noted)(tx, &p)?;
    let e = Imported { pull: p.id, repo: p.repo.clone(), import: b.import.clone() };
    tx.emit(&scope, &p.subject(), &e)?;
    Ok(p.id)
}

/// What a reviewer said there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArrivingReview {
    pub pull: u64,
    pub by: String,
    pub verdict: Verdict,
    pub text: String,
    pub head: String,
}
pub fn review(v: &View, pull: u64, id: u64) -> Result<Option<ArrivingReview>, Fault> {
    let r = v.get::<Review>(&(pull, id))?;
    Ok(r.map(|r| ArrivingReview { pull, by: r.by.member, verdict: r.verdict, text: r.text, head: r.head.to_string() }))
}
pub fn save_review(tx: &mut Tx, id: Option<u64>, b: &Beginning, a: ArrivingReview) -> Result<u64, Fault> {
    let p = get(tx, a.pull)?;
    let old = id.map(|id| tx.get::<Review>(&(p.id, id))).transpose()?.flatten();
    let versions = tx.list::<Version>(&(p.id,), None, usize::MAX)?.items;
    // Of the versions there, only the last is known here.
    let head: Oid = a.head.parse().unwrap_or(p.head);
    let version = versions.iter().rev().find(|v| v.head == head).map_or(1, |v| v.number);
    // Several can arrive in one commit of the log, and each needs a number of its own.
    let last = tx.list::<Review>(&(p.id,), None, usize::MAX)?.items.last().map_or(0, |r| r.id);
    let reason = "It was given in another service, before this came here.".into();
    let r = Review {
        pull: p.id,
        repo: p.repo.clone(),
        id: old.as_ref().map_or(tx.seq().max(last + 1), |o| o.id),
        by: b.by.clone(),
        in_person: false,
        verdict: a.verdict,
        origin: tx.origin(&p.scope(), &[&a.text], old.as_ref().map(|o| &o.origin))?,
        text: a.text,
        comments: old.as_ref().map_or(0, |o| o.comments),
        version,
        head,
        evidence: vec![],
        at: b.at,
        answered: false,
        set_aside: (a.verdict != Verdict::Comment).then(|| SetAside { by: b.by.clone(), reason, at: b.at }),
    };
    if old.as_ref() != Some(&r) {
        tx.put(&r)?;
        let e = Imported { pull: p.id, repo: p.repo.clone(), import: b.import.clone() };
        tx.emit(&p.scope(), &p.subject(), &e)?;
    }
    Ok(r.id)
}

/// Lines that a comment is about, as they were there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinesThere {
    pub path: String,
    pub before: bool,
    pub from: u32,
    pub to: u32,
    pub commit: String,
}
/// Notes what a comment on a pull request is about. The chat area has its words.
pub fn thread(
    tx: &mut Tx,
    pull: u64,
    message: &str,
    b: &Beginning,
    lines: Option<&LinesThere>,
    suggestion: Option<String>,
    settled: bool,
) -> Result<(), Fault> {
    let p = get(tx, pull)?;
    let old = tx.get::<Thread>(&(p.id, message.to_owned()))?;
    let repo = change::repo(tx, &p.repo)?;
    let s = repo.reader(tx)?;
    let on = match lines {
        // Commits that were replaced since did not come along, and then its words have to do.
        Some(l) => commit(&s, &l.commit).ok().map(|head| Lines {
            path: l.path.clone(),
            side: if l.before { Side::Before } else { Side::After },
            from: l.from,
            to: l.to,
            head,
        }),
        None => None,
    };
    let versions = tx.list::<Version>(&(p.id,), None, 1)?.items;
    let t = Thread {
        pull: p.id,
        repo: p.repo.clone(),
        id: message.into(),
        by: b.by.clone(),
        by_person: true,
        at: b.at,
        base: on.as_ref().and(versions.first().and_then(|v| v.base)),
        suggestion: suggestion.filter(|_| on.as_ref().is_some_and(|o| o.side == Side::After)),
        origin: tx.origin(&p.scope(), &[message], old.as_ref().map(|o| &o.origin))?,
        on,
        applied: None,
        topic: None,
        updates: 0,
        promoted: None,
        resolved: match &old {
            Some(o) if o.resolved.is_some() || !settled => o.resolved.clone(),
            _ => settled.then(|| Resolved { by: b.by.clone(), at: b.at }),
        },
    };
    if old.as_ref() == Some(&t) { Ok(()) } else { tx.put(&t) }
}
