//! What a ticket asked for before someone changed it (TKT-1, NAV-15). Agents make tickets clearer, and they also make
//! them ask for less. Whoever wrote a ticket hears of that, reads what is different, and puts it back or agrees.

use crate::life::load;
use crate::model::{Category, Criterion, Ticket, said};
use crate::operation;
use crate::ops::ASKS;
use crate::versions::{Fate, Stretch};
use kernel::access::Member;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeSet;

/// Edits by one member that are closer together than this are one.
const PAUSE: u64 = 10 * 60 * 1000;
/// So many are looked through.
const LOOK: usize = 200;
/// So many are shown at once.
const SHOWN: usize = 20;
/// Two texts whose numbers of words multiply to more than this are not compared word by word.
const WORDS: usize = 4_000_000;

/// The parts that say what is asked for.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AskedFor")]
pub struct Words {
    pub title: String,
    pub description: String,
    pub criteria: Vec<String>,
}
impl Words {
    pub fn of(t: &Ticket) -> Self {
        let criteria = t.criteria.iter().map(|c: &Criterion| c.text.clone()).collect();
        Words { title: t.title.clone(), description: t.description.clone(), criteria }
    }
    fn part(&self, n: usize) -> Vec<&str> {
        match n {
            0 => vec![&self.title],
            1 => vec![&self.description],
            _ => self.criteria.iter().map(String::as_str).collect(),
        }
    }
    fn take(&mut self, n: usize, from: &Words) {
        match n {
            0 => self.title.clone_from(&from.title),
            1 => self.description.clone_from(&from.description),
            _ => self.criteria.clone_from(&from.criteria),
        }
    }
}
/// What a ticket asked for until someone changed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Wording {
    pub ticket: String,
    pub team: String,
    /// Counts from 1.
    pub n: u64,
    pub was: Words,
    pub origin: Origin,
    /// Who changed it then, and when they began and stopped.
    pub by: Author,
    pub at: u64,
    pub last: u64,
}
impl Record for Wording {
    const TABLE: &'static str = "ticket_wording";
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        // Latest first.
        (self.ticket.clone(), u64::MAX - self.n)
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
/// A person who said that a ticket asks for the right thing, although an agent had changed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketAgreed")]
pub struct Agreed {
    pub by: Author,
    pub at: u64,
    /// How many times it had been changed then.
    pub n: u64,
}

/// Whose words an agent changed, until they agree or have them back. Only they can see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AskedBack {
    pub ticket: String,
    pub member: String,
    pub at: u64,
}
impl Record for AskedBack {
    const TABLE: &'static str = "ticket_asked_back";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.ticket.clone(), self.member.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![record::index("member", (&self.member, u64::MAX - self.at))]
    }
}
/// Notes who has to say whether it is right, now that it reads like this.
fn ask(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    let now = reworded(tx, t)?.filter(|r| r.difference.less);
    let whose = now.as_ref().map(|r| r.whose.clone()).unwrap_or_default();
    for a in tx.list::<AskedBack>(&(&t.id,), None, usize::MAX)?.items {
        if !whose.contains(&a.member) {
            tx.remove(&a)?;
        }
    }
    let at = now.map_or(0, |r| r.at);
    whose.into_iter().try_for_each(|member| tx.put(&AskedBack { ticket: t.id.clone(), member, at }))
}
/// Tickets in which an agent changed what this member had asked for, the latest first.
pub fn asked_back(v: &View, member: &str, most: usize) -> Result<Vec<(Ticket, Reworded)>, Fault> {
    let mut all = Vec::new();
    for a in v.by::<AskedBack>("member", &(member,), None, most)?.items {
        let Some(t) = v.get::<Ticket>(&a.ticket)?.filter(|t| t.category != Category::Cancelled) else { continue };
        if let Some(r) = reworded(v, &t)?.filter(|r| r.difference.less) {
            all.push((t, r));
        }
    }
    Ok(all)
}

