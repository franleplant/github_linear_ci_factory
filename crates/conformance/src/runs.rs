//! What the log says about workflow runs, as steps of `spec/tla/Workflows.tla`.
//!
//! Runs of one workflow about the same thing are the runs of the model. In the product one command often
//! does several of its steps, so what is asked is whether some way through the model leads to what is
//! recorded. The model does the steps of a run one after the other. Here several can go on at once, so
//! each is judged as the only one that is left.

use crate::{Judged, Verdict};
use kernel::tx::Happened;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock};
use tla::{Allowed, Model, State, Trouble, Value};

pub const TEXT: &str = include_str!("../../../spec/tla/Workflows.tla");
static MODEL: LazyLock<Result<Model, String>> = LazyLock::new(|| Model::read(&[TEXT]));

const MOST: u64 = 3_000_000;
/// The limits in the model are there for TLC. Nothing is limited here.
const NO_LIMIT: i64 = 1 << 40;
/// What a command does to one run is at most so many steps of the model.
const AT_ONCE: usize = 6;
/// Whoever does the work. The log does not say of a result whose it is.
const RUNNER: &str = "a runner";

/// A step of a run: its id in the workflow, and which item of a list it is for.
type Part = (String, u64);

/// A run that has not ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Going {
    pub run: String,
    /// The position in the log at which it was made. Those made together go by their ids.
    pub seq: u64,
    pub overlap: String,
    /// As the model calls it.
    pub state: String,
    /// It was paused while it cleaned up, which the model does not know: there, whoever did it is gone.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Whether it ever began.
    pub began: bool,
    pub open: BTreeSet<Part>,
    /// Nobody knows whether these happened, until a person says so.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub unsure: BTreeSet<Part>,
    pub done: BTreeSet<Part>,
}
/// The runs of one workflow about the same thing that have not ended, in the order in which they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub id: String,
    pub runs: Vec<Going>,
}
impl Record for Line {
    const TABLE: &'static str = "conformance_runs";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// Where a run is, or how it ended. One that ended stays so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    pub run: String,
    pub line: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
}
impl Record for Place {
    const TABLE: &'static str = "conformance_run";
    type Key = String;
    fn key(&self) -> String {
        self.run.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}

/// Where what is known is kept.
pub trait Kept {
    fn line(&self, id: &str) -> Result<Option<Line>, Fault>;
    fn place(&self, run: &str) -> Result<Option<Place>, Fault>;
}
impl Kept for View<'_> {
    fn line(&self, id: &str) -> Result<Option<Line>, Fault> {
        self.get(&id.to_owned())
    }
    fn place(&self, run: &str) -> Result<Option<Place>, Fault> {
        self.get(&run.to_owned())
    }
}

/// What was kept, and what the events since then changed.
pub struct Runs<'a> {
    kept: &'a dyn Kept,
    pub lines: BTreeMap<String, Line>,
    pub places: BTreeMap<String, Place>,
}

/// What one command did to the steps of a run before it moved the run itself.
#[derive(Default)]
struct Did<'a> {
    steps: Vec<(&'a Happened, Part)>,
}

impl<'a> Runs<'a> {
    pub fn new(kept: &'a dyn Kept) -> Self {
        Runs { kept, lines: BTreeMap::new(), places: BTreeMap::new() }
    }
    fn line(&self, id: &str) -> Result<Option<Line>, Fault> {
        match self.lines.get(id) {
            Some(l) => Ok(Some(l.clone())),
            None => self.kept.line(id),
        }
    }
    fn place(&self, run: &str) -> Result<Option<Place>, Fault> {
        match self.places.get(run) {
            Some(p) => Ok(Some(p.clone())),
            None => self.kept.place(run),
        }
    }

    /// Reads everything that one command did.
    pub fn read(&mut self, did: &[Happened]) -> Result<Vec<Judged>, Fault> {
        let mut out = Vec::new();
        // Steps are told before their run.
        let mut open: BTreeMap<&str, Did> = BTreeMap::new();
        for h in did {
            let d = &h.event.data;
            let run = word(d, "run");
            match h.event.kind.as_str() {
                "step.changed" => {
                    let part = (word(d, "step").to_owned(), d["item"].as_u64().unwrap_or_default());
                    open.entry(run).or_default().steps.push((h, part));
                }
                "run.changed" | "run.finished" => {
                    let steps = open.remove(run).unwrap_or_default();
                    self.moved(run, &steps, Some(h), &mut out)?;
                }
                _ => {}
            }
        }
        for (run, steps) in open {
            self.moved(run, &steps, None, &mut out)?;
        }
        Ok(out)
    }

