//! What shows trouble. A follower of the log looks at what other areas recorded.

use crate::heard::{self, Because};
use crate::model::*;
use kernel::follow::Wants;
use kernel::log::sha256_hex;
use kernel::tx::Happened;
use kernel::*;
use rules::trouble as rule;
use std::collections::BTreeSet;

/// How long signs count together, and how long it shows after the last one.
pub(crate) const LATELY: u64 = 7 * 24 * 3_600_000;
/// The most signs that are kept of one trouble, and sayings that are compared.
const MOST: usize = 50;
/// Of so many tickets that an agent left is looked when.
const TICKETS: usize = 1000;
const SAYINGS: usize = 500;

/// In millionths of a dollar. None if an agent works elsewhere, where nobody here sees what it costs.
pub type Cost = fn(&View, &BTreeSet<String>, u64) -> Result<Option<u64>, Fault>;
/// What other areas know about it. `crates/app` fills it in. All but `text` are asked as the system.
pub struct Watch {
    pub wants: Wants,
    pub sees: fn(&View, &Happened) -> Result<Vec<Did>, Fault>,
    /// What a message or note says, for whoever asks.
    pub text: fn(&View, &str) -> Result<Option<String>, Fault>,
    /// What a sentence names.
    pub named: fn(&View, &str) -> Result<Named, Fault>,
    /// Whether an object is there and not finished.
    pub open: fn(&View, &str) -> Result<bool, Fault>,
    /// Whether a person took it on.
    pub in_hand: fn(&View, &str) -> Result<bool, Fault>,
    /// Whether something came of a conversation.
    pub led: fn(&View, &str) -> Result<bool, Fault>,
    /// What the rules in force ask for, in plain words.
    pub rules: fn(&View) -> Result<Vec<String>, Fault>,
    /// What these agents spent since then.
    pub cost: Cost,
    /// Notes that a change that merged did not last, so that nobody counts it as a success.
    pub undone: fn(&mut Tx, &str) -> Result<(), Fault>,
    /// Closes a pull request, as the actor.
    pub close: fn(&mut Tx, &str) -> Result<(), Fault>,
    /// Writes to these agents, as the actor.
    pub tell: fn(&mut Tx, &Trouble, &str) -> Result<(), Fault>,
    /// The lasting facts that agents saved and that still count, as far as the actor can read them.
    pub facts: fn(&View) -> Result<Vec<KeptRule>, Fault>,
    /// Says as the actor that a fact no longer holds, and why.
    pub retire: fn(&mut Tx, &str, &str) -> Result<(), Fault>,
}
#[derive(Default)]
pub struct Named {
    pub agents: Vec<String>,
    /// Objects that are not there, or finished.
    pub gone: Vec<String>,
}
/// Something that an agent did.
pub struct Did {
    pub agent: String,
    pub run: Option<String>,
    /// Where it can be read, such as `pull:12` or `message:k3f9`.
    pub on: String,
    pub place: Scope,
    pub act: Act,
}
pub enum Act {
    /// It was merged into a branch, as `repo/branch`, with these pieces.
    Merged {
        into: String,
        pieces: Vec<Piece>,
    },
    /// It is a change for these tickets, which these others have an open change for.
    Does {
        tickets: Vec<(String, Vec<Did>)>,
    },
    /// It wrote to other agents.
    Said {
        talk: String,
        text: String,
        /// The one it wrote to, if there is only one.
        to: Option<String>,
        /// When agents wrote there, and who.
        lines: Vec<(u64, String)>,
    },
    /// It wrote where people and agents talk.
    Wrote {
        talk: String,
        text: String,
    },
    /// This is no agent: a person wrote something.
    Directs {
        by: Author,
        text: String,
    },
    /// Its run about something ended.
    Ran {
        about: String,
        failed: bool,
    },
    /// It had this ticket and left it unfinished.
    Left {
        ticket: String,
    },
    None,
}
/// Some lines of a file that became others, each side by its hash.
pub struct Piece {
    pub path: String,
    pub before: String,
    pub after: String,
}