/// Keeps what it asked for, if that is different now.
pub(crate) fn keep(tx: &mut Tx, old: &Ticket, new: &Ticket) -> Result<(), Fault> {
    let was = Words::of(old);
    if was == Words::of(new) {
        return Ok(());
    }
    let (by, now) = (tx.actor().author(), tx.now());
    tx.as_system("whoever may edit it leaves what it said before", |tx| {
        let last = tx.list::<Wording>(&(&old.id,), None, 1)?.items.pop();
        let agreed = new.agreed.as_ref().map_or(0, |a| a.n);
        let n = last.as_ref().map_or(0, |w| w.n) + 1;
        let same = |w: &Wording| w.by == by && now.saturating_sub(w.last) < PAUSE && w.n > agreed;
        tx.put(&match last.filter(same) {
            Some(w) => Wording { last: now, ..w },
            None => Wording {
                ticket: old.id.clone(),
                team: old.team.clone(),
                n,
                was,
                origin: old.origin.clone(),
                by,
                at: now,
                last: now,
            },
        })?;
        ask(tx, new)
    })
}
/// The ticket goes to another team, and this with it.
pub(crate) fn moved(tx: &mut Tx, ticket: &str, team: &str) -> Result<(), Fault> {
    for w in tx.list::<Wording>(&(ticket,), None, usize::MAX)?.items {
        tx.put(&Wording { team: team.to_owned(), ..w })?;
    }
    Ok(())
}
pub(crate) fn removed(tx: &mut Tx, ticket: &str) -> Result<(), Fault> {
    for w in tx.list::<Wording>(&(ticket,), None, usize::MAX)?.items {
        tx.remove(&w)?;
    }
    for a in tx.list::<AskedBack>(&(ticket,), None, usize::MAX)?.items {
        tx.remove(&a)?;
    }
    Ok(())
}

/// What is different in what a ticket asks for. A part that is the same is left out.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AskedDifference")]
pub struct Difference {
    /// The title from before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The title from after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title_now: Option<String>,
    /// The description, with what was written and what was taken out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Vec<Stretch>>,
    /// The acceptance criteria from before, each the same or taken out, and then the new ones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criteria: Option<Vec<Stretch>>,
    /// Something that was asked for is not there any more, or reads differently. Otherwise something was only added.
    pub less: bool,
}
impl Difference {
    fn between(was: &Words, now: &Words) -> Option<Self> {
        if was == now {
            return None;
        }
        let description = (was.description != now.description).then(|| stretches(&was.description, &now.description));
        let gone = |s: &Stretch| s.fate == Fate::Removed && !s.text.trim().is_empty();
        let less = was.title != now.title
            || description.iter().flatten().any(gone)
            || was.criteria.iter().any(|c| !now.criteria.contains(c));
        Some(Difference {
            title: (was.title != now.title).then(|| was.title.clone()),
            title_now: (was.title != now.title).then(|| now.title.clone()),
            description,
            criteria: (was.criteria != now.criteria).then(|| {
                let fate = |c: &String| if now.criteria.contains(c) { Fate::Same } else { Fate::Removed };
                let old = was.criteria.iter().map(|c| Stretch { fate: fate(c), text: c.clone() });
                let new = now.criteria.iter().filter(|c| !was.criteria.contains(c));
                old.chain(new.map(|c| Stretch { fate: Fate::Added, text: c.clone() })).collect()
            }),
            less,
        })
    }
}

impl Difference {
    /// The parts as they were, as tickets.update takes them.
    pub fn back(&self) -> serde_json::Value {
        let mut all = serde_json::Map::new();
        if let Some(t) = &self.title {
            all.insert("title".into(), json!(t));
        }
        if let Some(d) = &self.description {
            let was = d.iter().filter(|s| s.fate != Fate::Added);
            all.insert("description".into(), json!(was.map(|s| s.text.as_str()).collect::<String>()));
        }
        if let Some(c) = &self.criteria {
            let was = c.iter().filter(|s| s.fate != Fate::Added);
            all.insert("criteria".into(), json!(was.map(|s| s.text.as_str()).collect::<Vec<_>>()));
        }
        all.into()
    }
    /// The first places where something is gone, each with what stands there now.
    pub fn in_short(&self) -> String {
        const PLACES: usize = 4;
        let pair = |was: &str, is: &str| match is.trim() {
            "" => format!("Before: {}\nNow nothing of that.", cut(was)),
            is => format!("Before: {}\nNow: {}", cut(was), cut(is)),
        };
        let mut all: Vec<String> = self.title.iter().zip(&self.title_now).map(|(was, is)| pair(was, is)).collect();
        let text = self.description.as_deref().unwrap_or_default();
        for (n, s) in text.iter().enumerate().filter(|(_, s)| s.fate == Fate::Removed && !s.text.trim().is_empty()) {
            all.push(pair(&s.text, text.get(n + 1).filter(|x| x.fate == Fate::Added).map_or("", |x| &x.text)));
        }
        let those = |fate: Fate| {
            let all = self.criteria.iter().flatten().filter(|s| s.fate == fate);
            all.map(|s| s.text.as_str()).collect::<Vec<_>>().join("; ")
        };
        if !those(Fate::Removed).is_empty() {
            all.push(pair(&those(Fate::Removed), &those(Fate::Added)));
        }
        let more = all.len().saturating_sub(PLACES);
        all.truncate(PLACES);
        if more > 0 {
            all.push(format!("And {more} more."));
        }
        all.join("\n\n")
    }
}
fn cut(s: &str) -> String {
    const MOST: usize = 300;
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > MOST { s.chars().take(MOST).chain(['…']).collect() } else { s }
}

