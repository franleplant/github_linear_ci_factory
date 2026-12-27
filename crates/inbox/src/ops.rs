//! Reading and clearing an inbox (NAV-3).

use crate::model::*;
use crate::routes;
use crate::sort::{Groups, Sources};
use crate::tell::changed;
use kernel::op::RefusalCode;
use kernel::*;
use rules::inbox as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const BACK: &str = "inbox.back";
pub const FORGET: &str = "inbox.forget";
/// How long what is done can still be looked up.
const KEPT: u64 = 90 * 24 * 60 * 60 * 1000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum InboxPart {
    /// What is in front of you.
    #[default]
    Open,
    /// What you put off, and is not back yet.
    Later,
    /// What was cleared in the last 90 days.
    Done,
}

/// One thing that happened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Notification")]
pub struct Shown {
    /// What happened, in one sentence.
    pub what: String,
    pub kind: Kind,
    /// Why you were told.
    pub why: Why,
    /// Whoever did it. Absent if Plumbline did it by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// How many times it happened.
    pub times: u64,
    /// Milliseconds since 1970.
    pub at: u64,
    /// It waits for something to be done, and clears itself when it is.
    pub waits: bool,
    pub open: bool,
}
/// Everything you were told about one object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct InboxItem {
    /// The object, such as `pull:12`.
    pub about: String,
    /// What the object is called now.
    pub title: Option<String>,
    /// Newest first.
    pub notifications: Vec<Shown>,
    pub part: InboxPart,
    /// When it last came to the top, in milliseconds since 1970.
    pub at: u64,
    /// Put off until then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<u64>,
    /// When it was done.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub done: Option<u64>,
    /// You cleared it. Otherwise it was dealt with elsewhere and cleared itself.
    pub by_hand: bool,
    /// It asks the same question as this object, which comes before it on this page. One answer can
    /// settle all of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub same_as: Option<String>,
    /// The same thing happened to it and to at least two others, by the same member, and none of
    /// them waits for you. This is the first of them on this page. Whoever shows an inbox can show
    /// them as one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alike_to: Option<String>,
}

pub(crate) fn me(v: &View) -> Result<String, Fault> {
    let me = v.actor().member.clone();
    if me.is_empty() { Err(Fault::refuse(RefusalCode::SignIn, "Sign in to see your inbox.")) } else { Ok(me) }
}
fn part(item: &Item, now: u64) -> InboxPart {
    match () {
        () if !item.is_open() => InboxPart::Done,
        () if item.is_shown(now) => InboxPart::Open,
        () => InboxPart::Later,
    }
}
/// Only the lines about places that whoever asks can read now. Nothing if there are none (G8).
fn show(v: &View, item: Item) -> Result<Option<InboxItem>, Fault> {
    let part = part(&item, v.now());
    let mut notifications = Vec::new();
    for l in item.lines.into_iter().rev().filter(|l| l.open || part == InboxPart::Done) {
        if v.level(&l.place)? < Level::Read {
            continue;
        }
        let (waits, open) = (l.waits_for.is_some(), l.open);
        notifications.push(Shown {
            what: l.what,
            kind: l.kind,
            why: l.why,
            by: l.by,
            times: l.times,
            at: l.at,
            waits,
            open,
        });
    }
    if notifications.is_empty() {
        return Ok(None);
    }
    Ok(Some(InboxItem {
        title: (v.service::<Sources>()?.title)(v, &item.about)?,
        about: item.about,
        notifications,
        part,
        at: item.until.unwrap_or(item.at),
        until: item.until.filter(|_| part == InboxPart::Later),
        done: item.done,
        by_hand: item.by_hand,
        same_as: None,
        alike_to: None,
    }))
}
/// Says of each question which one before it asks the same (NAV-14).
fn mark_same(v: &View, items: &mut [InboxItem]) -> Result<(), Fault> {
    let all: Vec<String> = items.iter().filter(|i| i.part != InboxPart::Done).map(|i| i.about.clone()).collect();
    for same in (v.service::<Sources>()?.same)(v, &all)? {
        let mut first: Option<String> = None;
        for i in items.iter_mut().filter(|i| same.contains(&i.about)) {
            match &first {
                Some(f) => i.same_as = Some(f.clone()),
                None => first = Some(i.about.clone()),
            }
        }
    }
    Ok(())
}

