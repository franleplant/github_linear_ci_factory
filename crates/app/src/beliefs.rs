//! What several agents took for granted alike: in changes that merged or wait, in notes on tickets that they work
//! on, and in what they remember. It is found by the words, and put right where it stands (FAC-32).

use ::corrections::{BeliefCame as Came, BeliefStage as Stage, Correction, PutRight, Resting, RestsOnIt};
use ::pulls::doubts::{self, DoubtKind, SettleIn};
use ::pulls::{Pull, State};
use agents::memory;
use kernel::*;
use std::collections::{BTreeMap, BTreeSet};
use tickets::model::{Category, Note, Ticket};

/// So many changes of a repository and of an author are looked through, open and merged ones each.
const LOOKED_AT: usize = 100;
/// So many agents are looked at for what they work on, and of those so many tickets and notes each.
const AGENTS: usize = 300;
const TICKETS: usize = 5;
const NOTES: usize = 10;
/// So many agents are looked at for what they remember.
const REMEMBER: usize = 50;

/// Whether a text takes for granted what one of these does. The opposite has nearly the same words, and is not it.
pub struct Alike(Vec<(String, BTreeSet<String>)>);
impl Alike {
    pub fn to<'a>(guesses: impl IntoIterator<Item = &'a String>) -> Self {
        Alike(guesses.into_iter().map(|g| (g.clone(), tickets::memory::words(g))).collect())
    }
    pub fn is(&self, text: &str) -> bool {
        let words = tickets::memory::words(text);
        let b: Vec<&str> = words.iter().map(String::as_str).collect();
        let alike = |g: &BTreeSet<String>| rules::fleet::alike(&g.iter().map(String::as_str).collect::<Vec<_>>(), &b);
        self.0.iter().any(|(said, g)| alike(g) && !::corrections::differs(said, text))
    }
}

/// What its author assumed and nobody confirmed or corrected, as far as the reader may know it.
pub fn assumed(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    let known = doubts::all(v, p.id)?;
    let end = doubts::at_end(v, p, &known)?;
    Ok(open(known).chain(end.assumed).collect())
}
/// Only what stands on the change itself, for what is worked out without knowing who reads it.
pub fn assumed_on_it(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    Ok(open(doubts::all(v, p.id)?).collect())
}
fn open(known: Vec<doubts::Doubt>) -> impl Iterator<Item = String> {
    known.into_iter().filter(|d| d.kind == DoubtKind::Assumed && d.settled.is_none()).map(|d| d.text)
}

