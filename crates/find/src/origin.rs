//! Where words come from (FAC-29): who wrote them first, where, and whether any person ever did. Agents
//! coin names and rules, and pass them on as if everybody knew them. Whoever meets one can trace it here
//! from any text. No model is asked: it is what is written, as far as whoever asks can read it.

use crate::Sources;
use crate::ops::{ExtractPiece, FindIn, search};
use crate::words::{Sought, extract, one, uses};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many things with the words are looked at. What more have is a word that everybody uses.
const LOOKS: usize = 300;
/// The longest name to look for, in letters.
const LONGEST: usize = 80;
/// How long the passage is that shows it, in letters.
const PASSAGE: usize = 200;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OriginIn {
    /// A word or a short name, exactly as it is used, such as `cold lane`. One or many of it is the same.
    pub words: String,
}
/// A place where someone wrote the words.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WordUse {
    /// What it is written in, such as `message:k3f9` or `ticket:k3f9`.
    pub about: String,
    pub title: String,
    /// The member who wrote it. Empty if nobody is known.
    pub by: String,
    pub at: u64,
    /// What it says there. The words are marked.
    pub text: Vec<ExtractPiece>,
    /// The text was or may have been changed since, so the words can be newer, and from someone else.
    pub changed: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OriginOut {
    /// The words as they were looked for: without marks around them, and for one if they were for many.
    /// Explain them with `memory.save` under this word.
    pub words: String,
    /// The earliest that you can read. Absent if nothing that you can read has the words.
    pub first: Option<WordUse>,
    /// The earliest by a person. Absent if only agents wrote it, as far as you can read.
    pub first_person: Option<WordUse>,
    /// How many tickets, messages and other things have the words, and how many members wrote them.
    pub places: u64,
    pub people: u64,
    pub agents: u64,
    /// So many have the words that not all were looked at, so there may be an earlier one.
    pub more: bool,
}

pub struct Origins;
impl Operation for Origins {
    const NAME: &'static str = "search.origin";
    const TITLE: &'static str = "Where words come from";
    const ABOUT: &'static str = "Who wrote a word or a name first, where and when, and whether any person ever wrote it or only agents did. Use it when you meet a word or a rule that you do not know. It goes by what is written in tickets, notes, messages, pull requests, documents and saved facts that you can read, and not by code. What was written less than a minute ago may be missing.";
    type In = OriginIn;
    type Out = OriginOut;
}
impl Query for Origins {
    fn run(v: &View, i: OriginIn) -> Result<OriginOut, Fault> {
        let mut shown = i.words.trim().trim_matches(|c: char| !c.is_alphanumeric()).to_owned();
        let name = one(&shown);
        // One and many of it are explained once.
        if shown.to_lowercase() == format!("{name}s") {
            shown.pop();
        }
        if name.chars().count() < 2 || i.words.chars().count() > LONGEST || i.words.trim().contains('\n') {
            return Err(Fault::invalid(format!("Give one word or a short name, with 2 to {LONGEST} letters.")));
        }
        let wrote = v.service::<Sources>()?.wrote;
        let quoted = format!("\"{}\"", name.replace('"', " "));
        let sought = Sought::read(&quoted);
        let mut out =
            OriginOut { words: shown, first: None, first_person: None, places: 0, people: 0, agents: 0, more: false };
        if sought.is_empty() {
            return Ok(out);
        }
        let (mut people, mut agents) = (BTreeSet::new(), BTreeSet::new());
        let (mut after, mut looked) = (None, 0);
        loop {
            let page = search(v, FindIn { text: quoted.clone(), after, limit: Some(50), ..FindIn::default() })?;
            looked += page.items.len();
            for f in page.items {
                let mut is_there = false;
                for w in wrote(v, &f.subject)?.into_iter().filter(|w| uses(&w.text, &name)) {
                    is_there = true;
                    let writer = v.get::<Member>(&w.by)?;
                    let by_person = writer.as_ref().is_some_and(|m| !m.is_agent());
                    if writer.is_some() {
                        if by_person { &mut people } else { &mut agents }.insert(w.by.clone());
                    }
                    let is_earlier =
                        |than: &Option<WordUse>| than.as_ref().is_none_or(|t| (w.at, &f.subject) < (t.at, &t.about));
                    let (first, person) = (is_earlier(&out.first), by_person && is_earlier(&out.first_person));
                    if !first && !person {
                        continue;
                    }
                    let pieces = extract(&w.text, &sought, PASSAGE).unwrap_or_default();
                    let this = WordUse {
                        about: f.subject.clone(),
                        title: f.title.clone(),
                        by: w.by,
                        at: w.at,
                        text: pieces.into_iter().map(|(text, found)| ExtractPiece { text, found }).collect(),
                        changed: w.changed,
                    };
                    if person {
                        out.first_person = Some(this.clone());
                    }
                    if first {
                        out.first = Some(this);
                    }
                }
                out.places += u64::from(is_there);
            }
            after = page.next;
            if after.is_none() || looked >= LOOKS {
                break;
            }
        }
        out.more = after.is_some();
        (out.people, out.agents) = (people.len() as u64, agents.len() as u64);
        Ok(out)
    }
}