/// So many things that happened alike, such as many agents handed over at once, are one row.
const ALIKE: usize = 3;
/// What makes news alike: what happened, by whom, and to which kind of object. Nothing for an item
/// that tells more than one thing, or that waits for something.
type News = (String, String, Option<String>);
fn news<'a>(about: &str, mut lines: impl Iterator<Item = (&'a str, Option<&'a Author>, bool)>) -> Option<News> {
    let ((what, by, false), None) = (lines.next()?, lines.next()) else { return None };
    Some((about.split(':').next()?.to_owned(), what.to_owned(), by.map(|a| a.member.clone())))
}
/// Says of news which one before it is alike, where there are enough of them.
fn mark_alike(items: &mut [InboxItem]) {
    let mut all = BTreeMap::<News, Vec<usize>>::new();
    for (n, i) in items.iter().enumerate().filter(|(_, i)| i.same_as.is_none()) {
        let lines = i.notifications.iter().map(|l| (l.what.as_str(), l.by.as_ref(), l.waits));
        if let Some(k) = news(&i.about, lines) {
            all.entry(k).or_default().push(n);
        }
    }
    for alike in all.into_values().filter(|a| a.len() >= ALIKE) {
        let first = items[alike[0]].about.clone();
        for n in &alike[1..] {
            items[*n].alike_to = Some(first.clone());
        }
    }
}
/// The open questions in someone's inbox that ask the same as this one, and this one, the one that was
/// asked first ahead. Nothing if no other does.
fn same_as(
    v: &View,
    member: &str,
    about: &str,
    same: fn(&View, &[String]) -> Result<Groups, Fault>,
) -> Result<Vec<String>, Fault> {
    let kind = about.split(':').next();
    let mut all = vec![about.to_owned()];
    for index in ["open", "later"] {
        for item in v.by::<Item>(index, &(member,), None, usize::MAX)?.items {
            if item.about != about && item.about.split(':').next() == kind {
                all.push(item.about);
            }
        }
    }
    let groups = same(v, &all)?;
    Ok(groups.into_iter().find(|g| g.iter().any(|a| a == about)).unwrap_or_default())
}
/// Whether someone has a question in their inbox that was asked before this one, reads the same, and is
/// still open (NAV-14).
pub(crate) fn asked_already(v: &View, member: &str, about: &str) -> Result<bool, Fault> {
    Ok(same_as(v, member, about, v.service::<Sources>()?.sounds_same)?.iter().skip(1).any(|a| a == about))
}
/// How many other open questions in someone's inbox ask the same as this one.
pub(crate) fn same_open(v: &View, member: &str, about: &str) -> Result<usize, Fault> {
    Ok(same_as(v, member, about, v.service::<Sources>()?.same)?.len().saturating_sub(1))
}

