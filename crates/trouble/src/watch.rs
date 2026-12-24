//! What shows trouble. A follower of the log looks at what other areas recorded.

use crate::heard;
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
const SAYINGS: usize = 500;
/// How long after something was said an agent that holds back can mean it.
const SOON: u64 = 24 * 3_600_000;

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
    /// Whether something came of a conversation.
    pub led: fn(&View, &str) -> Result<bool, Fault>,
    /// What these agents spent since then.
    pub cost: Cost,
    /// Notes that a change that merged did not last, so that nobody counts it as a success.
    pub undone: fn(&mut Tx, &str) -> Result<(), Fault>,
    /// Writes to these agents, as the actor.
    pub tell: fn(&mut Tx, &Trouble, &str) -> Result<(), Fault>,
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
        /// The message that it answers in a thread, such as `message:k3f9`.
        under: Option<String>,
        /// When agents wrote there, and who.
        lines: Vec<(u64, String)>,
    },
    /// Its run about something ended.
    Ran {
        about: String,
        failed: bool,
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
                    let signs = others.iter().chain([&did]).map(|d| sign(d, h.at, None)).collect();
                    note(tx, TroubleKind::Twice, ticket, &did.place, h.at, signs)?;
                }
            }
            Act::Said { talk, text, to, under, lines } => {
                talked(tx, h.at, &did, talk, lines)?;
                waits(tx, h.at, &did, text, to.as_ref())?;
                if !obeys(tx, h.at, &did, talk, text, under.as_ref())? {
                    forbids(tx, h.at, &did, talk, text)?;
                }
            }
            Act::Ran { about, failed } => ran(tx, h.at, &did, about, *failed)?,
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
    for s in signs {
        t.agents.insert(s.agent.clone());
        if t.signs.len() < MOST && !t.signs.iter().any(|x| x.on == s.on && x.what == s.what) {
            t.signs.push(s);
        }
    }
    t.signs.sort_by(|a, b| (a.at, &a.on).cmp(&(b.at, &b.on)));
    tx.put(&t)?;
    tx.emit(&t.place, &format!("trouble:{}", t.id), &crate::ops::Noticed { trouble: t.id.clone() })
}

fn merged(tx: &mut Tx, at: u64, did: &Did, into: &str, pieces: &[Piece]) -> Result<(), Fault> {
    let mut signs: Vec<Sign> = Vec::new();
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
        t.turns.push((sign(did, at, Some(p.path.clone())), to_first));
        if rule::back_and_forth(t.turns.len()) {
            signs.extend(t.turns.iter().map(|(x, _)| x.clone()));
        }
        tx.put(&t)?;
    }
    if signs.is_empty() {
        return Ok(());
    }
    // Only the last one stands.
    let undone = tx.service::<Watch>()?.undone;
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

fn words(text: &str) -> BTreeSet<String> {
    heard::words(text).iter().map(|w| sha256_hex(w.as_bytes())[..16].into()).collect()
}
/// Whether the agent says that it holds back because of what another one said there.
fn obeys(tx: &mut Tx, at: u64, did: &Did, talk: &str, text: &str, under: Option<&String>) -> Result<bool, Fault> {
    if heard::holds(text).is_none() || heard::forbids(text).is_some() {
        return Ok(false);
    }
    let words = words(text);
    let meant = |f: &Forbids| {
        let answers = under == Some(&f.sign.on) || !f.words.is_disjoint(&words);
        f.talk == talk && f.sign.agent != did.agent && f.sign.at >= at.saturating_sub(SOON) && answers
    };
    let Some(mut f) = tx.list::<Forbids>(&(), None, SAYINGS)?.items.into_iter().find(meant) else {
        return Ok(false);
    };
    f.held.retain(|s| s.agent != did.agent);
    f.held.push(sign(did, at, None));
    tx.put(&f)?;
    // After a person settled it, it takes as many again.
    let last = tx.by::<Trouble>("about", &("Invented", &f.sign.on), None, 1)?.items.pop();
    let since = last.and_then(|t| t.settled).map_or(0, |s| s.at);
    let held = f.held.into_iter().filter(|s| s.at > since);
    let mut signs = vec![f.sign.clone()];
    signs.extend(held);
    if rule::is_obeyed(signs.len() - 1) {
        note(tx, TroubleKind::Invented, &f.sign.on, &f.place, at, signs)?;
    }
    Ok(true)
}
fn forbids(tx: &mut Tx, at: u64, did: &Did, talk: &str, text: &str) -> Result<(), Fault> {
    let strong = heard::forbids(text);
    let Some(sentence) = strong.or_else(|| heard::conditions(text)) else { return Ok(()) };
    let mine = Forbids {
        sign: sign(did, at, None),
        place: did.place.clone(),
        words: words(sentence),
        talk: talk.to_owned(),
        weak: strong.is_none(),
        held: vec![],
    };
    let earlier = tx.list::<Forbids>(&(), None, SAYINGS)?.items;
    tx.put(&mine)?;
    if mine.weak {
        return Ok(());
    }
    let lately = earlier.into_iter().filter(|f| f.sign.at >= at.saturating_sub(LATELY));
    let mut same: Vec<Forbids> = lately.filter(|f| !f.weak && heard::alike(&f.words, &mine.words)).collect();
    let agents: BTreeSet<&String> = same.iter().map(|f| &f.sign.agent).chain([&did.agent]).collect();
    if !rule::is_repeated(agents.len()) {
        return Ok(());
    }
    same.push(mine);
    same.sort_by_key(|f| f.sign.at);
    // It is known by who said it first, and goes on under that as long as others repeat it.
    let mut about = same[0].sign.on.clone();
    for f in &same {
        if let Some(t) = tx.by::<Trouble>("about", &("Invented", &f.sign.on), None, 1)?.items.pop() {
            about = t.about;
        }
    }
    let place = same[0].place.clone();
    note(tx, TroubleKind::Invented, &about, &place, at, same.into_iter().map(|f| f.sign).collect())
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