/// What agents and programs made of what a person had asked for, as long as no person agreed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RewordedByAgent")]
pub struct Reworded {
    /// The agents and programs, the last one first.
    pub by: Vec<Author>,
    /// When it was last changed.
    pub at: u64,
    /// Which version of its words this is about. tickets.agree asks for it.
    pub version: u64,
    /// The people whose words these were.
    pub whose: Vec<String>,
    #[serde(flatten)]
    pub difference: Difference,
}
fn is_agent(v: &View, member: &str) -> Result<bool, Fault> {
    v.as_system("only what kind of member it is", |v| {
        Ok(v.get::<Member>(&member.to_owned())?.is_some_and(|m| m.is_agent()))
    })
}
/// Themselves, and not a program that acts for them.
fn in_person(v: &View, by: &Author) -> Result<bool, Fault> {
    Ok(by.run.is_none() && by.client.is_none() && !is_agent(v, &by.member)?)
}
/// When a person last changed what a ticket asks for.
pub fn changed_by_a_person(v: &View, ticket: &str) -> Result<Option<u64>, Fault> {
    for w in v.list::<Wording>(&(ticket,), None, usize::MAX)?.items {
        if in_person(v, &w.by)? {
            return Ok(Some(w.last));
        }
    }
    Ok(None)
}
/// Each time someone changes what it asks for, this is another number.
fn version(t: &Ticket) -> u64 {
    ASKS.iter().filter_map(|f| t.changed.get(*f)).copied().max().unwrap_or(t.created_seq)
}
/// Whose wish a part is, who wrote it, and who made something else of it since.
struct Voice {
    of: Author,
    /// `None` if only agents ever said this.
    whose: Option<String>,
    since: Vec<(u64, Author)>,
}
/// Each part is compared with what a person last made of it, so an agent's change to one part is not hidden by a
/// person's change to another. What only agents wrote is nobody's wish that could be lost. A program that writes for
/// a person and then corrects itself takes nothing away from them.
pub fn reworded(v: &View, t: &Ticket) -> Result<Option<Reworded>, Fault> {
    if !ASKS.iter().any(|f| t.changed.get(*f).is_some_and(|s| *s > t.created_seq)) {
        return Ok(None);
    }
    let now = Words::of(t);
    let agreed = t.agreed.as_ref();
    let mut all = v.list::<Wording>(&(&t.id,), None, LOOK)?.items;
    all.retain(|w| agreed.is_none_or(|a| w.n > a.n));
    all.reverse();
    let Some(first) = all.first() else { return Ok(None) };
    let (mut was, mut before) = (first.was.clone(), first.was.clone());
    // What is not known any more is from whoever agreed last, or whoever made the ticket.
    let of = agreed.map_or(&t.created_by, |a| &a.by);
    let whose = (!is_agent(v, &of.member)?).then(|| of.member.clone());
    let mut voices = [(); 3].map(|()| Voice { of: of.clone(), whose: whose.clone(), since: vec![] });
    for (k, w) in all.iter().enumerate() {
        let after = all.get(k + 1).map_or(&now, |next| &next.was);
        let themselves = in_person(v, &w.by)?;
        for (n, voice) in voices.iter_mut().enumerate() {
            if before.part(n) == after.part(n) {
                continue;
            }
            if themselves || voice.whose.is_none() || voice.of == w.by && voice.since.is_empty() {
                let whose = if themselves { Some(w.by.member.clone()) } else { voice.whose.take() };
                was.take(n, after);
                *voice = Voice { of: w.by.clone(), whose, since: vec![] };
            } else {
                voice.since.push((w.last, w.by.clone()));
            }
        }
        before.clone_from(after);
    }
    let Some(difference) = Difference::between(&was, &now) else { return Ok(None) };
    let (mut whose, mut since) = (BTreeSet::new(), Vec::new());
    for (_, voice) in voices.into_iter().enumerate().filter(|(n, _)| was.part(*n) != now.part(*n)) {
        whose.extend(voice.whose);
        since.extend(voice.since);
    }
    since.sort_by_key(|(at, _)| u64::MAX - at);
    let at = since.first().map_or(0, |(at, _)| *at);
    let mut by: Vec<Author> = Vec::new();
    for (_, one) in since {
        if !by.iter().any(|b| (&b.member, &b.client) == (&one.member, &one.client)) {
            by.push(one);
        }
    }
    Ok(Some(Reworded { by, at, version: version(t), whose: whose.into_iter().collect(), difference }))
}
/// What it asked for before this member changed it since a time. Nothing in it if somebody else changed it meanwhile.
pub fn before(v: &View, t: &Ticket, member: &str, since: u64) -> Result<Option<Option<Words>>, Fault> {
    let all = v.list::<Wording>(&(&t.id,), None, LOOK)?.items;
    let mut first = None;
    let mut others = false;
    let mut mixed = false;
    for w in all.into_iter().take_while(|w| w.last >= since) {
        if w.by.member == member {
            mixed |= others;
            first = Some(w.was);
        } else {
            others = true;
        }
    }
    Ok(first.filter(|w| *w != Words::of(t)).map(|w| (!mixed).then_some(w)))
}

