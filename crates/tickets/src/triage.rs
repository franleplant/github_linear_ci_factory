//! What to do with a new ticket, suggested from tickets that are like it (PLAN-4).
//!
//! Every suggestion says which tickets it rests on. Nothing is done by itself.

use crate::memory::{stem, words};
use crate::model::*;
use crate::operation;
use crate::ops::Which;
use kernel::access::Place;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The words of a ticket's title, kept beside it so that similar ones are found quickly.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Phrase {
    pub ticket: String,
    pub team: String,
    pub words: BTreeSet<String>,
}
impl Record for Phrase {
    const TABLE: &'static str = "ticket_phrase";
    type Key = String;
    fn key(&self) -> String {
        self.ticket.clone()
    }
    fn scope(&self) -> Scope {
        Scope::team(&self.team)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.words.iter().map(|w| index("word", (&self.team, w))).collect()
    }
}
/// The ticket is new, or its title or team changed.
pub fn titled(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    let words = words(&t.title).into_iter().take(40).collect();
    tx.put(&Phrase { ticket: t.id.clone(), team: t.team.clone(), words })
}

/// Another ticket that is like this one.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Alike {
    pub ticket: Brief,
    /// How much of what both titles say is the same, in percent. Rare words count more.
    pub percent: u32,
    /// The words that both have, as this ticket writes them.
    pub shared: Vec<String>,
}
/// Something to set, and the similar tickets it was taken from.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Suggested {
    pub value: String,
    /// How many of the similar tickets speak for it, out of `of`.
    pub speaks: u32,
    pub of: u32,
    pub because: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct Suggestions {
    /// Probably the same thing, most alike first.
    pub duplicates: Vec<Alike>,
    /// Who finished most of the similar tickets and is still here.
    pub owner: Option<Suggested>,
    /// Labels that at least half of the similar tickets have.
    pub labels: Vec<Suggested>,
    /// The priority that most similar tickets have, 0 to 4.
    pub priority: Option<Suggested>,
    /// The tickets that owner, labels and priority were taken from.
    pub similar: Vec<Alike>,
}

/// The tickets of the team that are most like these words, and how much.
pub fn alike(v: &View, team: &str, title: &str, except: &str, most: usize) -> Result<Vec<Alike>, Fault> {
    alike_to(v, team, title, except, most, &Known::default())
}
/// The tickets of one team that have a word, for asking about many titles. Each word is looked up once.
#[derive(Default)]
pub struct Known(RefCell<BTreeMap<String, Option<Vec<String>>>>);
pub fn alike_to(
    v: &View,
    team: &str,
    title: &str,
    except: &str,
    most: usize,
    known: &Known,
) -> Result<Vec<Alike>, Fault> {
    const COMMON: usize = 500;
    let with = |w: &str| {
        if let Some(all) = known.0.borrow().get(w) {
            return Ok(all.clone());
        }
        let all = v.by::<Phrase>("word", &(team, w), None, COMMON)?.items;
        let all = (all.len() < COMMON).then(|| all.into_iter().map(|p| p.ticket).collect());
        known.0.borrow_mut().insert(w.to_owned(), all.clone());
        Ok(all)
    };
    among(v, title, except, most, COMMON, with)
}
/// The same among the tickets in progress of all teams, for [`View::as_system`]. This is looked at
/// each time one is begun, while others wait to change something, so it must not read all the
/// tickets there are, nor those of a word that says nothing (QUAL-3).
pub fn alike_in_progress(v: &View, title: &str, except: &str, most: usize) -> Result<Vec<Alike>, Fault> {
    const COMMON: usize = 50;
    let with = |w: &str| {
        if v.nth_by::<Ticket>(BY_WORD, &(w,), COMMON - 1)?.is_some() {
            return Ok(None);
        }
        Ok(Some(v.by::<Ticket>(BY_WORD, &(w,), None, COMMON)?.items.into_iter().map(|t| t.id).collect()))
    };
    among(v, title, except, most, COMMON, with)
}
/// `with` gives the tickets that have a word, or nothing if `common` or more do. Such a word says
/// nothing about what a ticket is about.
fn among(
    v: &View,
    title: &str,
    except: &str,
    most: usize,
    common: usize,
    with: impl Fn(&str) -> Result<Option<Vec<String>>, Fault>,
) -> Result<Vec<Alike>, Fault> {
    let mine: Vec<String> = words(title).into_iter().take(40).collect();
    let mut found: BTreeMap<String, u64> = BTreeMap::new();
    let mut weight: BTreeMap<String, u64> = BTreeMap::new();
    for w in &mine {
        let with = with(w)?;
        // One in ten thousand counts about four times as much as one in ten.
        let rare = u64::from(18 - (with.as_ref().map_or(common, Vec::len) as u64 + 1).ilog2().min(17));
        weight.insert(w.clone(), rare);
        for id in with.into_iter().flatten().filter(|id| id != except) {
            *found.entry(id).or_default() += rare;
        }
    }
    let total: u64 = weight.values().sum();
    let mut best: Vec<(u64, String)> = found.into_iter().map(|(id, n)| (n, id)).collect();
    best.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut out = Vec::new();
    for (same, id) in best.into_iter().take(most * 4) {
        let (Some(t), Some(p)) = (v.get::<Ticket>(&id)?, v.get::<Phrase>(&id)?) else { continue };
        // Words that only the other has count as rare ones, so a long title is not like every short one.
        let others = p.words.iter().filter(|w| !weight.contains_key(*w)).count() as u64 * 18;
        let percent = u32::try_from(same * 100 / (total + others).max(1)).unwrap_or(0);
        // As they are written, and not as they are looked up.
        let written = title.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase);
        let mut shared: Vec<String> = Vec::new();
        for w in written.filter(|w| weight.contains_key(&stem(w)) && p.words.contains(&stem(w))) {
            if !shared.contains(&w) {
                shared.push(w);
            }
        }
        out.push(Alike { ticket: t.brief(v.now()), percent, shared });
    }
    out.sort_by(|a, b| b.percent.cmp(&a.percent).then(a.ticket.id.cmp(&b.ticket.id)));
    out.truncate(most);
    Ok(out)
}