pub(crate) fn wants(v: &View, e: &Event) -> Result<bool, Fault> {
    (v.service::<Watch>()?.wants)(v, e)
}
pub(crate) fn hear(tx: &mut Tx, h: &Happened) -> Result<(), Fault> {
    let sees = tx.service::<Watch>()?.sees;
    for did in sees(tx, h)? {
        match &did.act {
            Act::Merged { into, pieces } => merged(tx, h.at, &did, into, pieces)?,
            Act::Does { tickets } => {
                for (ticket, others) in tickets.iter().filter(|(_, others)| !others.is_empty()) {
                    let signs: Vec<Sign> = others.iter().chain([&did]).map(|d| sign(d, h.at, None)).collect();
                    if was_just_settled(tx, ticket, &signs, h.at)? {
                        continue;
                    }
                    note(tx, TroubleKind::Twice, ticket, &did.place, h.at, signs)?;
                }
            }
            Act::Said { talk, text, to, lines } => {
                talked(tx, h.at, &did, talk, lines)?;
                waits(tx, h.at, &did, text, to.as_ref())?;
                forbids(tx, h.at, &did, talk, text)?;
            }
            Act::Wrote { talk, text } => forbids(tx, h.at, &did, talk, text)?,
            Act::Directs { by, text } => directs(tx, h.at, &did.on, by, text)?,
            Act::Ran { about, failed } => ran(tx, h.at, &did, about, *failed)?,
            Act::Left { ticket } => left(tx, h.at, &did, ticket)?,
            Act::None => {}
        }
    }
    Ok(())
}
fn sign(d: &Did, at: u64, what: Option<String>) -> Sign {
    Sign { at, agent: d.agent.clone(), run: d.run.clone(), on: d.on.clone(), what }
}
/// The latest trouble of a kind about something, unless it is over.
fn current(v: &View, kind: TroubleKind, about: &str) -> Result<Option<Trouble>, Fault> {
    let t = v.by::<Trouble>("about", &(format!("{kind:?}"), about), None, 1)?.items.pop();
    Ok(match t {
        Some(t) if crate::ops::shows(v, &t)? => Some(t),
        _ => None,
    })
}
/// Notes trouble, or that it still shows.
fn note(tx: &mut Tx, kind: TroubleKind, about: &str, place: &Scope, at: u64, signs: Vec<Sign>) -> Result<(), Fault> {
    let mut t = match current(tx, kind, about)? {
        Some(t) => t,
        None => {
            let (id, about, place) = (tx.new_id(), about.to_owned(), place.clone());
            Trouble { id, kind, about, place, at, last: at, agents: [].into(), signs: vec![], settled: None }
        }
    };
    t.last = at;
    // The same agent can leave the same ticket twice.
    let passes = kind == TroubleKind::PassedOn;
    for s in signs {
        t.agents.insert(s.agent.clone());
        if t.signs.len() < MOST
            && !t.signs.iter().any(|x| x.on == s.on && x.what == s.what && (!passes || x.at == s.at))
        {
            t.signs.push(s);
        }
    }
    t.signs.sort_by(|a, b| (a.at, &a.on).cmp(&(b.at, &b.on)));
    tx.put(&t)?;
    tx.emit(&t.place, &format!("trouble:{}", t.id), &crate::ops::Noticed { trouble: t.id.clone() })
}

/// A person decided about just these changes. Whoever goes on may push before the others closed theirs.
fn was_just_settled(v: &View, ticket: &str, signs: &[Sign], at: u64) -> Result<bool, Fault> {
    const DAY: u64 = 24 * 3_600_000;
    let last = v.by::<Trouble>("about", &("Twice", ticket), None, 1)?.items.pop();
    Ok(last.is_some_and(|t| {
        t.settled.is_some_and(|s| at < s.at + DAY) && signs.iter().all(|s| t.signs.iter().any(|x| x.on == s.on))
    }))
}
/// The latest time that a person settled how these lines went back and forth.
fn settled(v: &View, into: &str, path: &str) -> Result<Option<Settled>, Fault> {
    let all = v.by::<Trouble>("about", &("Undone", into), None, MOST)?.items;
    let of_path = |t: &Trouble| t.signs.iter().any(|s| s.what.as_deref() == Some(path));
    Ok(all.into_iter().filter(of_path).find_map(|t| t.settled))
}