operation!(Agree: AgreeIn => Ticket, "tickets.agree", "Say what it asks for is right", "An agent or a program changed what a person had asked for in this ticket, and you say that it is right as it is now. To have something back instead, write it again with tickets.update. Only a person with write access does this.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgreeToTicketIn")]
pub struct AgreeIn {
    pub ticket: String,
    /// What you read, from `reworded` of tickets.get. Refused if it was changed again since.
    pub version: u64,
}
impl Command for Agree {
    fn run(tx: &mut Tx, i: AgreeIn) -> Result<Ticket, Fault> {
        let mut t = load(tx, &i.ticket)?;
        tx.require(&t.scope(), Level::Write)?;
        let me = tx.actor().clone();
        if version(&t) != i.version {
            return Err(Fault::conflict(
                "It was changed again since you looked. Read what it says now, and agree to that.",
            ));
        }
        if reworded(tx, &t)?.is_none() {
            return Ok(t);
        }
        let n = tx.list::<Wording>(&(&t.id,), None, 1)?.items.first().map_or(0, |w| w.n);
        t.agreed = Some(Agreed { by: me.author(), at: tx.now(), n });
        tx.put(&t)?;
        tx.as_system("nobody is asked any more", |tx| ask(tx, &t))?;
        tx.emit(&t.scope(), &t.subject(), &said::Agreed { ticket: t.id.clone() })?;
        Ok(t)
    }
}

