//! Telling someone, and taking it back once it is dealt with. For `Sources::hear`, as the system.

use crate::follow;
use crate::model::*;
use crate::routes;
use kernel::tx::Happened;
use kernel::*;
use rules::inbox as rule;
use std::collections::BTreeSet;

/// The most lines an item has. Older news makes room for what is new.
const LINES: usize = 40;

/// Something to tell someone.
#[derive(Clone, Debug)]
pub struct Notice {
    /// The object it is about. Everything about one object is one item.
    pub about: String,
    /// Where what happened can be read. Only who can read it is told.
    pub place: Scope,
    /// One sentence in Plumbline's words, without names of people or titles, which are shown beside it.
    pub what: String,
    pub kind: Kind,
    /// If it waits for something to be done: any name for that, to give to [`settled`] then.
    pub waits_for: Option<String>,
}

fn source(h: &Happened, by: Option<&Member>) -> Source {
    match by {
        None => Source::Plumbline,
        Some(m) if m.is_agent() || h.actor.client.is_some() || h.actor.run.is_some() => Source::Agent,
        Some(_) => Source::Person,
    }
}

/// Tells one member, unless they did it themselves, muted it, or cannot read it (G8).
pub fn tell(tx: &mut Tx, h: &Happened, to: &str, why: Why, n: &Notice) -> Result<(), Fault> {
    tell_quietly(tx, h, to, why, n, 0)
}

/// The same for someone who does not want to be disturbed until a time (CHAT-11).
pub fn tell_quietly(tx: &mut Tx, h: &Happened, to: &str, why: Why, n: &Notice, quiet_until: u64) -> Result<(), Fault> {
    let own = h.actor.member == to;
    let kind = n.kind.into();
    let following = match &why {
        // Worked out already, for whoever is told because of it.
        Why::Follows(_) => Some(rule::Following::On),
        _ => follow::chosen(tx, to, &n.about, &n.place)?.map(|f| f.following.into()),
    };
    if !rule::is_told(own, kind, following) || tx.level_for(&Actor::member(to, "system"), &n.place)? < Level::Read {
        return Ok(());
    }
    let by = tx.get::<Member>(&h.actor.member)?;
    let line = Line {
        what: n.what.clone(),
        kind: n.kind,
        why,
        by: by.is_some().then(|| h.actor.author()),
        place: n.place.clone(),
        seq: h.seq,
        at: h.at,
        times: 1,
        waits_for: n.waits_for.clone(),
        open: true,
        cleared: None,
        settled: false,
    };
    let routes = routes::send(tx, to, &n.about, &line, source(h, by.as_ref()), quiet_until)?;
    if kind.is_for_them() {
        follow::takes_part(tx, to, &n.about, h.at)?;
    }
    match routes {
        r if r.app => add(tx, h.at, to, &n.about, line),
        r if r.browser => changed(tx, to),
        _ => Ok(()),
    }
}

/// Tells someone what they asked to be told, also when they muted it, unless they cannot read it any
/// more. It goes the ways that a request from a person does, because it is one of their own.
pub(crate) fn remind(tx: &mut Tx, to: &str, about: &str, why: Why, what: &str) -> Result<(), Fault> {
    let place = tx.as_system("whether they can read it is asked just below", |tx| tx.place_of(about))?;
    let Some(place) = place else { return Ok(()) };
    if tx.level_for(&Actor::member(to, "system"), &place)? < Level::Read {
        return Ok(());
    }
    let (at, seq) = (tx.now(), tx.seq());
    let line = Line {
        what: what.into(),
        kind: Kind::Request,
        why,
        by: None,
        place,
        seq,
        at,
        times: 1,
        waits_for: None,
        open: true,
        cleared: None,
        settled: false,
    };
    match routes::send(tx, to, about, &line, Source::Person, 0)? {
        r if r.app => add(tx, at, to, about, line),
        r if r.browser => changed(tx, to),
        _ => Ok(()),
    }
}

/// Puts a line in someone's inbox.
fn add(tx: &mut Tx, at: u64, to: &str, about: &str, new: Line) -> Result<(), Fault> {
    let key = (to.to_owned(), about.to_owned());
    let mut item = tx.get::<Item>(&key)?.unwrap_or(Item {
        member: to.into(),
        about: about.into(),
        lines: vec![],
        at,
        until: None,
        done: None,
        by_hand: false,
    });
    let same = |l: &Line| l.open && l.what == new.what && l.kind == new.kind && l.waits_for == new.waits_for;
    // Someone can be told of one thing for two reasons, such as that it is theirs and that they manage
    // it. It still happened once, and the first reason is the nearer one.
    if item.lines.iter().any(|l| same(l) && l.seq == new.seq) {
        return Ok(());
    }
    let before = item.lines.iter().position(same).map(|i| item.lines.remove(i));
    let times = before.map_or(0, |l| l.times).saturating_add(1);
    item.until = rule::put_off_after(item.until, new.kind.into());
    item.lines.push(Line { times, ..new });
    shorten(&mut item.lines);
    (item.at, item.done) = (at, None);
    tx.put(&item)?;
    changed(tx, to)
}