fn merged(tx: &mut Tx, at: u64, did: &Did, into: &str, pieces: &[Piece]) -> Result<(), Fault> {
    let (mut signs, mut back) = (Vec::<Sign>::new(), Vec::new());
    for p in pieces {
        let to_first = p.after < p.before;
        let (a, b) = if to_first { (&p.after, &p.before) } else { (&p.before, &p.after) };
        let texts = (a.clone(), b.clone());
        let known = tx.get::<Turns>(&(into.to_owned(), p.path.clone(), texts.clone()))?;
        let mut t = known.unwrap_or_else(|| Turns { into: into.into(), path: p.path.clone(), texts, turns: vec![] });
        t.turns.retain(|(x, _)| x.at >= at.saturating_sub(LATELY));
        // The same step twice means that something else was there in between, so nothing was undone.
        if t.turns.last().is_some_and(|(_, x)| *x == to_first) {
            t.turns.clear();
        }
        let said = settled(tx, into, &p.path)?;
        let stands = said.as_ref().and_then(|s| s.stands.as_ref());
        // Which way leaves there what the person said stands.
        let right = stands.and_then(|on| t.turns.iter().rev().find(|(x, _)| x.on == *on)).map(|(_, way)| *way);
        t.turns.push((sign(did, at, Some(p.path.clone())), to_first));
        let since = t.turns.iter().filter(|(x, _)| said.as_ref().is_none_or(|s| x.at > s.at)).count();
        if rule::goes_on(since, right.map(|way| way != to_first)) {
            signs.extend(t.turns.iter().map(|(x, _)| x.clone()));
        } else if right.is_some()
            && let [.., (before, _), _] = t.turns.as_slice()
        {
            // As the person said. The one before did not last.
            back.push(before.on.clone());
        }
        tx.put(&t)?;
    }
    let undone = tx.service::<Watch>()?.undone;
    for on in back.iter().filter(|on| **on != did.on) {
        undone(tx, on)?;
    }
    if signs.is_empty() {
        return Ok(());
    }
    // Only the last one stands.
    for s in signs.iter().filter(|s| s.on != did.on) {
        undone(tx, &s.on)?;
    }
    note(tx, TroubleKind::Undone, into, &did.place, at, signs)
}

fn talked(tx: &mut Tx, at: u64, did: &Did, talk: &str, lines: &[(u64, String)]) -> Result<(), Fault> {
    let led = tx.service::<Watch>()?.led;
    // After a person settled it, it takes as many messages again.
    let last = tx.by::<Trouble>("about", &("Fruitless", talk), None, 1)?.items.pop();
    let since = last.and_then(|t| t.settled).map_or(0, |s| s.at).max(at.saturating_sub(LATELY));
    let new = lines.iter().filter(|(t, _)| *t > since);
    if !rule::fruitless(new.clone().count()) || led(tx, talk)? {
        return Ok(());
    }
    // One sign for each agent, and its latest message is enough of one.
    let mut signs = vec![sign(did, at, None)];
    for (at, agent) in new {
        if !signs.iter().any(|s| s.agent == *agent) {
            signs.push(Sign { at: *at, agent: agent.clone(), run: None, on: talk.to_owned(), what: None });
        }
    }
    note(tx, TroubleKind::Fruitless, talk, &did.place, at, signs)
}

fn waits(tx: &mut Tx, at: u64, did: &Did, text: &str, to: Option<&String>) -> Result<(), Fault> {
    let Some(sentence) = heard::waits(text) else {
        // It said something else since, so it does not wait any more.
        return match tx.get::<Waits>(&did.agent)? {
            Some(w) => tx.remove(&w),
            None => Ok(()),
        };
    };
    let Named { agents, gone } = (tx.service::<Watch>()?.named)(tx, sentence)?;
    if let Some(what) = gone.first() {
        let signs = vec![sign(did, at, Some(what.clone()))];
        note(tx, TroubleKind::Nothing, &format!("{} {what}", did.agent), &did.place, at, signs)?;
    }
    let is_you = sentence.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|w| w == "you" || w == "your");
    let other = agents.into_iter().find(|a| *a != did.agent).or_else(|| to.filter(|_| is_you).cloned());
    let Some(on) = other else { return Ok(()) };
    tx.put(&Waits { agent: did.agent.clone(), on, sign: sign(did, at, None) })?;
    if let Some(round) = circle(tx, &did.agent)? {
        let about = round.iter().map(|w| w.agent.as_str()).min().unwrap_or_default().to_owned();
        note(tx, TroubleKind::Circle, &about, &did.place, at, round.into_iter().map(|w| w.sign).collect())?;
    }
    Ok(())
}
/// Those who wait for each other, beginning with this one, if it leads back to it.
pub(crate) fn circle(v: &View, first: &str) -> Result<Option<Vec<Waits>>, Fault> {
    let mut round: Vec<Waits> = Vec::new();
    let mut at = first.to_owned();
    while round.len() < MOST {
        let Some(w) = v.get::<Waits>(&at)?.filter(|w| w.sign.at >= v.now().saturating_sub(LATELY)) else {
            return Ok(None);
        };
        at.clone_from(&w.on);
        round.push(w);
        if at == first {
            return Ok(Some(round));
        }
    }
    Ok(None)
}

