//! Work that agents finished, or that merged, before they heard a correction. It may have the same fault, and nobody would
//! look at it again because of that. It is found by the words, for a person to judge.

use crate::model::*;
use crate::ops::{CorrectionState, find, is_person, state};
use crate::told::{agents_of, told_at};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use trouble::heard::topics;

/// What to look for in a text, and whether an agent had not heard of it at that time.
pub struct Look<'a> {
    about: BTreeSet<String>,
    /// So many of its words have to be there.
    pub enough: usize,
    pub before: &'a dyn Fn(&View, &str, u64) -> Result<bool, Fault>,
}
impl Look<'_> {
    /// What the correction is about, as far as this names it.
    pub fn names(&self, text: &str) -> BTreeSet<String> {
        topics(&apart(text)).intersection(&self.about).cloned().collect()
    }
}
/// `roundPrice` is two words.
fn apart(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut small = false;
    for c in text.chars() {
        if small && c.is_uppercase() {
            out.push(' ');
        }
        small = c.is_lowercase();
        out.push(c);
    }
    out
}
pub struct Found {
    pub items: Vec<EarlierWork>,
    /// Those that they were made for, which are not said a second time.
    pub tickets: BTreeSet<String>,
    pub looked_at: usize,
    pub cut: bool,
}

const DAYS: u64 = 28 * 24 * 3_600_000;
/// So many are shown, and can be done again at once.
const MOST: usize = 50;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EarlierIn {
    pub correction: String,
}
/// Work that an agent finished before it heard the correction.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EarlierWork {
    /// Such as `ticket:k3f9`, or `pull:12` for a merged change.
    pub about: String,
    pub title: String,
    pub agent: String,
    /// When it was finished, in milliseconds since 1970.
    pub at: u64,
    /// What the agent said at the end or wrote about the change, cut short.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// The first line that a merged change added and that names it. It is still there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<EarlierLine>,
    /// You cannot have it done again: you may not write where its agent works.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cannot: bool,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EarlierLine {
    pub path: String,
    /// Where it was when the change merged, counted from 1.
    pub line: u32,
    pub text: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Earlier {
    /// Those that name what the correction is about, the latest first.
    pub items: Vec<EarlierWork>,
    /// How many were looked through. The others name nothing of it, which does not mean that they are right.
    pub looked_at: usize,
    /// There were more than were looked through or are shown.
    pub cut: bool,
    /// Tickets in which agents do such work again since someone chose it, as far as you can see them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub again: Vec<DoneAgain>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DoneAgain {
    /// Such as `ticket:k3f9`.
    pub ticket: String,
    pub done: bool,
}
operation!(FinishedBefore: EarlierIn => Earlier, "corrections.earlier", "Finished before a correction", "Tickets that agents finished and pull requests of theirs that merged in the 28 days before they heard a correction, and that name what it is about, so they may have the same fault. It goes by words: in the title, in what the agent said, and in the lines that a pull request added and that are still there. So it can miss some and be wrong. Have those that are wrong done again with corrections.redo.");
impl Query for FinishedBefore {
    fn run(v: &View, i: EarlierIn) -> Result<Earlier, Fault> {
        earlier(v, &find(v, &i.correction)?)
    }
}
fn earlier(v: &View, c: &Correction) -> Result<Earlier, Fault> {
    let nothing = Earlier { items: vec![], looked_at: 0, cut: false, again: vec![] };
    let Some(k) = c.kept.as_ref().filter(|_| c.ended.is_none()) else { return Ok(nothing) };
    let who = match k.at {
        KeptAt::Team | KeptAt::Everyone => agents_of(v, &k.at, k.team.as_deref())?,
        KeptAt::Memory | KeptAt::Instructions => BTreeSet::from([c.agent.clone()]),
        // Whom these reached and when is not known.
        KeptAt::Guidance { .. } | KeptAt::Rule { .. } => return Ok(nothing),
    };
    let (places, since) = (v.service::<Places>()?, k.when.saturating_sub(DAYS));
    let before = |v: &View, agent: &str, at: u64| {
        let heard = if c.is_for_many() { told_at(v, c, agent)? } else { Some(k.when) };
        Ok(heard.is_none_or(|t| t > at))
    };
    let about = topics(&apart(&c.text));
    // One word alone is about anything, unless the correction has no more.
    let look = Look { enough: about.len().clamp(1, 2), about, before: &before };
    let Found { mut items, tickets, mut looked_at, mut cut } = (places.merged)(v, c, &who, since, &look)?;
    let (all, more) = (places.finished)(v, &who, since)?;
    cut |= more;
    for mut w in all {
        if tickets.contains(&w.about) || !before(v, &w.agent, w.at)? {
            continue;
        }
        looked_at += 1;
        if look.names(&format!("{}. {}", w.title, w.said.as_deref().unwrap_or_default())).len() >= look.enough {
            w.cannot = !(places.may_redo)(v, &w.about)?;
            items.push(w);
        }
    }
    // What was corrected itself is known to be wrong.
    items.sort_by_key(|w| (w.about != c.about, std::cmp::Reverse(w.at)));
    cut |= items.len() > MOST;
    items.truncate(MOST);
    let mut again = BTreeSet::new();
    for r in v.as_system("only which tickets, and each is shown only to those who can see it", |v| {
        Ok(v.list::<Repaired>(&(&c.id,), None, usize::MAX)?.items)
    })? {
        again.insert(r.ticket);
    }
    let one = |t: String| Ok((places.is_done)(v, &t)?.map(|done| DoneAgain { ticket: format!("ticket:{t}"), done }));
    let again = again.into_iter().filter_map(|t| one(t).transpose()).collect::<Result<_, Fault>>()?;
    Ok(Earlier { items, looked_at, cut, again })
}

