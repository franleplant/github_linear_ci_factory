//! The same question from several is one question for whoever answers it (NAV-14). Each asker still has
//! a decision of its own, so that each gets its answer, and one can be answered separately.

use crate::decisions::{Answer, AnswerIn};
use crate::model::*;
use crate::objects::Objects;
use crate::reading::operation;
use crate::spot;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

/// How many can be answered at once.
const MOST: usize = 100;

/// What has to be the same. How something is written counts, except for spaces and capitals.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Kind {
    question: String,
    /// In the order in which they are given, because an answer names one by its number.
    options: Vec<String>,
    /// What each option would carry out. The same words can stand for another action.
    does: Vec<Option<String>>,
    /// Where it is asked, and what kinds of things the answer affects.
    place: Scope,
    affects: BTreeSet<String>,
    /// For a step of a run: what the run is about and what was found out for it. A yes to one refund is no
    /// yes to another, however alike they are asked.
    case: (Option<String>, Vec<String>),
}
fn plain(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}
/// Nothing for one that approves something or that a person has to confirm. Each of those is looked at
/// and agreed to by itself.
fn kind(d: &Decision) -> Option<Kind> {
    (!d.needs_person && !d.options.iter().any(|o| o.approves)).then(|| Kind {
        question: plain(&d.question),
        options: d.options.iter().map(|o| plain(&o.label)).collect(),
        does: d.options.iter().map(|o| o.does.as_ref().map(|x| x.operation.clone())).collect(),
        place: d.place.clone(),
        affects: d.about.iter().map(|a| a.split(':').next().unwrap_or_default().to_owned()).collect(),
        case: (d.case.clone(), d.found.iter().map(|f| f.text.clone()).collect()),
    })
}
/// Puts those together that are the same question, the one that was asked first ahead.
pub fn together(all: Vec<Decision>) -> Vec<Vec<Decision>> {
    grouped(all, kind)
}
/// The same without looking at what each run is about: enough to call someone once, and not to answer for all.
pub fn sounding_alike(all: Vec<Decision>) -> Vec<Vec<Decision>> {
    grouped(all, |d| kind(d).map(|k| Kind { case: Default::default(), ..k }))
}
fn grouped(all: Vec<Decision>, kind: fn(&Decision) -> Option<Kind>) -> Vec<Vec<Decision>> {
    let (mut same, mut groups) = (BTreeMap::<Kind, Vec<Decision>>::new(), Vec::new());
    for d in all {
        match kind(&d) {
            Some(k) => same.entry(k).or_default().push(d),
            None => groups.push(vec![d]),
        }
    }
    groups.extend(same.into_values());
    for g in &mut groups {
        g.sort_by(|a, b| (a.asked_at, &a.id).cmp(&(b.asked_at, &b.id)));
    }
    groups
}

operation!(AnswerTogether: TogetherIn => Together, "decisions.answer_together", "Answer together", "Gives one answer to the same question from several. They have to ask the same, with the same options, in the same place, and about the same kind of thing. A question that approves something is always answered by itself.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TogetherIn {
    /// 1 to 100 open decisions. Leave out any that should have another answer.
    pub decisions: Vec<String>,
    /// Counted from 0.
    pub option: usize,
    /// Why, for whoever reads it later.
    #[serde(default)]
    pub comment: String,
    /// If none of the options fits: the answer in your own words. `option` is then the number of options.
    #[serde(default)]
    pub own_words: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AnsweredTogether")]
pub struct Together {
    pub answered: Vec<Decision>,
    /// Those that were over already, so this answer does not count for them.
    pub over: Vec<Decision>,
}
impl<O: Objects> Command for AnswerTogether<O> {
    fn run(tx: &mut Tx, i: TogetherIn) -> Result<Together, Fault> {
        let ids: BTreeSet<&String> = i.decisions.iter().collect();
        if ids.is_empty() || ids.len() > MOST {
            return Err(Fault::invalid(format!("Name 1 to {MOST} decisions.")));
        }
        let mut all = Vec::new();
        for id in ids {
            let d = spot::decision(tx, id)?.ok_or_else(|| Fault::not_found("one of these decisions"))?;
            all.push(d.at(tx.now()));
        }
        if all.len() > 1 && together(all.clone()).len() > 1 {
            return Err(Fault::invalid(
                "These do not all ask the same, or one of them approves something. Answer each by itself.",
            ));
        }
        let (open, over): (Vec<_>, Vec<_>) = all.into_iter().partition(|d| d.state == Outcome::Open);
        if open.is_empty() {
            return Err(Fault::conflict(
                "All of these were settled already. To decide differently, use decisions.change.",
            ));
        }
        let mut answered = Vec::new();
        for d in open {
            let input = AnswerIn {
                decision: d.id,
                option: i.option,
                comment: i.comment.clone(),
                own_words: i.own_words.clone(),
            };
            answered.push(<Answer<O> as Command>::run(tx, input)?);
        }
        Ok(Together { answered, over })
    }
}
