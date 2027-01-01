//! Something that an agent took for granted and that is wrong. Others may have taken it for granted too: in what
//! merged, in what waits, at work right now, or in what they remember. A person says once what is right.

use crate::model::*;
use crate::ops::{CorrectionOut, find, is_person, keep, propose, save, text};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// So many are put right at once.
const MOST: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BeliefStage {
    /// The change merged, so it has to be repaired.
    Merged,
    /// The pull request is open, so it goes back to its author.
    Open,
    /// An agent holds the ticket and wrote it in a note.
    AtWork,
    /// An agent remembers it from task to task.
    Remembered,
}
/// What became of it since a person said what is right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BeliefCame {
    /// It was sent there, and nobody did anything about it yet.
    Told,
    /// There are new commits, a new note, or someone holds the ticket for it.
    AtIt,
    /// The ticket is done, the change merged after that, or the memory says what is right.
    Done,
    /// The ticket was cancelled, or the pull request closed.
    Dropped,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RestsOnIt {
    /// Such as `pull:12`, `ticket:k3f9`, or `agent:k3f9` for what an agent remembers.
    pub about: String,
    pub title: String,
    /// Whose work it is.
    pub who: String,
    pub stage: BeliefStage,
    /// What was taken for granted there, in the words that it has there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// More that was taken for granted there in other words, and is put right with it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_said: Vec<String>,
    /// Only its agent said it, at the end, where not everyone can read it. Putting it right shows these words to
    /// everyone who can read the pull request.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shows: bool,
    /// You cannot put it right: you may not write there.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cannot: bool,
    /// Once a person said what is right there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub came: Option<BeliefCame>,
    /// The ticket in which a merged change is repaired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}
impl RestsOnIt {
    pub fn new(about: String, title: String, who: String, stage: BeliefStage) -> Self {
        let (said, also_said, shows, cannot) = (None, vec![], false, false);
        RestsOnIt { about, title, who, stage, said, also_said, shows, cannot, came: None, ticket: None }
    }
}
#[derive(Default)]
pub struct Resting {
    pub items: Vec<RestsOnIt>,
    /// There are others that the reader cannot see.
    pub unseen: bool,
    /// Not everything was looked through.
    pub cut: bool,
}

/// This was put right because of a correction.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PutRight {
    pub correction: String,
    pub about: String,
    pub stage: BeliefStage,
    /// Where a merged change is repaired.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    pub by: Author,
    pub at: u64,
}
impl Record for PutRight {
    const TABLE: &'static str = "correction_put_right";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.correction.clone(), self.about.clone())
    }
    /// Nobody reads it there. Each is shown only to those who can see what it is about.
    fn scope(&self) -> Scope {
        Scope("corrections".into())
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SameBeliefIn {
    /// Where it was taken for granted, such as `pull:12`. Leave it out if you give a correction.
    #[serde(default)]
    pub about: Option<String>,
    /// What was taken for granted there, word for word.
    #[serde(default)]
    pub guess: Option<String>,
    /// Instead of both: a correction that says what is right.
    #[serde(default)]
    pub correction: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SameBelief {
    /// What you asked about first. For a correction, what was put right already has `came`.
    pub items: Vec<RestsOnIt>,
    /// More rests on it, and you cannot see what.
    pub unseen: bool,
    /// Not everything was looked through.
    pub cut: bool,
    /// Where the correction can be kept for all that begins later. Empty if you asked with a correction.
    pub choices: Vec<Choice>,
}
operation!(Same: SameBeliefIn => SameBelief, "corrections.same_belief", "What rests on the same guess", "Everything you can see that takes the same for granted: merged changes, open pull requests, tickets that agents hold, and what agents remember. Ask with the work and its guess before you say what is right, or with the correction to see what came of each.");
impl Query for Same {
    fn run(v: &View, i: SameBeliefIn) -> Result<SameBelief, Fault> {
        let places = v.service::<Places>()?;
        if let Some(id) = &i.correction {
            let c = find(v, id)?;
            let Some(guess) = &c.guess else {
                return Ok(SameBelief { items: vec![], unseen: false, cut: false, choices: vec![] });
            };
            let all = of(v, id)?;
            let (mut items, mut hidden) = (Vec::new(), false);
            for p in &all {
                match (places.came)(v, &c, p)? {
                    Some(x) => items.push(x),
                    None => hidden |= (places.may_know_of)(v, &p.about)?,
                }
            }
            items.sort_by_key(|x| x.about != c.about);
            let rest = (places.resting)(v, &c.about, guess)?;
            let known: BTreeSet<&String> = all.iter().map(|p| &p.about).collect();
            // Over for good, so nobody is to be told.
            let left = rest.items.into_iter().filter(|x| !known.contains(&x.about) && c.ended.is_none());
            items.extend(left);
            return Ok(SameBelief { items, unseen: rest.unseen || hidden, cut: rest.cut, choices: vec![] });
        }
        let (Some(about), Some(guess)) = (i.about, i.guess) else {
            return Err(Fault::invalid("Give `about` and `guess`, or a correction."));
        };
        believed(v, &about, &guess)?;
        let rest = (places.resting)(v, &about, &guess)?;
        let choices = match (places.work)(v, &about)? {
            Some(_) if is_person(v)? => {
                let c = propose(v, String::new(), about, "-".into(), Some(guess))?;
                (places.choices)(v, &c)?
            }
            _ => vec![],
        };
        Ok(SameBelief { items: rest.items, unseen: rest.unseen, cut: rest.cut, choices })
    }
}
fn of(v: &View, correction: &str) -> Result<Vec<PutRight>, Fault> {
    v.as_system("each is shown only to those who can see what it is about", |v| {
        Ok(v.list::<PutRight>(&(correction,), None, usize::MAX)?.items)
    })
}
/// Its text changes, so what was put right because of it asks for the new one.
pub(crate) fn reword(tx: &mut Tx, c: &Correction, new: &str) -> Result<(), Fault> {
    let reword = tx.service::<Places>()?.reword;
    of(tx, &c.id)?.iter().try_for_each(|p| reword(tx, c, p, new))
}
/// Refused if it was not taken for granted there, as far as the actor may know.
fn believed(v: &View, about: &str, guess: &str) -> Result<(), Fault> {
    if (v.service::<Places>()?.believed)(v, about)?.iter().any(|g| g == guess) {
        return Ok(());
    }
    Err(Fault::not_found("such guess there. Give it word for word, as pulls.get has it in `unsure` or `at_end`"))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PutRightIn {
    /// Where it was taken for granted, such as `pull:12`. Leave it out if you give a correction.
    #[serde(default)]
    pub about: Option<String>,
    /// What was taken for granted there, word for word.
    #[serde(default)]
    pub guess: Option<String>,
    /// What holds instead, as you would tell an agent. With a correction, the text that you read there: it is
    /// refused if that says something else by now.
    #[serde(default)]
    pub text: Option<String>,
    /// Instead of `about` and `guess`: a correction that says it already. Then more is put right because of it.
    #[serde(default)]
    pub correction: Option<String>,
    /// What to put right, as `corrections.same_belief` names it.
    pub work: Vec<String>,
    /// Where to keep it for all that begins later: one of the `choices`. If left out, it can be chosen afterwards.
    #[serde(default)]
    pub keep: Option<KeptAt>,
    /// The team of that choice, if it is for one.
    #[serde(default)]
    pub team: Option<String>,
}
operation!(SetRight: PutRightIn => CorrectionOut, "corrections.set_right", "Say what is right, everywhere", "Says once what holds instead of something that agents took for granted. Of what you choose, merged changes are repaired by the agents that made them, open pull requests go back to their authors, tickets that agents hold ask for it, and agents remember it instead. It can be kept for all that begins later. Needs write access to each.", NEEDS_PERSON);
impl Command for SetRight {
    fn run(tx: &mut Tx, i: PutRightIn) -> Result<CorrectionOut, Fault> {
        if !is_person(tx)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can say what is right for other agents. Say in a note or a comment what you found out.",
            ));
        }
        let mut c = match (i.correction, i.about, i.guess, i.text) {
            (Some(id), None, None, Some(read)) => {
                let c = find(tx, &id)?;
                if c.ended.is_some() {
                    return Err(Fault::conflict("This was retired, so it does not hold any more."));
                }
                if c.text != read.trim() {
                    return Err(Fault::conflict("Its text changed since you read it. Read it again."));
                }
                c
            }
            (None, Some(about), Some(guess), Some(says)) => {
                believed(tx, &about, &guess)?;
                let id = tx.new_id();
                propose(tx, id, about, text(&says)?, Some(guess))?
            }
            _ => {
                return Err(Fault::invalid(
                    "Give `about`, `guess` and `text`, or a correction and its `text` as you read it.",
                ));
            }
        };
        let Some(guess) = c.guess.clone() else {
            return Err(Fault::conflict("This correction is not about something that was taken for granted."));
        };
        let work: BTreeSet<String> = i.work.into_iter().collect();
        if work.len() > MOST {
            return Err(Fault::invalid(format!("Choose up to {MOST} at once.")));
        }
        let (resting, put_right) = tx.service::<Places>().map(|p| (p.resting, p.put_right))?;
        let mut rest = resting(tx, &c.about, &guess)?.items;
        rest.retain(|x| work.contains(&x.about));
        if rest.len() < work.len() {
            return Err(Fault::conflict(
                "Some of these no longer rest on it, or someone put them right a moment ago. Read corrections.same_belief again and choose among those.",
            ));
        }
        let cannot: Vec<&str> = rest.iter().filter(|x| x.cannot).map(|x| x.about.as_str()).collect();
        if !cannot.is_empty() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!(
                    "You cannot change these: {}. Leave them out, and ask someone who can write there.",
                    cannot.join(", ")
                ),
            ));
        }
        if let Some(at) = i.keep {
            if c.kept.is_some() {
                return Err(Fault::conflict("It was decided already where this is kept."));
            }
            keep(tx, &mut c, at, i.team)?;
        }
        let tickets: BTreeMap<String, String> = put_right(tx, &c, &rest)?.into_iter().collect();
        let (by, at) = (tx.actor().author(), tx.now());
        for x in rest {
            let (ticket, correction, about) = (tickets.get(&x.about).cloned(), c.id.clone(), x.about);
            // It is not offered again for its words.
            let again = ticket.clone().map(|ticket| {
                let (correction, about, by) = (correction.clone(), about.clone(), by.clone());
                Repaired { correction, about, ticket, by, at }
            });
            let p = PutRight { correction, about, stage: x.stage, ticket, by: by.clone(), at };
            tx.as_system("only that it was put right", |tx| {
                again.iter().try_for_each(|r| tx.put(r))?;
                tx.put(&p)
            })?;
        }
        save(tx, c)
    }
}