/// Those that were put off and whose time has come. Their timer may not have rung yet.
fn back(v: &View, me: &str) -> Result<Vec<Item>, Fault> {
    let mut all = Vec::new();
    let mut after = None;
    loop {
        let page = v.by::<Item>("later", &(me,), after.as_deref(), 50)?;
        for item in page.items {
            if !item.is_shown(v.now()) {
                return Ok(all);
            }
            all.push(item);
        }
        match page.next {
            Some(next) => after = Some(next),
            None => return Ok(all),
        }
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ListIn {
    /// `open` if left out.
    #[serde(default)]
    pub part: InboxPart,
    /// Only items with something of this kind.
    #[serde(default)]
    pub kind: Option<Kind>,
    /// From the previous page.
    #[serde(default)]
    pub after: Option<String>,
    /// How many at most, up to 100. 50 if left out.
    #[serde(default)]
    pub limit: Option<usize>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Inbox {
    /// Newest first. Those put off: soonest first.
    pub items: Vec<InboxItem>,
    /// Pass as `after` to get the next page. Absent when this is the last one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
    /// Pass it on when clearing, so that what arrives after you read this is not cleared with it.
    pub seen: u64,
}
operation!(List: ListIn => Inbox, "inbox.list", "Inbox", "What needs you or happened to what you follow, one item for each object, each with why you were told. What is dealt with elsewhere clears itself.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Inbox, Fault> {
        let me = me(v)?;
        let limit = i.limit.unwrap_or(50).clamp(1, 100);
        let index = match i.part {
            InboxPart::Open => "open",
            InboxPart::Later => "later",
            InboxPart::Done => "done",
        };
        let mut found = Vec::new();
        if i.part == InboxPart::Open && i.after.is_none() {
            found = back(v, &me)?;
            found.sort_by_key(|i| std::cmp::Reverse(i.until));
        }
        let mut after = i.after;
        let mut items = Vec::new();
        loop {
            let page = v.by::<Item>(index, &(&me,), after.as_deref(), limit.saturating_sub(items.len()).max(1))?;
            found.extend(page.items);
            for item in found.drain(..) {
                if part(&item, v.now()) == i.part
                    && let Some(s) = show(v, item)?
                    && i.kind.is_none_or(|k| s.notifications.iter().any(|n| n.kind == k))
                {
                    items.push(s);
                }
            }
            after = page.next;
            if after.is_none() || items.len() >= limit {
                break;
            }
        }
        mark_same(v, &mut items)?;
        mark_alike(&mut items);
        Ok(Inbox { items, next: after, seen: seen(v)? })
    }
}
/// How far the log was sorted. An inbox has nothing later than this.
pub(crate) fn seen(v: &View) -> Result<u64, Fault> {
    kernel::follow::heard(v, crate::sort::NAME)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Nothing {}
/// How much is in an inbox. Counting ends at 100.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InboxCount {
    pub open: usize,
    /// Those with something that waits for you to do it.
    pub waiting: usize,
    /// How many things there are to look at. Items that ask the same count once, and so does the same
    /// thing that happened to at least three objects.
    #[serde(default)]
    pub rows: usize,
    /// How many of those wait for you to do something.
    #[serde(default)]
    pub waiting_rows: usize,
}
operation!(Count: Nothing => InboxCount, "inbox.count", "Count your inbox", "How many items are open in your inbox, and how many of them wait for you to do something.");
impl Query for Count {
    fn run(v: &View, _: Nothing) -> Result<InboxCount, Fault> {
        const MOST: usize = 100;
        let me = me(v)?;
        let mut all = back(v, &me)?;
        all.extend(v.by::<Item>("open", &(&me,), None, MOST)?.items);
        let mut n = InboxCount { open: 0, waiting: 0, rows: 0, waiting_rows: 0 };
        let mut alike = BTreeMap::<News, usize>::new();
        let mut waits = Vec::new();
        for item in all.into_iter().take(MOST) {
            let mut seen = Vec::new();
            for l in item.lines.into_iter().filter(|l| l.open) {
                if v.level(&l.place)? >= Level::Read {
                    seen.push(l);
                }
            }
            let is_waiting = seen.iter().any(|l| l.waits_for.is_some());
            n.open += usize::from(!seen.is_empty());
            n.waiting += usize::from(is_waiting);
            let lines = seen.iter().map(|l| (l.what.as_str(), l.by.as_ref(), l.waits_for.is_some()));
            match news(&item.about, lines) {
                Some(k) => *alike.entry(k).or_default() += 1,
                None => n.rows += usize::from(!seen.is_empty()),
            }
            if is_waiting {
                waits.push(item.about);
            }
        }
        n.rows += alike.into_values().map(|many| if many >= ALIKE { 1 } else { many }).sum::<usize>();
        // Each question counts once, however many ask it.
        let same = (v.service::<Sources>()?.same)(v, &waits)?;
        let again: usize = same.iter().map(|g| g.len().saturating_sub(1)).sum();
        n.rows = n.rows.saturating_sub(again);
        n.waiting_rows = n.waiting.saturating_sub(again);
        Ok(n)
    }
}

/// Notes that an item is done if nothing in it is open any more.
pub(crate) fn finish(tx: &mut Tx, item: &mut Item, by_hand: bool) -> Result<(), Fault> {
    if item.is_open() || item.done.is_some() {
        return Ok(());
    }
    let now = tx.now();
    (item.done, item.until, item.by_hand) = (Some(now), None, by_hand);
    let which = json!({ "member": item.member, "about": item.about, "done": now });
    tx.at(FORGET, &Scope::member(&item.member), which, now.saturating_add(KEPT))?;
    Ok(())
}
pub fn forget(tx: &mut Tx, which: &Value) -> Result<(), Fault> {
    let text = |k: &str| which[k].as_str().unwrap_or_default().to_owned();
    let item = tx.get::<Item>(&(text("member"), text("about")))?;
    // It may have been opened and done again since.
    match item.filter(|i| i.done.is_some() && i.done == which["done"].as_u64()) {
        Some(item) => tx.remove(&item),
        None => Ok(()),
    }
}

/// Your items about these objects.
fn mine(tx: &Tx, about: &[String]) -> Result<Vec<Item>, Fault> {
    let me = me(tx)?;
    if about.is_empty() {
        return Err(Fault::invalid("Say which items, by the objects they are about."));
    }
    let mut all = Vec::new();
    for a in about {
        let item = tx.get::<Item>(&(me.clone(), a.clone()))?;
        all.push(item.ok_or_else(|| Fault::not_found("such item in your inbox"))?);
    }
    Ok(all)
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct InboxChanged {
    /// The items that changed, by the objects they are about.
    pub changed: Vec<String>,
}
/// Saves those that `change` changed, and says so once.
fn each(
    tx: &mut Tx,
    items: Vec<Item>,
    change: impl Fn(&mut Tx, &mut Item) -> Result<(), Fault>,
) -> Result<InboxChanged, Fault> {
    let mut out = Vec::new();
    for old in items {
        let mut new = old.clone();
        change(tx, &mut new)?;
        if new != old {
            tx.put(&new)?;
            out.push(new.about);
        }
    }
    if !out.is_empty() {
        let me = tx.actor().member.clone();
        changed(tx, &me)?;
    }
    Ok(InboxChanged { changed: out })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ClearIn {
    /// The objects of the items, such as `pull:12`. All open ones, if left out.
    #[serde(default)]
    pub about: Option<Vec<String>>,
    /// `seen` from the inbox as you read it. What arrived later stays.
    pub seen: u64,
}
operation!(Clear: ClearIn => InboxChanged, "inbox.clear", "Clear", "Takes items out of your inbox. They come back when something new happens. What you were asked to do is still yours to do.");
impl Command for Clear {
    fn run(tx: &mut Tx, i: ClearIn) -> Result<InboxChanged, Fault> {
        let items = match &i.about {
            Some(about) => mine(tx, about)?,
            None => {
                let me = me(tx)?;
                let mut all = back(tx, &me)?;
                all.extend(tx.by::<Item>("open", &(&me,), None, usize::MAX)?.items);
                all
            }
        };
        each(tx, items, |tx, item| {
            for l in item.lines.iter_mut().filter(|l| l.open) {
                l.open = rule::stays(true, l.seq, i.seen);
                l.cleared = (!l.open).then_some(tx.now());
            }
            routes::take_back(tx, &item.about, Some(&item.member), |o| {
                o.app && !rule::stays(true, o.line.seq, i.seen)
            })?;
            finish(tx, item, true)
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutOffIn {
    /// The objects of the items, such as `pull:12`.
    pub about: Vec<String>,
    /// When they come back, in milliseconds since 1970.
    pub until: u64,
}
operation!(PutOff: PutOffIn => InboxChanged, "inbox.put_off", "Put off", "Takes items out of the way until a time. They come back sooner if you are asked for something new about them.");
impl Command for PutOff {
    fn run(tx: &mut Tx, i: PutOffIn) -> Result<InboxChanged, Fault> {
        if i.until <= tx.now() {
            return Err(Fault::invalid("Choose a time that is still to come."));
        }
        let items = mine(tx, &i.about)?;
        if items.iter().any(|i| !i.is_open()) {
            return Err(Fault::conflict("Some of these are done already. Bring them back first."));
        }
        let me = Scope::member(&tx.actor().member);
        tx.at(BACK, &me, json!({ "member": tx.actor().member }), i.until)?;
        each(tx, items, |tx, item| {
            item.until = Some(i.until);
            // Whoever puts it off has seen it.
            routes::take_back(tx, &item.about, Some(&item.member), |o| o.app)?;
            Ok(())
        })
    }
}
/// Moves what is back to the top, and tells open pages.
pub fn is_back(tx: &mut Tx, which: &Value) -> Result<(), Fault> {
    let member = which["member"].as_str().unwrap_or_default().to_owned();
    let items = back(tx, &member)?;
    if items.is_empty() {
        return Ok(());
    }
    for mut item in items {
        item.at = item.until.take().unwrap_or(item.at);
        tx.put(&item)?;
    }
    changed(tx, &member)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BringBackIn {
    /// The objects of the items, such as `pull:12`.
    pub about: Vec<String>,
}
operation!(BringBack: BringBackIn => InboxChanged, "inbox.bring_back", "Bring back", "Puts items that were cleared or put off in front of you again. What was dealt with in the meantime stays done.");
impl Command for BringBack {
    fn run(tx: &mut Tx, i: BringBackIn) -> Result<InboxChanged, Fault> {
        let items = mine(tx, &i.about)?;
        for item in items.iter().filter(|i| !i.is_open()) {
            if item.lines.iter().all(|l| l.settled) {
                return Err(Fault::conflict("This was dealt with, so there is nothing left to bring back."));
            }
        }
        each(tx, items, |_, item| {
            if !item.is_open() {
                // All that was cleared the last time, and not what was cleared before that.
                let last = item.lines.iter().filter(|l| !l.settled).filter_map(|l| l.cleared).max();
                for l in item.lines.iter_mut().filter(|l| !l.settled && l.cleared == last) {
                    (l.open, l.cleared) = (true, None);
                }
            }
            (item.until, item.done, item.by_hand) = (None, None, false);
            Ok(())
        })
    }
}