fn hashed(word: &str) -> String {
    sha256_hex(word.as_bytes())[..16].into()
}
fn hashes(text: &str) -> BTreeSet<String> {
    heard::words(text).iter().map(|w| hashed(w)).collect()
}
/// The latest trouble about a rule that agents made up, also if it is over.
fn made_up(v: &View, f: &Forbids) -> Result<Option<Trouble>, Fault> {
    Ok(v.by::<Trouble>("about", &("Invented", &f.sign.on), None, 1)?.items.pop())
}
fn forbids(tx: &mut Tx, at: u64, did: &Did, talk: &str, text: &str) -> Result<(), Fault> {
    let (said, holds) = (heard::announces(text), heard::holds(text).is_some());
    if said.is_none() && !holds {
        return Ok(());
    }
    let earlier = tx.list::<Forbids>(&(), None, SAYINGS)?.items;
    let lately: Vec<Forbids> = earlier.into_iter().filter(|f| f.sign.at >= at.saturating_sub(LATELY)).collect();
    if holds {
        follows(tx, at, did, talk, text, &lately)?;
    }
    let Some(sentence) = said else { return Ok(()) };
    let weak = heard::forbids(text).is_none();
    let words = hashes(sentence);
    let around = heard::topics(text).iter().map(|w| hashed(w)).collect();
    let (sign, place, talk) = (sign(did, at, None), did.place.clone(), talk.to_owned());
    let mine = Forbids { sign, place, words, around, talk, weak, held: vec![] };
    tx.put(&mine)?;
    let mut same: Vec<Forbids> =
        lately.into_iter().filter(|f| !weak && !f.weak && heard::alike(&f.words, &mine.words)).collect();
    let agents: BTreeSet<&String> = same.iter().map(|f| &f.sign.agent).chain([&did.agent]).collect();
    if !rule::is_repeated(agents.len()) {
        return Ok(());
    }
    same.push(mine);
    same.sort_by_key(|f| f.sign.at);
    // It is known by who said it first, and goes on under that as long as others repeat it.
    let mut about = same[0].sign.on.clone();
    for f in &same {
        if let Some(t) = made_up(tx, f)? {
            about = t.about;
        }
    }
    if same.iter().map(|f| has_backing(tx, f)).collect::<Result<Vec<_>, _>>()?.contains(&true) {
        return Ok(());
    }
    let place = same[0].place.clone();
    note(tx, TroubleKind::Invented, &about, &place, at, same.into_iter().map(|f| f.sign).collect())
}
/// It holds back. If that is because of what another agent said, that one's rule is followed.
fn follows(tx: &mut Tx, at: u64, did: &Did, talk: &str, text: &str, lately: &[Forbids]) -> Result<(), Fault> {
    let others = || lately.iter().filter(|f| f.sign.agent != did.agent && f.talk == talk);
    let why = |f: &Forbids| heard::because(text, &f.around, hashed);
    // The latest that it names, or else what was said last.
    let found = others().find(|f| why(f) == Some(Because::OfThis));
    let Some(f) = found.or_else(|| others().next().filter(|f| why(f) == Some(Because::Too))) else {
        return Ok(());
    };
    let mut f = f.clone();
    f.held.retain(|s| s.agent != did.agent);
    f.held.push(sign(did, at, None));
    tx.put(&f)?;
    // Once a person said what holds, it takes as many again.
    let since = made_up(tx, &f)?.and_then(|t| t.settled).map_or(0, |s| s.at);
    let held: Vec<Sign> = f.held.iter().filter(|s| s.at > since).cloned().collect();
    if !rule::is_obeyed(held.len()) || has_backing(tx, &f)? {
        return Ok(());
    }
    let signs = [f.sign.clone()].into_iter().chain(held).collect();
    note(tx, TroubleKind::Invented, &f.sign.on, &f.place, at, signs)
}
/// Whether a person asked for it, or a rule in force says it.
fn has_backing(v: &View, f: &Forbids) -> Result<bool, Fault> {
    // What a person says to end it is no backing.
    let ended = made_up(v, f)?.and_then(|t| t.settled).map(|s| s.at);
    let said = v.list::<Directs>(&(), None, SAYINGS)?.items;
    let is_lately = |d: &Directs| d.at >= v.now().saturating_sub(LATELY) && Some(d.at) != ended;
    if said.iter().any(|d| is_lately(d) && heard::alike(&d.words, &f.words)) {
        return Ok(true);
    }
    let rules = (v.service::<Watch>()?.rules)(v)?;
    Ok(rules.iter().any(|r| heard::alike(&hashes(r), &f.words)))
}
/// A person said how something is to be done. If agents followed that already, it is settled.
fn directs(tx: &mut Tx, at: u64, on: &str, by: &Author, text: &str) -> Result<(), Fault> {
    if !heard::directs(text) {
        return Ok(());
    }
    let mine = Directs { at, on: on.into(), by: by.clone(), words: hashes(text) };
    tx.put(&mine)?;
    for f in tx.list::<Forbids>(&(), None, SAYINGS)?.items {
        if !heard::alike(&f.words, &mine.words) {
            continue;
        }
        if let Some(mut t) = made_up(tx, &f)?.filter(|t| t.settled.is_none()) {
            t.settled = Some(Settled::elsewhere(by.clone(), at));
            tx.put(&t)?;
            tx.emit(&t.place, &format!("trouble:{}", t.id), &crate::ops::Noticed { trouble: t.id.clone() })?;
        }
    }
    Ok(())
}