    /// A run was made, or moved, or only its steps did.
    fn moved(&mut self, run: &str, did: &Did, to: Option<&Happened>, out: &mut Vec<Judged>) -> Result<(), Fault> {
        let said = |h: &Happened, step: &str, verdict| Judged {
            seq: h.seq,
            at: h.at,
            subject: h.event.subject.clone(),
            step: step.into(),
            verdict,
        };
        let to = to.map(|h| (h, word(&h.event.data, "state")));
        let Some(place) = self.place(run)? else {
            let Some((h, state)) = to else { return Ok(()) };
            let d = &h.event.data;
            let (Some(id), Some(overlap)) = (d["line"].as_str(), d["overlap"].as_str()) else {
                // Made before this log begins, or by an older release.
                out.push(said(h, action(state), Verdict::Unknown));
                return Ok(());
            };
            let mut line = self.line(id)?.unwrap_or_else(|| Line { id: id.into(), runs: vec![] });
            let new = Going {
                run: run.into(),
                seq: h.seq,
                overlap: overlap.into(),
                state: "queued".into(),
                held: false,
                began: false,
                open: BTreeSet::new(),
                unsure: BTreeSet::new(),
                done: BTreeSet::new(),
            };
            out.push(said(h, "Handle", line.join(new)?));
            self.lines.insert(line.id.clone(), line);
            self.places.insert(run.into(), Place { run: run.into(), line: id.into(), ended: None });
            return Ok(());
        };
        let mut line = self.line(&place.line)?.unwrap_or_default();
        let Some(n) = line.runs.iter().position(|r| r.run == run) else {
            // It ended, and nothing more can come of it.
            let works = |s: &&(&Happened, Part)| is_work(s.0) && word(&s.0.event.data, "state") == "running";
            if let Some((h, _)) = did.steps.iter().find(works) {
                out.push(said(h, "Effect", Verdict::NotAllowed));
            }
            if let Some((h, state)) = to {
                out.push(said(h, action(state), Verdict::NotAllowed));
            }
            return Ok(());
        };
        for (h, part) in &did.steps {
            let state = word(&h.event.data, "state");
            let r = &mut line.runs[n];
            let begins = state == "running" && !r.open.contains(part);
            let ends = matches!(state, "succeeded" | "failed") && !r.unsure.contains(part);
            match state {
                "running" | "waiting" | "unknown" => drop(r.open.insert(part.clone())),
                _ => drop(r.open.remove(part)),
            }
            if state == "unknown" {
                r.unsure.insert(part.clone());
            } else {
                r.unsure.remove(part);
            }
            match h.event.data["cleanup"].as_bool() {
                _ if !(begins || ends) => {}
                None => out.push(said(h, "Effect", Verdict::Unknown)),
                Some(true) => {}
                Some(false) => out.push(said(h, "Effect", line.works(n, part)?)),
            }
            if state == "succeeded" {
                line.runs[n].done.insert(part.clone());
            }
        }
        // Nothing was said about the run itself, so it is where it was.
        let Some((h, state)) = to else {
            self.lines.insert(line.id.clone(), line);
            return Ok(());
        };
        // The model has no failure: a run ends well or is cancelled. What failed was at least running.
        out.push(said(h, action(state), line.goes(n, state)?));
        let r = &mut line.runs[n];
        r.began |= matches!(state, "running" | "waiting" | "cancelling");
        if matches!(state, "succeeded" | "failed" | "cancelled") {
            line.runs.remove(n);
            let ended = Some(state.to_owned());
            self.places.insert(run.into(), Place { run: run.into(), line: line.id.clone(), ended });
        } else {
            r.held = state == "paused" && r.state == "cleaning";
            if !r.held {
                r.state = named(state).into();
            }
        }
        self.lines.insert(line.id.clone(), line);
        Ok(())
    }
}

/// Not cleanup, which goes on after a run was cancelled.
fn is_work(h: &Happened) -> bool {
    h.event.data["cleanup"] == false
}
fn word<'a>(d: &'a Json, k: &str) -> &'a str {
    d[k].as_str().unwrap_or_default()
}
/// The state of a run as the model calls it.
fn named(state: &str) -> &str {
    if state == "cancelling" { "cleaning" } else { state }
}
/// The step of the model that leads to a state.
fn action(state: &str) -> &'static str {
    match state {
        "queued" => "Continue",
        "running" => "Start",
        "waiting" => "AskApproval",
        "paused" => "Pause",
        "cancelling" => "Cancel",
        "cancelled" => "CleanedUp",
        _ => "Succeed",
    }
}

