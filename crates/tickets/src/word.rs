//! What stands behind a ticket that an agent says it finished. Often nothing but its word: no change was
//! merged and nothing was made. Then the ticket says so, and if the agent itself says that something is
//! left, a person hears of it (PLAN-8, FAC-11).

use crate::links;
use crate::model::{Category, Note, Ticket, said};
use crate::operation;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// An agent finished a ticket, and what is known about it besides that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentsWord")]
pub struct Word {
    pub by: Author,
    /// The agent says itself that something is left.
    pub left: bool,
    /// The agent took something for granted that nobody had said.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub guessed: bool,
    /// A merged change or something that the agent made is there to look at.
    pub shown: bool,
    /// The person who hears of it if something is left or guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tells: Option<String>,
}
/// How much to believe a ticket that is done. Absent if something shows it, or a person says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OnWord {
    /// Only the agent that did it says so.
    Said,
    /// The agent that did it says that something is left.
    Left,
    /// Something that it was built on was opened again.
    Shaken,
}
impl Ticket {
    /// What speaks against taking it as done.
    pub fn on_word(&self) -> Option<OnWord> {
        let shaken = self.shaken.as_ref().filter(|_| self.category == Category::Done);
        shaken.map(|_| OnWord::Shaken).or_else(|| self.believed())
    }
    fn believed(&self) -> Option<OnWord> {
        let w = self.word.as_ref().filter(|_| self.category == Category::Done)?;
        let supported = !self.criteria.is_empty() && self.criteria.iter().all(|c| c.supported);
        match w {
            w if w.left => Some(OnWord::Left),
            w if w.shown || supported => None,
            _ => Some(OnWord::Said),
        }
    }
}

/// What an agent said at the end of its work on a ticket, and what there is of that work.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "LastWords")]
pub struct Last {
    /// Its last words. Empty if it said nothing, or if you cannot see all that its run read.
    pub said: String,
    /// What it says that it did not do.
    pub not_done: Vec<String>,
    /// What it took for granted where nobody had said.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// Decisions whose answer was changed after this work was over, such as `decision:x7k2`, as far as you can see
    /// them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// What it made for this ticket, such as `document:x7k2`, as far as you can see it.
    pub made: Vec<String>,
    /// Its run recorded evidence.
    pub evidence: bool,
}
/// Finds [`Last`]. Connected in `crates/app`, because tickets do not know what an agent is.
pub struct LastOf(pub fn(&View, &Ticket, &Author) -> Result<Last, Fault>);
fn last_of(v: &View, t: &Ticket, by: &Author) -> Result<Last, Fault> {
    v.service::<LastOf>().map_or_else(|_| Ok(Last::default()), |f| (f.0)(v, t, by))
}

/// The same as [`Word`], with what the agent said, for whoever opens the ticket.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentsWordOut")]
pub struct WordOut {
    pub by: Author,
    pub left: bool,
    pub shown: bool,
    /// How much to believe it. Absent if a merged change, something it made or its criteria show it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_word: Option<OnWord>,
    pub last: Last,
}
pub(crate) fn show(v: &View, t: &Ticket) -> Result<Option<WordOut>, Fault> {
    if crate::given::is_handed_in(v, t)? {
        // Its agent did not finish it, and said that it is done. That is all there is.
        let given = v.as_system("which run it was, for whoever may see the ticket", |v| crate::given::of(v, &t.id))?;
        let Some(g) = given else { return Ok(None) };
        let by = Author { member: g.agent, client: None, run: g.run };
        let last = last_of(v, t, &by)?;
        let shown = !last.made.is_empty();
        return Ok(Some(WordOut { by, left: false, shown, on_word: Some(OnWord::Said), last }));
    }
    let Some(w) = t.word.clone().filter(|_| t.category == Category::Done) else { return Ok(None) };
    let last = last_of(v, t, &w.by)?;
    Ok(Some(WordOut { by: w.by, left: w.left, shown: w.shown, on_word: t.believed(), last }))
}

/// Whether the agent wrote down that something comes next. Many write a word there to say that nothing does.
fn has_rest(v: &View, t: &Ticket, agent: &str) -> Result<bool, Fault> {
    Ok(rest(v, t, agent)?.is_some())
}
/// What that is.
pub fn rest(v: &View, t: &Ticket, agent: &str) -> Result<Option<String>, Fault> {
    const NOTHING: [&str; 7] = ["", "nothing", "none", "n/a", "na", "no", "nothing left"];
    let note = v.list::<Note>(&(&t.id,), None, 1)?.items.pop();
    let note = note.filter(|n| n.author.member == agent && n.seq > t.reopened);
    Ok(note.map(|n| n.next).filter(|n| {
        let next = n.trim().trim_end_matches(['.', '!']).to_lowercase();
        !NOTHING.contains(&next.as_str()) && next.chars().any(char::is_alphanumeric)
    }))
}
/// Notes that whoever does this has nothing but its word for it, if it is an agent. So does a program that
/// finishes for a person what an agent says is done, because no person looked. Call before the ticket is saved as
/// done.
pub(crate) fn given(tx: &Tx, t: &Ticket) -> Result<Option<Word>, Fault> {
    let looked = tx.actor().is_on_screen() || tx.actor().in_person;
    let mut by = tx.actor().author();
    if !looked && crate::given::is_handed_in(tx, t)? {
        let given = View::as_system(tx, "whose word it is", |v| crate::given::of(v, &t.id))?;
        by = given.map_or(by, |g| Author { member: g.agent, client: None, run: g.run });
    }
    View::as_system(tx, "what stands behind a finished ticket, whoever can see it", |v| {
        if !v.get::<Member>(&by.member)?.is_some_and(|m| m.is_agent()) {
            return Ok(None);
        }
        let merged = links::closers(v, &t.id)?.iter().any(|p| p.merged.is_some_and(|m| m > t.reopened));
        let last = last_of(v, t, &by)?;
        let shown = merged || last.evidence || !last.made.is_empty();
        let guessed = !last.assumed.is_empty();
        Ok(Some(Word { left: has_rest(v, t, &by.member)?, guessed, shown, tells: tells(v, t, &by.member)?, by }))
    })
}
/// Whoever gave it the ticket, or answers for it, or wanted the ticket.
pub(crate) fn tells(v: &View, t: &Ticket, agent: &str) -> Result<Option<String>, Fault> {
    if let Some(g) = crate::given::of(v, &t.id)?.filter(|g| g.agent == agent) {
        return crate::given::who_knows(v, &g);
    }
    if let Some(person) = kernel::access::person_behind(v, agent)? {
        return Ok(Some(person));
    }
    let by = &t.created_by.member;
    Ok(v.get::<Member>(by)?.is_some_and(|m| m.is_active_person()).then(|| by.clone()))
}
pub(crate) fn tell(tx: &mut Tx, t: &Ticket) -> Result<(), Fault> {
    if !t.word.as_ref().is_some_and(|w| w.left) {
        return Ok(());
    }
    tx.emit(&t.scope(), &t.subject(), &said::Partly { ticket: t.id.clone() })
}