/// What is closed goes first, then old news. What waits for something always stays.
fn shorten(lines: &mut Vec<Line>) {
    while lines.len() > LINES {
        let last = lines.len() - 1;
        let closed = lines.iter().position(|l| !l.open);
        let Some(i) = closed.or_else(|| lines[..last].iter().position(|l| l.waits_for.is_none())) else { return };
        lines.remove(i);
    }
}

pub(crate) fn changed(tx: &mut Tx, member: &str) -> Result<(), Fault> {
    tx.emit(&Scope::member(member), &subject(member), &Changed { member: member.into() })
}

/// Tells everyone who follows an object, or what it is in, except those `told` already.
pub fn news(tx: &mut Tx, h: &Happened, about: &str, place: &Scope, what: &str) -> Result<(), Fault> {
    let n = Notice { about: about.into(), place: place.clone(), what: what.into(), kind: Kind::News, waits_for: None };
    for (member, through) in follow::followers(tx, about, place)? {
        // They heard of the same event for a better reason.
        let told = tx.get::<Item>(&(member.clone(), about.to_owned()))?;
        let sent = routes::is_sent(tx, &member, about, h.seq)?;
        if sent || told.is_some_and(|i| i.lines.iter().any(|l| l.open && l.seq == h.seq)) {
            continue;
        }
        tell(tx, h, &member, Why::Follows(through), &n)?;
    }
    Ok(())
}

/// Closes the lines about an object that match for good, for one member or for everyone. An item
/// with nothing open left has cleared itself (NAV-3).
fn close(tx: &mut Tx, about: &str, who: Option<&str>, matches: impl Fn(&Line) -> bool) -> Result<(), Fault> {
    let items = match who {
        Some(m) => tx.get::<Item>(&(m.to_owned(), about.to_owned()))?.into_iter().collect(),
        None => tx.by::<Item>("about", &(about,), None, usize::MAX)?.items,
    };
    routes::take_back(tx, about, who, |o| matches(&o.line))?;
    for mut item in items {
        let (mut any, was_open) = (false, item.is_open());
        for l in item.lines.iter_mut().filter(|l| !l.settled && matches(l)) {
            (l.open, l.settled, any) = (false, true, true);
        }
        if any {
            crate::ops::finish(tx, &mut item, false)?;
            tx.put(&item)?;
        }
        if any && was_open {
            changed(tx, &item.member)?;
        }
    }
    Ok(())
}

/// What was waited for is done, or not needed any more: by one member, or for everyone.
pub fn settled(tx: &mut Tx, about: &str, who: Option<&str>, waits_for: impl Fn(&str) -> bool) -> Result<(), Fault> {
    close(tx, about, who, |l| l.waits_for.as_deref().is_some_and(&waits_for))
}

/// Nothing about this object matters any more, because it was closed or merged. What people wrote
/// to each other still does, and so does what they asked to be reminded of.
pub fn over(tx: &mut Tx, about: &str) -> Result<(), Fault> {
    close(tx, about, None, |l| l.kind != Kind::Mention && l.why != Why::Reminded)
}

/// Those who can do what needs manage access at a place: whoever was given it there, or else the
/// owners and administrators.
pub fn managers(tx: &Tx, place: &Scope) -> Result<BTreeSet<String>, Fault> {
    let mut all = BTreeSet::new();
    for g in tx.list::<Grant>(&(&place.0,), None, usize::MAX)?.items {
        if g.level < Level::Manage {
            continue;
        }
        match g.subject {
            Subject::Member(m) => drop(all.insert(m)),
            Subject::Team(t) => all.extend(team(tx, &t)?),
        }
    }
    all.retain(|m| matches!(tx.get::<Member>(m), Ok(Some(m)) if m.is_active_person()));
    if all.is_empty() {
        for role in [Role::Owner, Role::Admin] {
            let key = (u64::from(u8::MAX - rules::access::rank(role)), false);
            all.extend(tx.by::<Member>("role", &key, None, usize::MAX)?.items.into_iter().map(|m| m.id));
        }
    }
    Ok(all)
}
pub fn team(tx: &Tx, team: &str) -> Result<Vec<String>, Fault> {
    Ok(tx.everyone_in(team)?.into_iter().collect())
}
