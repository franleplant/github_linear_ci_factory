//! Which tests stop a change, and who stands behind each (FAC-28).
//!
//! A test needs no person's agreement, so an agent can add one that stops everybody. Whoever it stops
//! can see what brought it, what it is meant to show, and whether a person ever agreed to that.

use crate::claims::{Done, change, find, state};
use crate::format::Ended;
use crate::intake::{damaged, links};
use crate::links::Wrote;
use crate::model::*;
use crate::standing::{Pool, accepts_now};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The most tests that are named at once.
const MOST: usize = 50;

/// A claim that a test is evidence for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestFor")]
pub struct For {
    pub claim: String,
    pub text: String,
    /// The person who agreed that this test shows it. Absent if no person did, also when only an agent
    /// did or the test says something else since.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_by: Option<Author>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TestThatStops")]
pub struct Stopping {
    /// The tool and what it calls the test, such as `JUnit/cart > adds a line`.
    pub check: String,
    /// What it said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// What brought it. Absent if it was not found in the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrote: Option<Wrote>,
    /// What it is evidence for. Empty if it supports no claim.
    pub claims: Vec<For>,
    /// Who stands behind it, in one sentence.
    pub behind: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StoppingIn {
    /// Such as `pull:12`.
    pub on: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StoppingOut {
    pub tests: Vec<Stopping>,
    /// How many more failed.
    pub more: u64,
}
operation!(WhatStops: StoppingIn => StoppingOut, "evidence.failing_tests", "Tests that stop it", "The tests that failed on this version of a change. For each: what added it, who wrote it, the claim it supports, and which person accepted that. Question one with evidence.question_test.");
impl Query for WhatStops {
    fn run(v: &View, i: StoppingIn) -> Result<StoppingOut, Fault> {
        let c = change(v, &i.on)?;
        let pool = Pool::open(v, &c)?;
        let mut failed = Vec::new();
        for check in pool.checks() {
            let all = pool.results(check).map_err(damaged)?;
            // What someone outside reports stops nothing until it is accepted.
            let ours = |r: &&crate::standing::Result1| matches!(r.shot.source, Provenance::Run(_));
            if let Some(r) = all.iter().filter(ours).find(|r| r.shot.current && r.shot.item.ended == Ended::Failed) {
                failed.push(r.shot.clone());
            }
        }
        let more = failed.len().saturating_sub(MOST) as u64;
        let mut tests = Vec::new();
        for shot in failed.into_iter().take(MOST) {
            let (path, line) = shot.says.as_ref().map_or((None, None), |s| (s.path.clone(), s.line));
            let wrote = match (&path, line) {
                (Some(p), Some(l)) => (links(v)?.wrote)(v, &c, shot.commit, p, l)?,
                _ => None,
            };
            let mut claims = Vec::new();
            for m in v.by::<Match>("check", &(&c.repo, &shot.check), None, usize::MAX)?.items {
                // The claim can be gone, or of a ticket that the reader may not see.
                let known = match find(v, &c.repo, &m.claim) {
                    Err(Fault::Refused(_)) => continue,
                    known => known?,
                };
                if state(v, &c.repo, &m.claim)?.withdrawn.is_some() {
                    continue;
                }
                let holds = accepts_now(&pool, &known.text, &m)?.0;
                let by = m.accepted.filter(|a| a.of == holds).map(|a| a.by);
                let by = by.map(|by| Ok::<_, Fault>((is_a_person(v, &by)?, by))).transpose()?;
                let accepted_by = by.filter(|(person, _)| *person).map(|(_, by)| by);
                claims.push(For { claim: m.claim, text: known.text, accepted_by });
            }
            let behind = behind(wrote.as_ref(), &claims);
            tests.push(Stopping { check: shot.check, why: shot.item.why, path, line, wrote, claims, behind });
        }
        Ok(StoppingOut { tests, more })
    }
}
/// Done by a person, themselves or with a program that acts for them.
fn is_a_person(v: &View, by: &Author) -> Result<bool, Fault> {
    let m = v.get::<Member>(&by.member)?;
    Ok(by.run.is_none() && m.is_some_and(|m| m.kind == MemberKind::Person))
}
fn behind(wrote: Option<&Wrote>, claims: &[For]) -> String {
    let approved = wrote.is_some_and(|w| !w.approved_by.is_empty());
    let accepted = claims.iter().any(|c| c.accepted_by.is_some());
    let what = match (claims.is_empty(), accepted, approved) {
        (true, _, true) => "It supports no claim. A person approved the change that added it.",
        (true, _, false) => "It supports no claim, and no person accepted it.",
        (false, true, _) => "A person accepted that it shows what it is for.",
        (false, false, true) => {
            "No person accepted that it shows what it is for. A person approved the change that added it."
        }
        (false, false, false) => "No person accepted it.",
    };
    let here = wrote.is_some_and(|w| w.here);
    if here { format!("This change added it. {what}") } else { what.into() }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct QuestionTestIn {
    /// The change that it stops, such as `pull:12`.
    pub on: String,
    /// The test, as evidence.failing_tests names it.
    pub check: String,
    /// Why it should not stop this, or what is unclear about it.
    pub text: String,
}
operation!(Question: QuestionTestIn => Done, "evidence.question_test", "Question this test", "Asks about a test that stops a change. The question goes to the pull request that added the test, where its author and reviewers read it, or to this one if that is not known.");
impl Command for Question {
    fn run(tx: &mut Tx, i: QuestionTestIn) -> Result<Done, Fault> {
        let text = i.text.trim();
        if text.is_empty() {
            return Err(Fault::invalid("Say why it should not stop this, or what is unclear about it."));
        }
        let all = WhatStops::run(tx, StoppingIn { on: i.on.clone() })?.tests;
        let Some(t) = all.into_iter().find(|t| t.check == i.check) else {
            return Err(Fault::conflict(
                "That test does not stop this change now. Look at evidence.failing_tests again.",
            ));
        };
        let c = change(tx, &i.on)?;
        let to = t.wrote.and_then(|w| w.change).unwrap_or_else(|| c.subject.clone());
        let place = t.path.map_or(String::new(), |p| format!(" in `{p}`"));
        let text = format!("The test `{}`{place} stops {}. {text}", t.check.replace('`', "'"), c.subject);
        (links(tx)?.say)(tx, &to, text)?;
        Ok(Done {})
    }
}

/// The most tests that a refusal names.
const NAMED: usize = 3;
/// The same for someone who is refused because of them. It names claims and changes, and leaves out what
/// people wrote in them.
pub fn in_words(v: &View, on: &str) -> Result<Vec<String>, Fault> {
    let all = WhatStops::run(v, StoppingIn { on: on.into() })?;
    let mut out = Vec::new();
    for t in all.tests.iter().take(NAMED) {
        let mut text = format!("The test {} failed.", t.check);
        if let Some(w) = t.wrote.as_ref().filter(|w| !w.here) {
            let name = w.by.as_ref().map(|by| v.get::<Member>(&by.member)).transpose()?.flatten().map(|m| m.name);
            let who = name.unwrap_or_else(|| w.name.clone());
            let what = w.change.clone().unwrap_or_else(|| format!("commit {}", w.commit.get(..8).unwrap_or(&w.commit)));
            text += &format!(" {who} added it with {what}.");
        }
        if !t.claims.is_empty() {
            let claims: Vec<&str> = t.claims.iter().map(|c| c.claim.as_str()).collect();
            text +=
                &format!(" It is for {} {}.", if claims.len() == 1 { "claim" } else { "claims" }, claims.join(", "));
        }
        out.push(format!("{text} {}", t.behind));
    }
    if !out.is_empty() {
        out.push("See all of them with evidence.failing_tests, and question one with evidence.question_test.".into());
    }
    Ok(out)
}