/// The values that most of these have, the most common first.
fn most(similar: &[Alike], of: impl Fn(&Alike) -> Vec<String>) -> Vec<Suggested> {
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for a in similar {
        for value in of(a) {
            by.entry(value).or_default().push(a.ticket.id.clone());
        }
    }
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let make = |(value, because): (String, Vec<String>)| Suggested {
        value,
        speaks: count(because.len()),
        of: count(similar.len()),
        because,
    };
    let mut all: Vec<Suggested> = by.into_iter().map(make).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.speaks));
    all
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TicketsLikeIn")]
pub struct LikeIn {
    /// What the ticket would be called.
    pub title: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TicketsLike {
    /// Most alike first, at most 3.
    pub tickets: Vec<Alike>,
}
operation!(Like: LikeIn => TicketsLike, "tickets.like", "Tickets like this", "Tickets of any team that you can see and whose title says nearly the same, also those that are done or were decided against. Ask before you create a ticket.");
impl Query for Like {
    fn run(v: &View, i: LikeIn) -> Result<TicketsLike, Fault> {
        const ALIKE: u32 = 35;
        const MOST: usize = 3;
        let mut tickets = Vec::new();
        for p in v.list::<Place>(&(), None, 1000)?.items {
            if let Some(team) = p.scope.0.strip_prefix("team:") {
                let all = alike(v, team, &i.title, "", MOST)?;
                // One word that two titles share says little.
                let same = |a: &Alike| a.percent >= ALIKE && a.shared.len() > 1;
                tickets.extend(all.into_iter().filter(|a| same(a) && a.ticket.category != Category::Duplicate));
            }
        }
        tickets.sort_by(|a, b| b.percent.cmp(&a.percent).then_with(|| a.ticket.id.cmp(&b.ticket.id)));
        tickets.truncate(MOST);
        Ok(TicketsLike { tickets })
    }
}

operation!(Suggest: Which => Suggestions, "tickets.suggest", "Suggestions", "What to do with a ticket, taken from similar ones in the team: whether it is probably a duplicate, who could take it, its labels and its priority. Each comes with the tickets it rests on.");
impl Query for Suggest {
    fn run(v: &View, i: Which) -> Result<Suggestions, Fault> {
        const SAME: u32 = 60;
        const SIMILAR: u32 = 20;
        let t = v.get::<Ticket>(&i.ticket)?.ok_or_else(|| Fault::not_found("such ticket"))?;
        let all = alike(v, &t.team, &t.title, &t.id, 10)?;
        let duplicates: Vec<Alike> = all
            .iter()
            .filter(|a| a.percent >= SAME && !matches!(a.ticket.category, Category::Duplicate | Category::Cancelled))
            .take(3)
            .cloned()
            .collect();
        // What is still in triage has nothing to learn from.
        let similar: Vec<Alike> =
            all.into_iter().filter(|a| a.percent >= SIMILAR && a.ticket.category != Category::Triage).take(5).collect();
        let mut owner = None;
        for s in most(&similar, |a| a.ticket.assignee.iter().cloned().collect()) {
            let here = v.get::<Member>(&s.value)?.is_some_and(|m| m.active);
            if here && owner.is_none() && Some(&s.value) != t.assignee.as_ref() {
                owner = Some(s);
            }
        }
        // One ticket is an accident. Two that agree are the beginning of a habit.
        let habit = |s: &Suggested| s.speaks >= 2 && s.speaks * 2 >= s.of;
        let labels = most(&similar, |a| a.ticket.labels.clone())
            .into_iter()
            .filter(|s| habit(s) && !t.labels.contains(&s.value))
            .collect();
        let priority = most(&similar, |a| vec![a.ticket.priority.to_string()])
            .into_iter()
            .next()
            .filter(|s| habit(s) && s.value != t.priority.to_string());
        Ok(Suggestions { duplicates, owner, labels, priority, similar })
    }
}
