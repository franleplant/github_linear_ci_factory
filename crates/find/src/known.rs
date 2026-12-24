//! What is already written about a question (NAV-14). Whoever is asked sees it beside the question,
//! so that they can answer at a glance, or tell the agent where to look. No model is asked: these
//! are the places that share the most telling words with the question.

use crate::ask::readable;
use crate::ops::{ExtractPiece, FindIn, search};
use crate::words::{Sought, extract, words};
use crate::{Sources, Stands};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Where people and agents write down what holds. A question that was asked before is shown with
/// its answer by `decisions.get`.
const KINDS: [&str; 5] = ["document", "ticket", "message", "project", "initiative"];
/// How many words of a question are looked for. With this many, 22 searches at most.
const TELLING: usize = 6;
/// How many passages are shown.
const SHOWN: usize = 3;
/// How many things are looked at for each search.
const LOOKS: usize = 10;
/// How long a passage is, in letters.
const PASSAGE: usize = 240;
/// Words that say nothing about what a question is about. Others that are short are left out too.
const COMMON: &str = "about after again also another anything because been before being between both cannot could \
    does doing done down each either else even every from given going have having here into just keep like made make \
    many more most much must need needs only onto other over please same shall should since some still such take than \
    that their them then there these they thing this those through under until upon used uses using very want well were \
    what when where whether which while will with within without would your yours";

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KnownIn {
    /// A question that is still open, such as `decision:k3f9`.
    pub question: String,
}
/// A place where something is written about it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Passage {
    /// Its name, such as `document:k3f9`.
    pub about: String,
    pub title: String,
    /// What it says there. The words of the question are marked.
    pub text: Vec<ExtractPiece>,
    /// Whether it is still open, or how it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<Stands>,
    /// When it last changed, in milliseconds since 1970.
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KnownOut {
    /// Those that share the most words with the question first.
    pub passages: Vec<Passage>,
}

pub struct Known;
impl Operation for Known {
    const NAME: &'static str = "search.known";
    const TITLE: &'static str = "Already written about it";
    const ABOUT: &'static str = "Passages in documents, tickets, messages and goals that have most of the telling words of an open question, where both you and whoever asked can read them. The answer may be there already. They are found by their words, so read them before you rely on them.";
    type In = KnownIn;
    type Out = KnownOut;
}
impl Query for Known {
    fn run(v: &View, i: KnownIn) -> Result<KnownOut, Fault> {
        let mut out = KnownOut { passages: vec![] };
        let asked = match readable(v, &i.question)? {
            Some(t) => (v.service::<Sources>()?.question)(v, &i.question)?.map(|q| (q, t.stands)),
            None => None,
        };
        let Some((asked, stands)) = asked else {
            return Err(Fault::not_found("question"));
        };
        if stands != Some(Stands::Open) {
            return Ok(out);
        }
        let telling = telling(&asked.text);
        if telling.len() < 2 {
            return Ok(out);
        }
        let asker = Actor::member(&asked.by, "system");
        let mut seen = BTreeSet::new();
        for some in parts(&telling, enough(telling.len())) {
            let text = some.join(" ");
            let kinds = KINDS.iter().map(|k| (*k).to_owned()).collect();
            let found = search(v, FindIn { text, kinds, limit: Some(LOOKS), ..FindIn::default() })?;
            for f in found.items {
                if !seen.insert(f.subject.clone()) || v.level_for(&asker, &f.place)? < Level::Read {
                    continue;
                }
                let old = matches!(f.stands, Some(Stands::Archived | Stands::Duplicate | Stands::Cancelled));
                let Some(t) = readable(v, &f.subject)?.filter(|_| !old) else { continue };
                // What whoever asks wrote in a conversation is where the question comes from.
                let own = f.subject.starts_with("message:") && t.who.first() == Some(&asked.by);
                if own {
                    continue;
                }
                if let Some(text) = passage(&t.title, &t.text, &telling) {
                    out.passages.push(Passage { about: f.subject, title: t.title, text, stands: t.stands, at: t.at });
                }
                if out.passages.len() == SHOWN {
                    return Ok(out);
                }
            }
        }
        Ok(out)
    }
}