impl Line {
    /// A new run joins, if the model would make one.
    fn join(&mut self, new: Going) -> Result<Verdict, Fault> {
        let event = event_of(&new.run);
        let others: Vec<&Going> = self.runs.first().into_iter().collect();
        let mut now = state(&others, None);
        now.insert("inbox".into(), Value::set([event.clone()]));
        let known = Value::fun([("id".into(), event.clone()), ("on".into(), Value::Bool(true))]);
        now.insert("events".into(), Value::set([known]));
        let verdict = match allowed(&others, &new.overlap, false, false)?.next(&now, "Handle", &[event]) {
            Ok(next) if next.iter().any(|s| s["runs"].members().len() > others.len()) => Verdict::Allowed,
            Ok(_) => Verdict::NotAllowed,
            Err(t) => trouble("Handle", t)?,
        };
        self.runs.push(new);
        self.runs.sort_by(|a, b| (a.seq, &a.run).cmp(&(b.seq, &b.run)));
        Ok(verdict)
    }
    /// Run `n`, and the first one if that is another. The model asks of the others only whether one is
    /// ahead, and thousands can wait.
    fn those(&self, n: usize) -> Vec<&Going> {
        self.runs[..n].first().into_iter().chain([&self.runs[n]]).collect()
    }
    /// A step of run `n` begins or ends, so the run is running at some moment, and it was not done before.
    fn works(&self, n: usize, part: &Part) -> Result<Verdict, Fault> {
        let (r, runs) = (&self.runs[n], |r: &Value| text_of(r, "state") == "running");
        // One that is paused does nothing until it goes on, which is said first.
        let way = match self.way(n, "Continue", true, r.done.contains(part), runs)? {
            Ok(s) => s,
            Err(v) => return Ok(v),
        };
        let those = self.those(n);
        let i = index(those.len() - 1);
        let attempt = way["runs"].of(&i).and_then(|r| r.at("attempt")).cloned().unwrap_or(Value::Int(0));
        let args = [RUNNER.into(), i, attempt];
        Ok(match allowed(&those, &r.overlap, true, false)?.next(&way, "Effect", &args) {
            Ok(next) if !next.is_empty() => Verdict::Allowed,
            Ok(_) => Verdict::NotAllowed,
            Err(t) => trouble("Effect", t)?,
        })
    }
    /// Run `n` gets to a state.
    fn goes(&self, n: usize, state: &str) -> Result<Verdict, Fault> {
        let r = &self.runs[n];
        // Something is left to do, unless it says that all is done.
        let left = state != "succeeded" || r.open.iter().any(|p| !r.done.contains(p));
        // Paused in the middle of cleaning up: whoever did it is gone, and it goes on from there.
        let held = state == "paused" && r.state == "cleaning";
        let there = |r: &Value| match state {
            "paused" if held => text_of(r, "state") == "cleaning" && text_of(r, "runner") == "nobody",
            "failed" => text_of(r, "state") == "running",
            _ => text_of(r, "state") == named(state),
        };
        Ok(self.way(n, "", left, false, there)?.map_or_else(|v| v, |_| Verdict::Allowed))
    }

    /// Looks for a way through the model that ends where it is `there`, moving only run `n`.
    fn way(
        &self,
        n: usize,
        without: &str,
        left: bool,
        done: bool,
        there: impl Fn(&Value) -> bool,
    ) -> Result<Result<State, Verdict>, Fault> {
        let those = self.those(n);
        let allowed = allowed(&those, &self.runs[n].overlap, left, left)?;
        let n = those.len() - 1;
        let mut now = vec![state(&those, done.then_some(n))];
        let mut seen: BTreeSet<State> = now.iter().cloned().collect();
        let (i, runner) = (index(n), Value::text(RUNNER));
        for _ in 0..=AT_ONCE {
            if let Some(s) = now.iter().find(|s| s["runs"].of(&i).is_some_and(&there)) {
                return Ok(Ok(s.clone()));
            }
            let mut next = Vec::new();
            for s in &now {
                for name in [
                    "Start",
                    "Resume",
                    "AskApproval",
                    "Approve",
                    "Pause",
                    "Continue",
                    "Cancel",
                    "Stall",
                    "CleanedUp",
                    "Succeed",
                ] {
                    if name == without {
                        continue;
                    }
                    let both = [i.clone(), runner.clone()];
                    let args = if matches!(name, "Start" | "Resume") { &both[..] } else { &both[..1] };
                    match allowed.next(s, name, args) {
                        Ok(all) => next.extend(all.into_iter().map(asked_again(n)).filter(|s| seen.insert(s.clone()))),
                        Err(t) => return Ok(Err(trouble(name, t)?)),
                    }
                }
            }
            now = next;
        }
        Ok(Err(Verdict::NotAllowed))
    }
}