/// How agents took a ticket and left it unfinished in the last days, the latest last. Ask first whether
/// whoever reads it may see the ticket.
pub fn left_by(v: &View, ticket: &str) -> Result<Vec<Sign>, Fault> {
    let known = v.as_system("who had it is in its history", |v| v.get::<Leaves>(&ticket.to_owned()))?;
    let lately = |s: &Sign| s.at > v.now().saturating_sub(LATELY);
    Ok(known.map_or(vec![], |l| l.signs.into_iter().filter(lately).collect()))
}
/// The tickets that an agent left unfinished, such as `ticket:…`, each with the last time it did. Show only those that
/// whoever reads it may see.
pub fn left_at(v: &View, agent: &str) -> Result<Vec<(String, Sign)>, Fault> {
    let all = v.as_system("each is shown as far as they may see the ticket", |v| {
        v.by::<Leaves>("agent", &(agent,), None, TICKETS)
    })?;
    let last = |l: Leaves| l.signs.into_iter().rfind(|s| s.agent == agent).map(|s| (l.ticket, s));
    Ok(all.items.into_iter().filter_map(last).collect())
}
fn left(tx: &mut Tx, at: u64, did: &Did, ticket: &str) -> Result<(), Fault> {
    let known = tx.get::<Leaves>(&ticket.to_owned())?;
    let mut l = known.unwrap_or_else(|| Leaves { ticket: ticket.into(), signs: vec![] });
    // After a person said what is to be done with it, it takes as many again.
    let last = tx.by::<Trouble>("about", &("PassedOn", ticket), None, 1)?.items.pop();
    let since = last.and_then(|t| t.settled).map_or(0, |s| s.at).max(at.saturating_sub(LATELY));
    l.signs.retain(|s| s.at > since);
    l.signs.push(sign(did, at, None));
    let agents: BTreeSet<&String> = l.signs.iter().map(|s| &s.agent).collect();
    if rule::is_passed_on(l.signs.len(), agents.len()) {
        note(tx, TroubleKind::PassedOn, ticket, &did.place, at, l.signs.clone())?;
    }
    if l.signs.len() > MOST {
        l.signs.remove(0);
    }
    tx.put(&l)
}
fn ran(tx: &mut Tx, at: u64, did: &Did, about: &str, failed: bool) -> Result<(), Fault> {
    let known = tx.get::<Failures>(&(did.agent.clone(), about.to_owned()))?;
    if !failed {
        return known.map_or(Ok(()), |f| tx.remove(&f));
    }
    let mut f = known.unwrap_or_else(|| Failures { agent: did.agent.clone(), about: about.into(), signs: vec![] });
    f.signs.retain(|s| s.at >= at.saturating_sub(LATELY));
    f.signs.push(sign(did, at, None));
    if rule::spends_in_vain(f.signs.len()) {
        note(tx, TroubleKind::Spending, &format!("{} {about}", did.agent), &did.place, at, f.signs.clone())?;
    }
    if f.signs.len() > MOST {
        f.signs.remove(0);
    }
    tx.put(&f)
}
pub(crate) fn still_fails(v: &View, t: &Trouble) -> Result<bool, Fault> {
    let (agent, about) = t.about.split_once(' ').unwrap_or_default();
    Ok(v.get::<Failures>(&(agent.to_owned(), about.to_owned()))?.is_some())
}