/// Whether someone has it repaired already because of this correction.
pub fn is_done_again(v: &View, c: &Correction, about: &str) -> Result<bool, Fault> {
    v.as_system("only that it is being repaired", |v| {
        Ok(v.get::<Repaired>(&(c.id.clone(), about.to_owned()))?.is_some())
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RedoIn {
    pub correction: String,
    /// Finished tickets and merged pull requests that have the fault, such as `ticket:k3f9` and `pull:12`.
    pub work: Vec<String>,
}
operation!(Redo: RedoIn => Earlier, "corrections.redo", "Have it done again", "Has the agents that did this work do it again, with the text of a correction as the reason. A finished ticket is opened again, and so is the ticket that a merged pull request was made for. For pull requests without one, each agent gets one new ticket in a repository. Answers with what is left of corrections.earlier. Needs write access to each ticket, or to a team of the agent.");
impl Command for Redo {
    fn run(tx: &mut Tx, i: RedoIn) -> Result<Earlier, Fault> {
        if !is_person(tx)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can have work done again because of a correction. An agent opens a ticket again with tickets.reopen.",
            ));
        }
        let c = find(tx, &i.correction)?;
        if state(tx, &c)? != CorrectionState::Holds {
            return Err(Fault::conflict("This correction does not hold, so the work would be done the same again."));
        }
        let work: BTreeSet<String> = i.work.into_iter().collect();
        if work.is_empty() || work.len() > MOST {
            return Err(Fault::invalid(format!(
                "Choose between one and {MOST} finished tickets and merged pull requests."
            )));
        }
        let (redo, repair) = tx.service::<Places>().map(|p| (p.redo, p.repair))?;
        let (pulls, tickets): (Vec<&str>, Vec<&str>) =
            work.iter().map(String::as_str).partition(|w| w.starts_with("pull:"));
        let mut again = Vec::new();
        for about in tickets {
            redo(tx, about, &c.text)?;
            again.push((about.to_owned(), about.trim_start_matches("ticket:").to_owned()));
        }
        // Someone else may have done it a moment ago. Then the others go on.
        let mut open = Vec::new();
        for about in pulls {
            if !is_done_again(tx, &c, about)? {
                open.push(about);
            }
        }
        again.extend(repair(tx, &c, &open)?);
        for (about, ticket) in again {
            let r = Repaired { correction: c.id.clone(), about, ticket, by: tx.actor().author(), at: tx.now() };
            tx.as_system("only that it is done again", |tx| tx.put(&r))?;
        }
        earlier(tx, &c)
    }
}