/// An agent stopped working in a run. `left` if it says that it did not do everything. What it made
/// meanwhile counts too. Call as the system.
pub fn ended(tx: &mut Tx, run: &str, agent: &str, left: bool) -> Result<(), Fault> {
    for mut t in tx.by::<Ticket>("finished by run", &(run,), None, usize::MAX)?.items {
        let Some(old) = t.word.clone().filter(|w| w.by.member == agent) else { continue };
        let last = last_of(tx, &t, &old.by)?;
        let new = Word {
            left: old.left || left,
            guessed: old.guessed || !last.assumed.is_empty(),
            shown: old.shown || last.evidence || !last.made.is_empty(),
            ..old.clone()
        };
        if new == old {
            continue;
        }
        t.word = Some(new);
        tx.put(&t)?;
        if !old.left {
            tell(tx, &t)?;
        }
    }
    Ok(())
}

/// A change finished it that nobody saw with what its agent said is left or guessed. Call as the system.
pub fn merged(tx: &mut Tx, mut t: Ticket, by: Author, left: bool, guessed: bool) -> Result<(), Fault> {
    if t.category != Category::Done || t.word.is_some() {
        return Ok(());
    }
    let tells = tells(tx, &t, &by.member)?;
    t.word = Some(Word { by, left, guessed, shown: true, tells });
    tx.put(&t)?;
    tell(tx, &t)
}

/// Finished tickets of which something is left or that rest on a guess, and that this person hears of. The latest
/// first.
pub fn left_for(v: &View, member: &str, most: usize) -> Result<Vec<Ticket>, Fault> {
    let mut all = v.by::<Ticket>("finished with a rest", &(member,), None, most)?.items;
    // Those are asked about for another reason already, and one answer settles both.
    all.retain(|t| t.shaken.is_none());
    Ok(all)
}
pub(crate) fn indexes(t: &Ticket) -> Vec<(&'static str, Vec<u8>)> {
    let Some(w) = t.word.as_ref().filter(|_| t.category == Category::Done) else { return vec![] };
    let run = w.by.run.as_ref().map(|r| record::index("finished by run", (r, &t.id)));
    let latest = u64::MAX - t.closed_at.unwrap_or(0);
    let rest = w
        .tells
        .as_ref()
        .filter(|_| w.left || w.guessed)
        .map(|m| record::index("finished with a rest", (m, latest, &t.id)));
    run.into_iter().chain(rest).collect()
}

operation!(Confirm: ConfirmIn => ConfirmedOut, "tickets.confirm", "It is done", "Says that tickets an agent finished are done as they are, when only the agent says so, when it says that something is left, or when something that they were built on was opened again. Nobody is asked about them any more. Only a person can say so. If something has to be done after all, use tickets.reopen.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConfirmIn {
    pub ticket: String,
    /// Others of which the same is true. Those that nobody has to confirm are left as they are.
    #[serde(default)]
    pub more: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConfirmedOut {
    /// The tickets that were confirmed.
    pub tickets: Vec<String>,
}
impl Command for Confirm {
    fn run(tx: &mut Tx, i: ConfirmIn) -> Result<ConfirmedOut, Fault> {
        const MANY: usize = 100;
        if i.more.len() >= MANY {
            return Err(Fault::invalid("Confirm at most 100 tickets at once."));
        }
        let mut tickets = Vec::new();
        for (n, id) in std::iter::once(&i.ticket).chain(&i.more).enumerate() {
            let mut t = tx.get::<Ticket>(id)?.ok_or_else(|| Fault::not_found("such ticket"))?;
            tx.require(&t.scope(), Level::Write)?;
            if !tx.get::<Member>(&tx.actor().member)?.is_some_and(|m| m.is_active_person()) {
                return Err(Fault::refuse(
                    RefusalCode::Forbidden,
                    "Only a person can confirm that this is done. Ask someone who works in this team.",
                ));
            }
            if (t.word.is_none() && t.shaken.is_none()) || t.category != Category::Done {
                if n == 0 {
                    return Err(Fault::conflict("There is nothing to confirm about this ticket."));
                }
                continue;
            }
            t.word = None;
            crate::shaken::settled(tx, &mut t)?;
            tx.put(&t)?;
            tx.emit(&t.scope(), &t.subject(), &said::Confirmed { ticket: t.id.clone() })?;
            tickets.push(t.id);
        }
        Ok(ConfirmedOut { tickets })
    }
}