/// Other changes near this one that take the same for granted, the newest first, with what they say.
pub fn changes(
    v: &View,
    p: &Pull,
    same: &Alike,
    assumed: impl Fn(&View, &Pull) -> Result<Vec<String>, Fault>,
) -> Result<(Vec<(Pull, String)>, bool), Fault> {
    let (mut near, mut cut): (BTreeMap<u64, Pull>, bool) = (BTreeMap::new(), false);
    for closed in [false, true] {
        let here = v.by::<Pull>("repo", &(&p.repo, closed), None, LOOKED_AT)?;
        let theirs = v.by::<Pull>("author", &(&p.author.member, closed), None, LOOKED_AT)?;
        cut |= here.next.is_some() || theirs.next.is_some();
        near.extend(here.items.into_iter().chain(theirs.items).map(|o| (o.id, o)));
    }
    let mut found = Vec::new();
    for o in near.into_values().rev().filter(|o| o.id != p.id && counts(o)) {
        let Some(text) = assumed(v, &o)?.into_iter().find(|a| same.is(a)) else { continue };
        if !is_taken_back(v, o.id)? {
            found.push((o, text));
        }
    }
    Ok((found, cut))
}
fn counts(o: &Pull) -> bool {
    o.state != State::Closed && o.reverts.is_none() && o.hidden.is_none()
}
/// What is taken back already needs no second look.
fn is_taken_back(v: &View, pull: u64) -> Result<bool, Fault> {
    Ok(crate::causes::reverts(v, pull)?.iter().any(|r| r.landed.is_some()))
}
/// Whether one of these is there, and not for the reader, who may know that.
pub fn any_unseen(v: &View, all: &[(Pull, String)]) -> Result<bool, Fault> {
    for (o, _) in all {
        if v.get::<Pull>(&o.id)?.is_none() && !tickets::overlap::is_private(v, &o.scope())? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn pull(v: &View, about: &str) -> Result<Option<Pull>, Fault> {
    let id = about.strip_prefix("pull:").and_then(|n| n.parse::<u64>().ok());
    Ok(id.map(|n| v.get::<Pull>(&n)).transpose()?.flatten())
}
fn ticket(v: &View, about: &str) -> Result<Option<Ticket>, Fault> {
    let id = about.strip_prefix("ticket:").map(str::to_owned);
    Ok(id.map(|id| v.get::<Ticket>(&id)).transpose()?.flatten().filter(|t| t.hidden.is_none()))
}
/// What whoever is on a ticket took for granted in their latest notes.
fn noted(v: &View, t: &Ticket, who: &str) -> Result<Vec<String>, Fault> {
    let notes = v.list::<Note>(&(&t.id,), None, NOTES)?.items;
    Ok(notes.into_iter().filter(|n| n.author.member == who).flat_map(|n| n.assumed).collect())
}
fn whose(t: &Ticket) -> Option<&String> {
    t.hold.as_ref().map(|h| &h.holder).or(t.assignee.as_ref())
}

/// Only a change that counts. What an agent at work took for granted is found from there.
pub fn believed(v: &View, about: &str) -> Result<Vec<String>, Fault> {
    pull(v, about)?.filter(counts).map_or(Ok(vec![]), |p| assumed(v, &p))
}

/// Whether the actor can have it put right.
fn may(v: &View, p: &Pull) -> Result<bool, Fault> {
    if p.state == State::Merged {
        return crate::merged_before::can_repair(v, p);
    }
    // As `pulls.settle_assumption` decides it.
    Ok(if p.closes.is_empty() { v.level(&p.scope())? >= Level::Write } else { asks(v, p)?.is_some() })
}
/// The first ticket of a pull request that the actor can write to, which then asks for what is right.
fn asks(v: &View, p: &Pull) -> Result<Option<String>, Fault> {
    for id in &p.closes {
        if let Some(t) = v.get::<Ticket>(id)?
            && v.level(&t.scope())? >= Level::Write
        {
            return Ok(Some(t.id));
        }
    }
    Ok(None)
}

fn of_pull(v: &View, p: Pull) -> Result<RestsOnIt, Fault> {
    let stage = if p.state == State::Merged { Stage::Merged } else { Stage::Open };
    let cannot = !may(v, &p)?;
    let (about, who) = (p.subject(), p.author.member);
    Ok(RestsOnIt { cannot, ..RestsOnIt::new(about, p.title, who, stage) })
}
fn of_ticket(v: &View, t: Ticket, who: String) -> Result<RestsOnIt, Fault> {
    let cannot = v.level(&t.scope())? < Level::Write;
    let about = t.subject();
    Ok(RestsOnIt { cannot, ..RestsOnIt::new(about, t.title, who, Stage::AtWork) })
}
/// All that is put right there, each in its own words.
fn saying(x: RestsOnIt, said: impl IntoIterator<Item = String>) -> RestsOnIt {
    let mut all: Vec<String> = Vec::new();
    for text in said {
        if !all.contains(&text) {
            all.push(text);
        }
    }
    let mut all = all.into_iter();
    RestsOnIt { said: all.next(), also_said: all.collect(), ..x }
}

/// The agents there are, those of the same teams first.
fn agents(v: &View, near: &str) -> Result<Vec<Member>, Fault> {
    let mut all = v.list::<Member>(&(), None, usize::MAX)?.items;
    all.retain(|m| m.active && m.is_agent());
    let teams = v.teams_of(near)?;
    let mut far = BTreeMap::new();
    for m in &all {
        let shares = m.id == near || v.teams_of(&m.id)?.iter().any(|t| teams.contains(t));
        far.insert(m.id.clone(), !shares);
    }
    all.sort_by_key(|m| (far.get(&m.id).copied(), m.name.clone()));
    Ok(all)
}
/// The open tickets that this agent is on and that take it for granted.
fn at_work(v: &View, agent: &str, same: &Alike) -> Result<Vec<(Ticket, Vec<String>)>, Fault> {
    let mut on: BTreeMap<String, Ticket> = BTreeMap::new();
    let held = v.by::<Ticket>("holder", &(agent,), None, TICKETS)?.items;
    let given = v.by::<Ticket>("assignee", &(agent, false), None, TICKETS)?.items;
    for t in held.into_iter().chain(given) {
        if t.hidden.is_none() && !t.category.is_closed() && whose(&t).is_some_and(|w| w == agent) {
            on.insert(t.id.clone(), t);
        }
    }
    let mut found = Vec::new();
    for t in on.into_values() {
        let said: Vec<String> = noted(v, &t, agent)?.into_iter().filter(|a| same.is(a)).collect();
        if !said.is_empty() {
            found.push((t, said));
        }
    }
    Ok(found)
}
fn remembers(v: &View, agent: &str, same: &Alike) -> Result<Vec<memory::Remembered>, Fault> {
    let all = memory::List::run(v, memory::ListIn { agent: agent.into(), search: None, after: None })?.items;
    Ok(all.into_iter().filter(|m| same.is(&m.entry.text)).collect())
}

pub fn resting(v: &View, about: &str, guess: &str) -> Result<Resting, Fault> {
    let same = Alike::to([&guess.to_owned()]);
    let mut out = Resting::default();
    let mut near = String::new();
    if let Some(p) = pull(v, about)? {
        near.clone_from(&p.author.member);
        let its = if counts(&p) && !is_taken_back(v, p.id)? { assumed(v, &p)? } else { vec![] };
        let (others, cut) = changes(v, &p, &same, assumed)?;
        let (all, _) = v.as_system("only whether there are more", |v| changes(v, &p, &same, assumed_on_it))?;
        (out.cut, out.unseen) = (cut, any_unseen(v, &all)?);
        let first = its.into_iter().find(|a| same.is(a)).map(|said| (p, said));
        for (p, _) in first.into_iter().chain(others) {
            let known = doubts::all(v, p.id)?;
            let end = doubts::at_end(v, &p, &known)?.assumed;
            let shows = end.iter().any(|a| same.is(a));
            let said: Vec<String> = open(known).chain(end).filter(|a| same.is(a)).collect();
            out.items.push(RestsOnIt { shows, ..saying(of_pull(v, p)?, said) });
        }
    }
    // What waits in a pull request is put right there, and its ticket says so too.
    let mut closes = BTreeSet::new();
    for x in &out.items {
        closes.extend(pull(v, &x.about)?.into_iter().flat_map(|p| p.closes));
    }
    let all = agents(v, &near)?;
    out.cut |= all.len() > AGENTS;
    let (mut held, mut kept) = (Vec::new(), Vec::new());
    for a in all.iter().take(AGENTS) {
        for (t, said) in at_work(v, &a.id, &same)?.into_iter().filter(|(t, _)| !closes.contains(&t.id)) {
            held.push(saying(of_ticket(v, t, a.id.clone())?, said));
        }
        let more = v.as_system("only whether there are more", |v| at_work(v, &a.id, &same))?;
        for (t, _) in more {
            out.unseen |= v.get::<Ticket>(&t.id)?.is_none() && !tickets::overlap::is_private(v, &t.scope())?;
        }
    }
    let keeps = |m: &&Member| matches!(v.get::<agents::ops::Agent>(&m.id), Ok(Some(a)) if a.definition.memory);
    let with_memory: Vec<&Member> = all.iter().filter(keeps).collect();
    out.cut |= with_memory.len() > REMEMBER;
    for a in with_memory.into_iter().take(REMEMBER) {
        let found = remembers(v, &a.id, &same)?;
        if found.is_empty() {
            continue;
        }
        // With one of them left as it is, the agent would still believe it.
        let cannot = !found.iter().all(|m| m.can_change);
        let x = RestsOnIt::new(format!("agent:{}", a.id), a.name.clone(), a.id.clone(), Stage::Remembered);
        kept.push(saying(RestsOnIt { cannot, ..x }, found.into_iter().map(|m| m.entry.text)));
    }
    out.items.extend(held.into_iter().chain(kept));
    out.items.sort_by_key(|x| x.about != about);
    Ok(out)
}

/// Gives the ticket in which each merged change is repaired.
pub fn put_right(tx: &mut Tx, c: &Correction, work: &[RestsOnIt]) -> Result<Vec<(String, String)>, Fault> {
    let same = Alike::to(&c.guess);
    let merged: Vec<&str> = work.iter().filter(|x| x.stage == Stage::Merged).map(|x| x.about.as_str()).collect();
    let tickets = crate::merged_before::repair(tx, c, &merged)?;
    for x in work {
        match x.stage {
            Stage::Merged => {
                let Some(p) = pull(tx, &x.about)? else { continue };
                let t = tickets.iter().find(|(about, _)| *about == x.about).map(|(_, t)| t.as_str());
                doubts::proved_wrong(tx, &p, |text| same.is(text), &c.text, t)?;
                unsay(tx, &p.closes, &same)?;
            }
            Stage::Open => send_back(tx, c, &same, &x.about)?,
            Stage::AtWork => {
                ask_for(tx, None, &c.text, &x.about)?;
                unsay(tx, &[x.about.trim_start_matches("ticket:").to_owned()], &same)?;
            }
            Stage::Remembered => {
                for m in remembers(tx, &x.who, &same)?.into_iter().filter(|m| m.can_change) {
                    let (agent, memory) = (m.entry.agent, m.entry.id);
                    memory::Correct::run(tx, memory::CorrectIn { agent, memory, text: c.text.clone() })?;
                }
            }
        }
    }
    Ok(tickets)
}
fn send_back(tx: &mut Tx, c: &Correction, same: &Alike, about: &str) -> Result<(), Fault> {
    let Some(p) = pull(tx, about)? else { return Ok(()) };
    let ticket = asks(tx, &p)?;
    let settle = |n, said| SettleIn {
        pull: p.id,
        n,
        about: None,
        said,
        correction: Some(c.text.clone()),
        ticket: ticket.clone(),
    };
    let known = doubts::all(tx, p.id)?;
    let end = doubts::at_end(tx, &p, &known)?.assumed;
    let closes = p.closes.clone();
    let on_it = known.into_iter().filter(|d| d.kind == DoubtKind::Assumed && d.settled.is_none() && same.is(&d.text));
    for d in on_it {
        doubts::Settle::run(tx, settle(Some(d.n), None))?;
    }
    for said in end.into_iter().filter(|a| same.is(a)) {
        doubts::Settle::run(tx, settle(None, Some(said)))?;
    }
    unsay(tx, &closes, same)
}
/// Whoever goes on with these tickets reads the notes, where the guess must not stand as if it held.
fn unsay(tx: &mut Tx, tickets: &[String], same: &Alike) -> Result<(), Fault> {
    for id in tickets {
        if let Some(t) = tx.get::<Ticket>(id)?
            && tx.level(&t.scope())? >= Level::Write
        {
            tickets::work::was_wrong(tx, id, |text| same.is(text))?;
        }
    }
    Ok(())
}
/// Its ticket asks for it from now on, which whoever works on it is told. In place of the old text, if there was one.
fn ask_for(tx: &mut Tx, old: Option<&str>, text: &str, about: &str) -> Result<(), Fault> {
    let Some(t) = ticket(tx, about)? else { return Ok(()) };
    let mut criteria: Vec<String> = t.criteria.iter().map(|c| c.text.clone()).collect();
    match criteria.iter().position(|c| Some(c.as_str()) == old) {
        Some(at) => text.clone_into(&mut criteria[at]),
        // Someone took it out since.
        None if old.is_some() => return Ok(()),
        None if criteria.iter().any(|c| c == text) => {}
        None => criteria.push(text.to_owned()),
    }
    let set = tickets::ops::Fields { criteria: Some(criteria), ..Default::default() };
    let i = tickets::ops::UpdateIn { ticket: t.id, title: None, set, clear: vec![] };
    tickets::ops::update(tx, i).map(drop)
}

/// Gives it the new text in place of the old one, unless it is over or the actor may not write there. A merged change
/// keeps what was said when its ticket was opened again, so that ticket asks for the new text instead.
pub fn reword(tx: &mut Tx, c: &Correction, was: &PutRight, new: &str) -> Result<(), Fault> {
    let about = match was.stage {
        Stage::Remembered => {
            let i = memory::ListIn { agent: was.about.trim_start_matches("agent:").into(), search: None, after: None };
            for m in memory::List::run(tx, i)?.items.into_iter().filter(|m| m.can_change && m.entry.text == c.text) {
                let (agent, memory) = (m.entry.agent, m.entry.id);
                memory::Correct::run(tx, memory::CorrectIn { agent, memory, text: new.into() })?;
            }
            return Ok(());
        }
        Stage::Open => {
            let Some(p) = pull(tx, &was.about)?.filter(|p| !p.state.is_finished()) else { return Ok(()) };
            if may(tx, &p)? {
                let ours = |d: &doubts::Doubt| d.settled.as_ref().and_then(|s| s.correction.as_ref()) == Some(&c.text);
                for d in doubts::all(tx, p.id)?.into_iter().filter(ours) {
                    let (pull, n, correction) = (p.id, Some(d.n), Some(new.to_owned()));
                    doubts::Settle::run(tx, SettleIn { pull, n, about: None, said: None, correction, ticket: None })?;
                }
            }
            return Ok(());
        }
        Stage::Merged => was.ticket.as_ref().map(|t| format!("ticket:{t}")),
        Stage::AtWork => Some(was.about.clone()),
    };
    let Some(about) = about else { return Ok(()) };
    let Some(t) = ticket(tx, &about)?.filter(|t| !t.category.is_closed()) else { return Ok(()) };
    if tx.level(&t.scope())? < Level::Write {
        return Ok(());
    }
    let old = (was.stage == Stage::AtWork || t.criteria.iter().any(|x| x.text == c.text)).then_some(c.text.as_str());
    ask_for(tx, old, new, &about)
}

/// What became of it. For a merged change that is what its ticket says.
pub fn came(v: &View, c: &Correction, was: &PutRight) -> Result<Option<RestsOnIt>, Fault> {
    let mut x = match was.stage {
        Stage::Merged | Stage::Open => match pull(v, &was.about)? {
            Some(p) => {
                let came = if was.stage == Stage::Open { Some(since(v, &p, was)?) } else { None };
                RestsOnIt { stage: was.stage, came, ..of_pull(v, p)? }
            }
            None => return Ok(None),
        },
        Stage::AtWork => match ticket(v, &was.about)? {
            Some(t) => {
                let came = Some(on_ticket(v, &t, was.at)?);
                let who = whose(&t).cloned().unwrap_or_default();
                RestsOnIt { came, ..of_ticket(v, t, who)? }
            }
            None => return Ok(None),
        },
        Stage::Remembered => {
            let id = was.about.trim_start_matches("agent:").to_owned();
            let Some(m) = v.get::<Member>(&id)? else { return Ok(None) };
            // Only those who can read what it came from learn that it remembers this.
            let i = memory::ListIn { agent: id.clone(), search: None, after: None };
            let sees = memory::List::run(v, i)?.items.iter().any(|m| m.entry.text == c.text);
            let came = match sees {
                true => Came::Done,
                false if memory::may_teach(v, &id)? && !memory::knows(v, &id, &c.text)? => Came::Dropped,
                false => return Ok(None),
            };
            RestsOnIt { came: Some(came), ..RestsOnIt::new(was.about.clone(), m.name, id, Stage::Remembered) }
        }
    };
    if was.stage == Stage::Merged {
        // Whoever cannot see the ticket is told only that it was sent there.
        let t = was.ticket.as_ref().map(|t| v.get::<Ticket>(t)).transpose()?.flatten();
        x.came = Some(t.as_ref().map_or(Ok(Came::Told), |t| on_ticket(v, t, was.at))?);
        x.ticket = t.map(|t| t.subject());
    }
    Ok(Some(x))
}
fn since(v: &View, p: &Pull, was: &PutRight) -> Result<Came, Fault> {
    let pushed = v.get::<::pulls::model::Version>(&(p.id, p.versions))?.is_some_and(|x| x.at > was.at);
    Ok(match p.state {
        State::Merged if pushed => Came::Done,
        State::Closed => Came::Dropped,
        _ if pushed => Came::AtIt,
        _ => Came::Told,
    })
}
fn on_ticket(v: &View, t: &Ticket, at: u64) -> Result<Came, Fault> {
    if t.category.is_closed() {
        return Ok(if t.category == Category::Done { Came::Done } else { Came::Dropped });
    }
    let noted = v.list::<Note>(&(&t.id,), None, 1)?.items.first().is_some_and(|n| n.at > at);
    let held = t.clone().at(v.now()).hold.is_some_and(|h| !h.changed);
    Ok(if noted || held { Came::AtIt } else { Came::Told })
}

/// Whether someone who cannot see it may be told that it is there.
pub fn may_know_of(v: &View, about: &str) -> Result<bool, Fault> {
    let place = v.as_system("whether it is private", |v| {
        Ok(match (pull(v, about)?, ticket(v, about)?) {
            (Some(p), _) => Some(p.scope()),
            (_, Some(t)) => Some(t.scope()),
            _ => None,
        })
    })?;
    place.map_or(Ok(false), |p| Ok(!tickets::overlap::is_private(v, &p)?))
}