/// `asks` is whether the step that is left may wait for someone. Whether they agreed is not in the log.
fn allowed(runs: &[&Going], overlap: &str, left: bool, asks: bool) -> Result<Allowed<'static>, Fault> {
    let model = match &*MODEL {
        Ok(m) => m,
        Err(e) => return Err(Fault::Broken(format!("Workflows.tla: {e}"))),
    };
    let limit = |n: &str| (n.into(), Value::Int(NO_LIMIT));
    let overlap = if overlap == "cancel_older" { "cancelOlder" } else { overlap };
    let constants: BTreeMap<Arc<str>, Value> = BTreeMap::from([
        ("Roots".into(), Value::set(runs.iter().map(|r| Value::text(&r.run)))),
        // What is left to do is one step, which may have to wait for someone.
        ("Steps".into(), Value::set(left.then_some(Value::Int(1)))),
        ("GateStep".into(), Value::Int(i64::from(asks))),
        ("Runners".into(), Value::set([RUNNER.into()])),
        ("Overlap".into(), overlap.into()),
        ("Bug".into(), "none".into()),
        limit("MaxDepth"),
        limit("MaxStall"),
        limit("MaxRedeliver"),
        limit("MaxToggle"),
        limit("MaxPause"),
    ]);
    Ok(Allowed { model, constants, most: MOST })
}
/// With what the step in question did, if it was done before.
fn state(runs: &[&Going], done: Option<usize>) -> State {
    let one = |r: &&Going| {
        let works = !r.held && matches!(r.state.as_str(), "running" | "waiting" | "cleaning");
        Value::fun([
            ("event".into(), event_of(&r.run)),
            ("state".into(), Value::text(&r.state)),
            ("step".into(), Value::Int(1)),
            ("runner".into(), if works { RUNNER.into() } else { "nobody".into() }),
            ("attempt".into(), Value::Int(i64::from(r.began))),
            ("approved".into(), Value::Bool(false)),
        ])
    };
    let owned = (1i64..).zip(runs).filter(|(_, r)| r.began).map(|(n, _)| Value::seq([Value::Int(n), Value::Int(1)]));
    let effect = |n: usize| {
        Value::fun([
            ("run".into(), index(n)),
            ("step".into(), Value::Int(1)),
            ("state".into(), "running".into()),
            ("live".into(), Value::Bool(true)),
            ("approved".into(), Value::Bool(true)),
        ])
    };
    BTreeMap::from([
        ("events".into(), Value::set([])),
        ("on".into(), Value::Bool(true)),
        ("inbox".into(), Value::set([])),
        ("outcome".into(), Value::seq([])),
        ("runs".into(), Value::seq(runs.iter().map(one))),
        ("believes".into(), Value::fun([(RUNNER.into(), Value::set(owned))])),
        ("effects".into(), Value::seq(done.map(effect))),
        ("stalls".into(), Value::Int(0)),
        ("redelivered".into(), Value::Int(0)),
        ("toggles".into(), Value::Int(0)),
        ("pauses".into(), Value::Int(0)),
    ])
}

/// An event that starts a run. Which one it was is not in the log, so each run has one of its own.
fn event_of(run: &str) -> Value {
    Value::seq([Value::text(run), Value::Int(0)])
}
fn index(n: usize) -> Value {
    Value::Int(i64::try_from(n + 1).unwrap_or(i64::MAX))
}
fn text_of<'a>(r: &'a Value, field: &str) -> &'a str {
    match r.at(field) {
        Some(Value::Text(t)) => t,
        _ => "",
    }
}
/// The next step may ask again, as the model's only one that asks was another. What the model counts to
/// stay small says nothing here, and would make equal states differ.
fn asked_again(n: usize) -> impl Fn(State) -> State {
    move |mut s| {
        for c in ["stalls", "pauses"] {
            s.insert(c.into(), Value::Int(0));
        }
        if let Some(Value::Fun(r)) = s["runs"].of(&index(n)) {
            let mut r = (**r).clone();
            r.insert("approved".into(), Value::Bool(false));
            if let Value::Fun(all) = &s["runs"] {
                let mut all = (**all).clone();
                all.insert(index(n), Value::Fun(Arc::new(r)));
                s.insert("runs".into(), Value::Fun(Arc::new(all)));
            }
        }
        s
    }
}
/// A model that cannot be read is a mistake here. One that takes too long only leaves this undecided.
fn trouble(name: &str, t: Trouble) -> Result<Verdict, Fault> {
    match t {
        Trouble::TooLong => Ok(Verdict::TooLarge),
        Trouble::Unclear(e) => Err(Fault::Broken(format!("Workflows.tla, {name}: {e}"))),
    }
}