/// The words that say what a question is about, the longest first. An ending such as the `s` of
/// `lifts` is left out, because everything that begins the same is found.
fn telling(question: &str) -> Vec<String> {
    let common: BTreeSet<&str> = COMMON.split_whitespace().collect();
    let long = |w: &String| w.chars().count() > 3 || !w.is_ascii();
    let mut all: Vec<String> = Sought::read(question).words.into_iter().filter(long).collect();
    all.retain(|w| !common.contains(w.as_str()));
    for w in &mut all {
        let end = ["ing", "ed", "es", "s"].into_iter().find(|e| w.ends_with(e) && w.len() >= e.len() + 4);
        if let Some(e) = end.filter(|_| w.is_ascii() && !w.ends_with("ss")) {
            w.truncate(w.len() - e.len());
        }
    }
    all.sort_by_key(|w| (std::cmp::Reverse(w.chars().count()), w.clone()));
    all.dedup();
    all.truncate(TELLING);
    all
}
/// How many of the telling words have to be there: two of three, and two at least.
fn enough(all: usize) -> usize {
    (2 * all).div_ceil(3).max(2)
}
/// Every choice of at least so many of the words, the largest first.
fn parts(all: &[String], least: usize) -> Vec<Vec<&str>> {
    let choice = |m: u32| all.iter().enumerate().filter(|(i, _)| m >> i & 1 == 1).map(|(_, w)| w.as_str()).collect();
    let mut out: Vec<Vec<&str>> = (0..1_u32 << all.len()).map(choice).collect();
    out.retain(|c| c.len() >= least);
    out.sort_by_key(|c| std::cmp::Reverse(c.len()));
    out
}
/// Where a text says it, if one place has enough of the words together with the title. Words that
/// are far apart are about different things, and a question does not answer another.
fn passage(title: &str, text: &str, telling: &[String]) -> Option<Vec<ExtractPiece>> {
    let sought = Sought { words: telling.iter().cloned().collect(), phrases: vec![] };
    let pieces = extract(text, &sought, PASSAGE)?;
    let said: String = pieces.iter().map(|(t, _)| t.as_str()).collect();
    if said.trim_end().ends_with('?') {
        return None;
    }
    let there = words(&format!("{title} {said}"));
    let has = |w: &&String| there.range((*w).clone()..).next().is_some_and(|t| t.starts_with(w.as_str()));
    let is = telling.iter().filter(has).count() >= enough(telling.len());
    is.then(|| pieces.into_iter().map(|(text, found)| ExtractPiece { text, found }).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_telling_words_are_those_that_say_what_it_is_about() {
        assert_eq!(telling("May the ferry leave before the fog lifts?"), ["ferry", "leave", "lift"]);
        assert_eq!(telling("Should we do this again?"), Vec::<String>::new());
        assert_eq!((enough(2), enough(3), enough(6)), (2, 2, 4));
        assert_eq!(parts(&telling("ferry leave lifts"), 2).len(), 4);
        let six: Vec<String> = ('a'..='f').map(String::from).collect();
        assert_eq!(parts(&six, enough(6)).len(), 22);
    }

    #[test]
    fn a_passage_has_the_words_close_together() {
        let asked = telling("May the ferry leave before the fog lifts?");
        let says = |title: &str, text: &str| passage(title, text, &asked).is_some();
        assert!(says("Rules", "No ferry leaves while there is fog."));
        assert!(says("The ferry", "It leaves at nine."), "the title counts");
        assert!(!says("Rules", &format!("The ferry is red. {} Leave the keys here.", "And so on. ".repeat(60))));
        assert!(!says("Chat", "When does the ferry leave?"), "a question is no answer");
    }
}