operation!(Wordings: WordingsIn => WordingsOut, "tickets.wordings", "What ticket asked for before", "Each time someone changed the title, description or acceptance criteria of a ticket, latest first: who, when, and what was different.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WordingsIn {
    pub ticket: String,
    /// Only what was changed at this time, such as the time of a line of tickets.history.
    #[serde(default)]
    pub at: Option<u64>,
    /// Go on from here, with `next` of the answer before.
    #[serde(default)]
    pub before: Option<u64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Worded {
    pub n: u64,
    pub by: Author,
    pub at: u64,
    #[serde(flatten)]
    pub difference: Difference,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WordingsOut {
    pub changes: Vec<Worded>,
    /// There is more before this one.
    pub next: Option<u64>,
}
impl Query for Wordings {
    fn run(v: &View, i: WordingsIn) -> Result<WordingsOut, Fault> {
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        let mut all = v.list::<Wording>(&(&t.id,), None, usize::MAX)?.items;
        let mut after = Words::of(&t);
        if let Some(before) = i.before {
            let skip = all.iter().take_while(|w| w.n >= before).count();
            if let Some(w) = all.drain(..skip).next_back() {
                after = w.was;
            }
        }
        if let Some(at) = i.at {
            let later = all.iter().take_while(|w| w.at > at).count();
            if let Some(w) = all.drain(..later).next_back() {
                after = w.was;
            }
            all.retain(|w| w.last >= at);
            all.truncate(1);
        }
        let next = (all.len() > SHOWN).then(|| all[SHOWN - 1].n);
        let mut changes = Vec::new();
        for w in all.into_iter().take(SHOWN) {
            // Written and taken out again in one go.
            if let Some(difference) = Difference::between(&w.was, &after) {
                changes.push(Worded { n: w.n, by: w.by, at: w.last, difference });
            }
            after = w.was;
        }
        Ok(WordingsOut { changes, next })
    }
}

/// What was taken out and written between two texts, in whole words.
fn stretches(old: &str, new: &str) -> Vec<Stretch> {
    let a: Vec<&str> = old.split_inclusive(char::is_whitespace).collect();
    let b: Vec<&str> = new.split_inclusive(char::is_whitespace).collect();
    let begin = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let end = a[begin..].iter().rev().zip(b[begin..].iter().rev()).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[begin..a.len() - end], &b[begin..b.len() - end]);
    // Runs of words: the same in both, or those of each.
    let mut runs: Vec<(bool, Vec<&str>, Vec<&str>)> = Vec::new();
    let mut add = |same: bool, old: Option<_>, new: Option<_>| {
        if runs.last().is_none_or(|r| r.0 != same) {
            runs.push((same, vec![], vec![]));
        }
        if let Some(r) = runs.last_mut() {
            r.1.extend(old);
            r.2.extend(new);
        }
    };
    a[..begin].iter().for_each(|w| add(true, Some(*w), Some(*w)));
    if x.len().saturating_mul(y.len()) > WORDS {
        x.iter().for_each(|w| add(false, Some(*w), None));
        y.iter().for_each(|w| add(false, None, Some(*w)));
    } else {
        // How many words in order are in both from here on.
        let wide = y.len() + 1;
        let mut long = vec![0u32; (x.len() + 1) * wide];
        for i in (0..x.len()).rev() {
            for j in (0..y.len()).rev() {
                long[i * wide + j] = if x[i] == y[j] {
                    long[(i + 1) * wide + j + 1] + 1
                } else {
                    long[(i + 1) * wide + j].max(long[i * wide + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < x.len() || j < y.len() {
            if i < x.len() && j < y.len() && x[i] == y[j] {
                add(true, Some(x[i]), Some(y[j]));
                (i, j) = (i + 1, j + 1);
            } else if j == y.len() || i < x.len() && long[(i + 1) * wide + j] >= long[i * wide + j + 1] {
                add(false, Some(x[i]), None);
                i += 1;
            } else {
                add(false, None, Some(y[j]));
                j += 1;
            }
        }
    }
    a[a.len() - end..].iter().for_each(|w| add(true, Some(*w), Some(*w)));
    // One or two words that happen to be in both make two changes harder to read, and not easier.
    let last = runs.len().saturating_sub(1);
    let mut out: Vec<(bool, String, String)> = Vec::new();
    for (n, (same, old, new)) in runs.into_iter().enumerate() {
        let crumb = same && n > 0 && n < last && old.iter().filter(|w| !w.trim().is_empty()).count() < 3;
        let same = same && !crumb;
        match out.last_mut() {
            Some(o) if o.0 == same => {
                o.1.push_str(&old.concat());
                o.2.push_str(&new.concat());
            }
            _ => out.push((same, old.concat(), new.concat())),
        }
    }
    let mut all = Vec::new();
    for (same, old, new) in out {
        if same {
            all.push(Stretch { fate: Fate::Same, text: old });
            continue;
        }
        all.extend([(Fate::Removed, old), (Fate::Added, new)].map(|(fate, text)| Stretch { fate, text }));
    }
    all.retain(|s| !s.text.is_empty());
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn only(all: &[Stretch], not: Fate) -> String {
        all.iter().filter(|s| s.fate != not).map(|s| s.text.as_str()).collect()
    }
    #[test]
    fn two_changes_in_one_text_are_shown_as_two() {
        let old = "Anyone can give back up to 50 euros. More than that, ask Ana. The customer gets it on the same day, in cash.";
        let new = "Anyone can give back any amount. The customer gets it within a week, in cash.";
        let all = stretches(old, new);
        let changed: Vec<_> = all.iter().filter(|s| s.fate != Fate::Same).map(|s| s.text.as_str()).collect();
        assert_eq!(
            changed,
            ["up to 50 euros. More than that, ask Ana. ", "any amount. ", "on the same day, ", "within a week, "]
        );
    }
    proptest! {
        /// Whatever was changed, both texts can be read from it.
        #[test]
        fn both_texts_are_in_the_difference(old in "[ab \n]{0,30}", new in "[ab \n]{0,30}") {
            let all = stretches(&old, &new);
            prop_assert_eq!(only(&all, Fate::Added), old);
            prop_assert_eq!(only(&all, Fate::Removed), new);
        }
    }
}
