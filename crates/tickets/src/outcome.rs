//! What the work on a goal came to, once every ticket of it is closed (PLAN-6, PLAN-8). That the tickets are
//! closed does not say that the goal is reached: some were cancelled, and some rest on an agent's word or on a
//! guess. A person says whether it is reached, with all of that in view.

use crate::links;
use crate::model::*;
use crate::projects::{Project, ProjectState};
use crate::word::{self, OnWord};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Of so many finished tickets the words are shown.
const SHOWN: usize = 100;
/// So much of what was found out is shown. The rest is on the ticket.
const FOUND: usize = 600;

/// What a finished ticket rests on. Those with most against them come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RestsOn {
    /// Something that it was built on was opened again.
    Shaken,
    /// The agent that did it says that something is left.
    Left,
    /// Marked done, although not all of its acceptance criteria are supported by evidence.
    Unproven,
    /// The agent that did it took something for granted that nobody had said.
    Guess,
    /// Only the agent that did it says so.
    Word,
    /// A person finished it or says that it is done, and nothing else shows it.
    Person,
    /// A merged change, supported criteria, or something that was made for it.
    Shown,
}
/// A ticket that will not be done.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct NotDone {
    pub ticket: Brief,
    /// What whoever cancelled it gave as the reason.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct CameTo {
    pub ticket: Brief,
    pub rests_on: RestsOn,
    /// What the agent that did it says is left.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left: Vec<String>,
    /// What it took for granted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// What it says that came of it, or found out.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub found: String,
}
/// What there is to look at before someone says that a goal is reached.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct GoalOutcome {
    /// A person said that the project is done. Until then nobody did, whatever its state says.
    pub settled: bool,
    pub cancelled: Vec<NotDone>,
    /// Those with most against them first, 100 at most.
    pub finished: Vec<CameTo>,
}

fn rests_on(v: &View, t: &Ticket) -> Result<RestsOn, Fault> {
    let on = match t.on_word() {
        Some(OnWord::Shaken) => return Ok(RestsOn::Shaken),
        Some(OnWord::Left) => return Ok(RestsOn::Left),
        on => on,
    };
    if t.criteria.iter().any(|c| !c.supported) {
        return Ok(RestsOn::Unproven);
    }
    if t.word.as_ref().is_some_and(|w| w.guessed) {
        return Ok(RestsOn::Guess);
    }
    if on.is_some() {
        return Ok(RestsOn::Word);
    }
    let merged = v.as_system("only that a change merged is told", |v| links::closers(v, &t.id))?;
    let merged = merged.iter().any(|p| p.state == PullState::Merged);
    Ok(if merged || t.word.is_some() || !t.criteria.is_empty() { RestsOn::Shown } else { RestsOn::Person })
}
/// Whether every ticket of it is closed and at least one is done, also counting those that the reader cannot see.
pub fn all_closed(v: &View, p: &Project) -> Result<bool, Fault> {
    v.as_system("only whether any is open is told, so that nobody takes it for finished", |v| {
        let mut done = false;
        for t in v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items {
            if t.temporary_until.is_none() && !t.category.is_closed() {
                return Ok(false);
            }
            done |= t.category == Category::Done;
        }
        Ok(done)
    })
}
/// A person said it, and no agent or program for them.
pub fn is_settled(v: &View, p: &Project) -> Result<bool, Fault> {
    let Some(by) = p.state_by.as_ref().filter(|_| p.state.over()) else { return Ok(p.state.over()) };
    let person = v.as_system("only whether it was a person", |v| v.get::<Member>(&by.member))?;
    let person = person.is_some_and(|m| !m.is_agent()) && by.run.is_none() && by.client.is_none();
    Ok(p.state == ProjectState::Cancelled || person)
}

/// Absent while a ticket is open or none is done. `all` are its tickets that the reader can see.
pub(crate) fn of(v: &View, p: &Project, all: &[Ticket]) -> Result<Option<GoalOutcome>, Fault> {
    if !all_closed(v, p)? {
        return Ok(None);
    }
    let mut cancelled = Vec::new();
    let mut finished = Vec::new();
    for t in all.iter().filter(|t| t.temporary_until.is_none()) {
        match t.category {
            Category::Cancelled => {
                cancelled.push(NotDone { ticket: t.brief(v.now()), why: t.reason.clone() });
            }
            Category::Done => finished.push((rests_on(v, t)?, t)),
            _ => {}
        }
    }
    finished.sort_by_key(|(on, t)| (*on, t.priority, t.created()));
    let words = |(rests_on, t): (RestsOn, &Ticket)| -> Result<CameTo, Fault> {
        let shown = word::show(v, t)?;
        let mut last = shown.as_ref().map(|w| w.last.clone()).unwrap_or_default();
        if let Some(w) = shown.filter(|w| w.left)
            && let Some(rest) = word::rest(v, t, &w.by.member)?
            && !last.not_done.contains(&rest)
        {
            last.not_done.push(rest);
        }
        if last.said.is_empty() {
            let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop().filter(|n| n.seq > t.reopened);
            last.said = note.map(|n| n.findings).unwrap_or_default();
        }
        let found = short(last.said.trim());
        Ok(CameTo { ticket: t.brief(v.now()), rests_on, left: last.not_done, assumed: last.assumed, found })
    };
    let finished = finished.into_iter().take(SHOWN).map(words).collect::<Result<_, _>>()?;
    Ok(Some(GoalOutcome { settled: is_settled(v, p)?, cancelled, finished }))
}
fn short(text: &str) -> String {
    if text.chars().count() <= FOUND {
        return text.to_owned();
    }
    text.chars().take(FOUND - 1).collect::<String>().trim_end().to_owned() + "…"
}

/// A goal of which every ticket is closed, and nobody said whether it is reached.
pub struct Unsettled {
    pub project: Project,
    pub outcome: GoalOutcome,
    /// When the last ticket was closed.
    pub since: u64,
}
/// Those that `me` leads, or created if nobody leads them. One for which tickets are proposed goes on.
pub fn unsettled(v: &View, me: &str, most: usize) -> Result<Vec<Unsettled>, Fault> {
    let mut all = v.by::<Project>("over", &(false,), None, most)?.items;
    for p in v.by::<Project>("over", &(true,), None, most)?.items {
        if !is_settled(v, &p)? {
            all.push(p);
        }
    }
    let mut found = Vec::new();
    for p in all {
        if p.state == ProjectState::Paused || crate::late::hears(v, &p)?.as_deref() != Some(me) {
            continue;
        }
        let tickets = v.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items;
        let Some(outcome) = of(v, &p, &tickets)? else { continue };
        if !crate::proposals::open_for(v, &p.id)?.is_empty() {
            continue;
        }
        let since = tickets.iter().filter_map(|t| t.closed_at).max().unwrap_or(p.changed_at);
        found.push(Unsettled { project: p, outcome, since });
    }
    Ok(found)
}
/// A person said that a goal is reached, with all of this in view. What is left of the tickets that they can see
/// needs nobody any more. It still stands on each of them.
pub(crate) fn settled(tx: &mut Tx, p: &Project) -> Result<(), Fault> {
    let seen = tx.by::<Ticket>("project", &(&p.id,), None, usize::MAX)?.items;
    tx.as_system("whoever would be asked about these need not be, now that the goal is reached", |tx| {
        for mut t in seen {
            if let Some(w) = t.word.as_mut().filter(|w| w.tells.is_some()) {
                w.tells = None;
                tx.put(&t)?;
            }
        }
        Ok(())
    })
}
