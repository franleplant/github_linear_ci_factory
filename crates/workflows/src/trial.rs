//! Trying a workflow without effects (WF-7, WF-8). A test is a run like any other, so that it shows
//! exactly what a real one would do, except for its steps: each only says what it would do, unless
//! whoever tests lets it act, or gives it a result.
//!
//! A test acts as whoever makes it, never as the workflow's owner, because its text may be one that
//! nobody accepted. It counts for no check, no limit and no other workflow.

use crate::definition::{self, Definition, Kind, Step, Trigger};
use crate::engine::{self, Doing, Start, version};
use crate::expr::{self, Piece};
use crate::in_code::{Repositories, has_secret};
use crate::model::*;
use crate::ops::{may_grant, operation, sound, workflow};
use crate::triggers;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Try>().query::<Past>().query::<Tests>()
}

/// What makes a run a test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunTrial")]
pub struct Trial {
    pub by: kernel::Author,
    /// The text is not that of a saved version.
    pub changed: bool,
    /// Why this event would not have started the workflow. The test went on all the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub would_not: Option<String>,
    /// Each condition for starting, and whether it held.
    pub conditions: Vec<Condition>,
    /// What to do instead of only saying what a step would do, by its `id`.
    #[serde(default)]
    pub steps: BTreeMap<String, How>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TrialCondition")]
pub struct Condition {
    /// The trigger's position in `on`. Left out for the condition of the whole workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<u64>,
    /// As it is written, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// Left out if it held.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not: Option<String>,
}
/// What a step does in a test.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TrialStep")]
pub enum How {
    /// What it always does, with its effects.
    Act,
    /// Nothing. It only says what it would do, without finding out whether it would be allowed.
    /// A question counts as answered with what it recommends, or else with its first option.
    Say,
    /// Nothing. It takes the result that the step of the same name had in this run.
    ResultOf(String),
    /// Nothing. It succeeds with this output.
    Output(Value),
}
/// What a step of a test would have done.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WouldDo")]
pub struct Would {
    /// As in the workflow, with its values filled in. Values that only a step that was not done
    /// could give stay as they are written.
    pub what: Value,
    /// What it would cost, in millionths of a dollar.
    pub cost: u64,
    /// `cost` is what it cost on average lately, and not the most that it could.
    pub usual: bool,
}

/// The text of a test, if it is not that of a saved version.
#[derive(Clone, Serialize, Deserialize)]
struct Tried {
    run: String,
    place: Scope,
    definition: Definition,
}
impl Record for Tried {
    const TABLE: &'static str = "workflow_tried";
    type Key = String;
    fn key(&self) -> String {
        self.run.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
/// What a run goes by.
pub(crate) fn definition(v: &View, run: &Run) -> Result<Definition, Fault> {
    if run.trial.as_ref().is_some_and(|t| t.changed) {
        let t = v.get::<Tried>(&run.id)?.ok_or_else(|| Fault::Broken("the text of a test is missing".into()))?;
        return Ok(t.definition);
    }
    Ok(version(v, &run.workflow, run.version)?.definition)
}

/// Whether an event comes from a test, so that nothing else starts because of it.
pub(crate) fn is_of_test(v: &View, e: &Event) -> Result<bool, Fault> {
    if !e.kind.starts_with("run.") && !e.kind.starts_with("step.") {
        return Ok(false);
    }
    let run = e.data["run"].as_str().map(|r| v.get::<Run>(&r.to_owned())).transpose()?.flatten();
    Ok(run.is_some_and(|r| r.trial.is_some()))
}

/// The steps whose output nobody knows, because they were not done.
fn unknown(doing: &Doing) -> Vec<&str> {
    let not_done = |s: &&StepRun| s.item == 0 && s.would.is_some() && s.output.is_null();
    let groups = |s: &&StepRun| doing.steps.iter().any(|x| x.at == s.at && x.item > 0 && x.would.is_some());
    doing.steps.iter().filter(|s| not_done(s) || (s.item == 0 && groups(s))).map(|s| s.id.as_str()).collect()
}
fn is_open(e: &expr::Expr, unknown: &[&str]) -> bool {
    expr::paths(e).iter().any(|p| match p {
        [first, ..] if first == "secrets" => true,
        [first, id, field, ..] => first == "steps" && field == "output" && unknown.contains(&id.as_str()),
        _ => false,
    })
}
/// Fills in what is known, and answers whether anything was not.
fn sketch(v: &Value, about: &Value, unknown: &[&str], open: &mut bool) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => {
            let mut out = String::new();
            let all = expr::pieces(s)?;
            for p in &all {
                match p {
                    Piece::Text(t) => out += t,
                    Piece::Value(e) if is_open(e, unknown) => {
                        *open = true;
                        out += &format!("{{{{ {e} }}}}");
                    }
                    Piece::Value(e) if all.len() == 1 => return Ok(expr::value(e, about)),
                    Piece::Value(e) => match expr::value(e, about) {
                        Value::Null => {}
                        Value::String(s) => out += &s,
                        v => out += &v.to_string(),
                    },
                }
            }
            out.into()
        }
        Value::Array(a) => a.iter().map(|v| sketch(v, about, unknown, open)).collect::<Result<_, _>>()?,
        Value::Object(o) => {
            let mut all = serde_json::Map::new();
            for (k, v) in o {
                all.insert(k.clone(), sketch(v, about, unknown, open)?);
            }
            all.into()
        }
        v => v.clone(),
    })
}
/// The part of a step that says what it does.
fn deed(s: &Step) -> Result<Value, Fault> {
    let named = |name: &str, v: Value| json!({ name: v });
    Ok(match s.kind() {
        Kind::Act => named("act", serde_json::to_value(&s.act)?),
        Kind::Call => named("call", serde_json::to_value(&s.call)?),
        Kind::Ask => named("ask", serde_json::to_value(&s.ask)?),
        Kind::Wait => named("wait", serde_json::to_value(&s.wait)?),
        Kind::Workflow => named("workflow", serde_json::to_value(&s.workflow)?),
        Kind::Agent => named("agent", serde_json::to_value(&s.agent)?),
        Kind::Command => json!({ "run": s.run, "image": s.image, "env": s.env }),
        Kind::Deploy => json!({ "deploy": s.deploy, "run": s.run }),
        Kind::Preview => json!({ "preview": s.preview, "run": s.run }),
        Kind::Workbench => json!({ "workbench": s.workbench, "image": s.image, "setup": s.setup }),
    })
}

/// What an attempt cost on average in the latest runs that did it, or the most that it can.
fn cost(v: &View, run: &Run, s: &Step) -> Result<(u64, bool), Fault> {
    const LATELY: usize = 10;
    let most = match &s.agent {
        // An agent stops at what its step or the run may cost.
        Some(a) => crate::definition::Limits { dollars: a.dollars, ..run.limits.clone() }.cost().min(run.limits.cost()),
        None => s.most(),
    };
    if most == 0 {
        return Ok((0, false));
    }
    let (mut sum, mut count) = (0_u64, 0_u64);
    for r in v.by::<Run>("workflow", &(&run.workflow,), None, LATELY)?.items {
        for x in v.list::<StepRun>(&(&r.id,), None, usize::MAX)?.items {
            if x.id == s.id && x.items.is_none() && x.state == StepState::Succeeded && x.reused_from.is_none() {
                (sum, count) = (sum.saturating_add(x.cost), count + 1);
            }
        }
    }
    Ok(sum.checked_div(count).map_or((most, false), |mean| (mean.min(most), true)))
}

/// How a step of a test ends without being done.
pub(crate) enum Instead {
    /// It is done as always.
    Nothing,
    End {
        ok: bool,
        output: Value,
        note: &'static str,
        would: Option<Would>,
        from: Option<String>,
    },
    Refuse(String),
    /// Plumbline finds out whether it would be allowed, and what it would answer.
    Rehearse(Would),
}
pub(crate) fn instead(v: &View, doing: &Doing, i: usize, step: &Step, about: &Value) -> Result<Instead, Fault> {
    let Some(trial) = &doing.run.trial else { return Ok(Instead::Nothing) };
    match trial.steps.get(&step.id) {
        Some(How::Act) => return Ok(Instead::Nothing),
        Some(How::Output(output)) => {
            let note = "Not done. The test gave it this result.";
            return Ok(Instead::End { ok: true, output: output.clone(), note, would: None, from: None });
        }
        Some(How::ResultOf(run)) => {
            let old = result_of(v, run, &step.id)?;
            let Some(old) = old else { return Ok(Instead::Refuse("The result to use is gone.".into())) };
            let ok = old.state == StepState::Succeeded;
            let from = Some(old.reused_from.unwrap_or(old.run));
            return Ok(Instead::End { ok, output: old.output, note: "", would: None, from });
        }
        Some(How::Say) | None => {}
    }
    let say = trial.steps.contains_key(&step.id);
    let unknown = unknown(doing);
    let mut open = false;
    if step.is_many() && doing.steps[i].item == 0 {
        // Each of them says what it would do, unless not even the list is known.
        if let Some(Err(why)) = step.each.as_ref().map(|each| sketch(each, about, &unknown, &mut open)) {
            return Ok(Instead::Refuse(why));
        }
        if !open {
            return Ok(Instead::Nothing);
        }
    }
    let what = match sketch(&deed(step)?, about, &unknown, &mut open) {
        Ok(what) => what,
        Err(why) => return Ok(Instead::Refuse(why)),
    };
    if what.to_string().len() > engine::OUTPUT {
        return Ok(Instead::Refuse("What it would do is too long to show.".into()));
    }
    let (cost, usual) = cost(v, &doing.run, step)?;
    let would = Would { what, cost, usual };
    if step.act.is_some() && !open && !say {
        return Ok(Instead::Rehearse(would));
    }
    if let Some(ask) = step.ask.as_ref().filter(|_| doing.steps[i].item > 0 || !step.is_many()) {
        // What follows usually waits for an answer, so the test goes on as if there were one.
        let answer = ask.recommend.as_ref().or(ask.options.first());
        let output = json!({ "answer": answer });
        let note = "Nobody was asked, because this is a test.";
        return Ok(Instead::End { ok: true, output, note, would: Some(would), from: None });
    }
    let note = if step.act.is_some() && !say {
        "Not done. It needs something from a step that was not done, so whether it would be allowed is not known."
    } else {
        "Not done, because this is a test."
    };
    Ok(Instead::End { ok: true, output: Value::Null, note, would: Some(would), from: None })
}
fn result_of(v: &View, run: &str, step: &str) -> Result<Option<StepRun>, Fault> {
    let all = v.list::<StepRun>(&(run,), None, usize::MAX)?.items;
    let ended = |s: &StepRun| matches!(s.state, StepState::Succeeded | StepState::Failed) && s.would.is_none();
    Ok(all.into_iter().find(|s| s.id == step && s.item == 0 && ended(s)))
}

operation!(Try: TryIn => Run, "workflows.try", "Test workflow", "Shows what a workflow would do for a past or a made-up event, without doing it. Each step only says what it would do and cost, unless you let it act or give it a result.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowTryIn")]
pub struct TryIn {
    pub workflow: String,
    /// A text that is not saved. The version in force if left out.
    #[serde(default)]
    pub text: Option<String>,
    /// Something that happened. Started by hand if left out.
    #[serde(default)]
    pub event: Option<TryEvent>,
    #[serde(default)]
    pub inputs: BTreeMap<String, Value>,
    /// The exact version of a repository it is about, if the event does not say.
    #[serde(default)]
    pub contents: Option<Contents>,
    /// Steps that do more than say what they would do, by their `id`. Letting one act needs manage
    /// access, and it acts as you.
    #[serde(default)]
    pub steps: BTreeMap<String, How>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TryEvent")]
pub enum TryEvent {
    /// From the workflow's history, by its identifier there.
    Considered(String),
    /// From `workflows.past`.
    Past(Position),
    Sample(Sample),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EventPosition")]
pub struct Position {
    pub seq: u64,
    /// Which one of those that happened at once, from 0.
    #[serde(default)]
    pub nth: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SampleEvent")]
pub struct Sample {
    /// Such as `branch.moved`, or `schedule` or `request`.
    pub kind: String,
    #[serde(default)]
    pub subject: String,
    /// The workflow's own place if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub data: Value,
}

impl Command for Try {
    fn run(tx: &mut Tx, i: TryIn) -> Result<Run, Fault> {
        let w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Write)?;
        let saved = version(tx, &w.id, w.version.max(1))?;
        let changed = i.text.as_ref().is_some_and(|t| *t != saved.text);
        let d = match &i.text {
            Some(text) if changed => sound(tx, text)?,
            _ => saved.definition,
        };
        for (id, how) in &i.steps {
            let Some(step) = d.step(id) else {
                return Err(Fault::invalid(format!(
                    "This workflow has no step called {id}. Name one that is in its text."
                )));
            };
            match how {
                How::Act => may_act(tx, &w, &d, step, changed)?,
                How::Output(o) if o.to_string().len() > engine::OUTPUT => {
                    return Err(Fault::invalid("A result has at most 64 KB."));
                }
                How::Output(_) | How::Say => {}
                How::ResultOf(run) => {
                    let of_this = tx.get::<Run>(run)?.is_some_and(|r| r.workflow == w.id);
                    if !of_this || result_of(tx, run, id)?.is_none() {
                        let why = format!("That run has no result for {id}. Choose a run in which this step ended.");
                        return Err(Fault::conflict(why));
                    }
                }
            }
        }
        let inputs = definition::inputs(&d, &i.inputs).map_err(Fault::invalid)?;
        let (by, event) = event(tx, &w, i.event)?;
        let place: Scope = serde_json::from_value(event["place"].clone())?;
        tx.require(&place, Level::Read)?;
        let me = tx.actor().clone();
        let cause = Cause {
            by,
            event: event.clone(),
            run: me.run.clone(),
            author: Some(me.author()),
            repeats: None,
            replays: None,
        };
        let mut s =
            Start { inputs, untrusted: event["untrusted"] == true || tx.in_untrusted_run(), ..Start::new(cause) };
        if let Some(given) = i.contents {
            s.contents = Some(given);
        } else if let (None, Some(repo)) = (&s.contents, w.place.0.strip_prefix("repo:")) {
            s.contents = Repositories::newest(tx, repo)?;
        }
        if let Some(c) = &s.contents {
            tx.require(&Scope::repo(&c.repo), Level::Read)?;
        }
        s.parent = me.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
        s.asked_by = me.asked_by.clone();
        let (conditions, would_not) = conditions(tx, &w, &d, by, &event)?;
        s.trial = Some((Trial { by: me.author(), changed, would_not, conditions, steps: i.steps }, d));
        crate::ops::started(tx, &w, w.version, s)
    }
}

/// Has a version, or a text that is not saved, do again what an earlier run did (FAC-23). It is a
/// test in which agents and commands really work, so that there is something to compare. What agents
/// want to change is only rehearsed, and commands that are given secrets are left out.
pub fn again(tx: &mut Tx, w: &Workflow, number: u64, text: Option<&str>, past: &Run, most: u64) -> Result<Run, Fault> {
    let d = match text {
        Some(text) => sound(tx, text)?,
        None => version(tx, &w.id, number)?.definition,
    };
    let acts = |s: &&Step| matches!(s.kind(), Kind::Agent | Kind::Command) && !has_secret(s);
    let steps: BTreeMap<String, How> = d.steps.iter().filter(acts).map(|s| (s.id.clone(), How::Act)).collect();
    for s in d.steps.iter().filter(acts) {
        may_act(tx, w, &d, s, text.is_some())?;
    }
    let me = tx.actor().author();
    let event = past.cause.event.clone();
    let (conditions, would_not) = conditions(tx, w, &d, past.cause.by, &event)?;
    let cause = Cause { by: past.cause.by, event, run: None, author: Some(me.clone()), repeats: None, replays: None };
    let kept = |i: &definition::Input| Some((i.name.clone(), past.inputs.get(&i.name)?.clone()));
    let given = d.inputs.iter().filter_map(kept).collect();
    let inputs = definition::inputs(&d, &given).map_err(Fault::invalid)?;
    let trial = Trial { by: me, changed: text.is_some(), would_not, conditions, steps };
    let start = Start {
        inputs,
        contents: past.contents.clone(),
        asked_by: tx.actor().asked_by.clone(),
        untrusted: past.untrusted || tx.is_untrusted_run(&past.id)?,
        rehearsal: true,
        most: Some(most),
        trial: Some((trial, d)),
        ..Start::new(cause)
    };
    crate::ops::started(tx, w, number, start)
}

/// Has one step of a run done again on other code, with the commands before it. It is a test: nothing
/// starts because of it, it counts for nothing, and all else only says what it would do. Whoever may
/// have the run done again may do this, because the text is the one that ran then.
pub fn on_other_code(tx: &mut Tx, w: &Workflow, past: &Run, step: &str, on: Contents) -> Result<Run, Fault> {
    tx.require(&past.place, Level::Write)?;
    if w.status != Status::On {
        return Err(Fault::conflict("The workflow that ran these tests is not on any more."));
    }
    if past.trial.is_some() || past.within.is_some() {
        return Err(Fault::conflict("These tests ran in a test of a workflow. Run the workflow itself first."));
    }
    let d = version(tx, &w.id, past.version)?.definition;
    let Some(last) = d.steps.iter().position(|s| s.id == step) else {
        return Err(Fault::conflict("The step that ran these tests is not in its workflow any more."));
    };
    if d.steps[last].kind() != Kind::Command || has_secret(&d.steps[last]) {
        return Err(Fault::conflict(
            "The step that ran these tests is given a secret or is no command, so it is not done again on other code.",
        ));
    }
    let acts = |s: &&Step| s.kind() == Kind::Command && !has_secret(s);
    let steps = d.steps[..=last].iter().filter(acts).map(|s| (s.id.clone(), How::Act)).collect();
    let me = tx.actor().author();
    let cause = Cause {
        by: past.cause.by,
        event: past.cause.event.clone(),
        run: None,
        author: Some(me.clone()),
        repeats: None,
        replays: None,
    };
    let trial = Trial { by: me, changed: false, would_not: None, conditions: vec![], steps };
    let start = Start {
        inputs: past.inputs.clone(),
        contents: Some(on),
        asked_by: tx.actor().asked_by.clone(),
        untrusted: past.untrusted || tx.is_untrusted_run(&past.id)? || tx.in_untrusted_run(),
        rehearsal: true,
        called: Some("Tests without the change".into()),
        trial: Some((trial, d)),
        ..Start::new(cause)
    };
    crate::ops::started(tx, w, past.version, start)
}

/// A step that acts can do and reach all that the text says, so it takes what turning it on takes.
fn may_act(tx: &Tx, w: &Workflow, d: &Definition, step: &Step, changed: bool) -> Result<(), Fault> {
    tx.require(&w.place, Level::Manage)?;
    may_grant(tx, &w.place, d)?;
    if changed && w.path.is_some() && !tx.actor().in_person {
        // Only a person accepts what a change in the code could do (CODE-18).
        return Err(Fault::needs_person());
    }
    if has_secret(step) {
        // Trying a text is no way around the person who has to let it use a secret (ACC-13).
        let force = match w.status {
            Status::On | Status::Paused => Some(version(tx, &w.id, w.version)?.definition),
            Status::Draft | Status::Removed => None,
        };
        crate::person::may_use_secrets(tx, &w.place, force.as_ref(), d)?;
    }
    if changed && matches!(step.kind(), Kind::Deploy | Kind::Preview | Kind::Workbench) {
        let why = format!("{} can only act as the saved text says. Save the workflow first.", step.title());
        return Err(Fault::conflict(why));
    }
    Ok(())
}

fn event(tx: &mut Tx, w: &Workflow, given: Option<TryEvent>) -> Result<(StartedBy, Value), Fault> {
    let sample = match given {
        None => {
            let (at, actor) = (tx.now(), tx.actor().member.clone());
            let event = json!({
                "kind": "started", "subject": subject(&w.id), "place": w.place, "data": null, "at": at, "actor": actor,
            });
            return Ok((StartedBy::Hand, event));
        }
        Some(TryEvent::Considered(id)) => {
            let gone = || Fault::not_found("such event in the workflow's history");
            let c = tx.get::<Considered>(&id)?.filter(|c| c.workflow == w.id).ok_or_else(gone)?;
            let by = by(c.event["kind"].as_str().unwrap_or_default());
            return Ok((by, c.event));
        }
        Some(TryEvent::Past(p)) => {
            let (all, _) = tx.events(p.seq.saturating_sub(1), 1)?;
            let nth = usize::try_from(p.nth).unwrap_or(usize::MAX);
            let e =
                all.into_iter().filter(|h| h.seq == p.seq).nth(nth).ok_or_else(|| Fault::not_found("such event"))?;
            return Ok((StartedBy::Event, triggers::with_subject(tx, triggers::past(tx, &e))?));
        }
        Some(TryEvent::Sample(s)) => s,
    };
    let known = ["schedule", "request"].contains(&sample.kind.as_str());
    if !known && !tx.registry().events.contains_key(sample.kind.as_str()) {
        return Err(Fault::invalid(format!("There is no event called {}.", sample.kind)));
    }
    if sample.data.to_string().len() > engine::OUTPUT {
        return Err(Fault::invalid("An event has at most 64 KB."));
    }
    let event = json!({
        "kind": sample.kind, "subject": sample.subject, "place": sample.place.unwrap_or_else(|| w.place.clone()),
        "data": sample.data, "at": tx.now(), "actor": tx.actor().member, "untrusted": tx.in_untrusted_run(),
    });
    Ok((by(&sample.kind), triggers::with_subject(tx, event)?))
}
fn by(kind: &str) -> StartedBy {
    match kind {
        "schedule" => StartedBy::Schedule,
        "request" => StartedBy::Request,
        _ => StartedBy::Event,
    }
}

/// Every condition for starting, and why the workflow would not have started, if so.
fn conditions(
    v: &View,
    w: &Workflow,
    d: &Definition,
    by: StartedBy,
    event: &Value,
) -> Result<(Vec<Condition>, Option<String>), Fault> {
    let heard = match (event["kind"].as_str(), event["place"].as_str()) {
        (Some(kind), Some(place)) => triggers::hearing(v, w, d, kind, &Scope(place.into()))?,
        _ => Vec::new(),
    };
    let listens = |t: &Trigger| match by {
        StartedBy::Hand => t.by_hand,
        StartedBy::Schedule => t.schedule.is_some(),
        StartedBy::Request => t.request.is_some() && t.request.as_deref() == event["data"]["name"].as_str(),
        _ => heard.contains(t),
    };
    let on: Vec<Trigger> = d.on.iter().filter(|t| listens(t)).cloned().collect();
    let about = json!({ "event": event });
    let why = |when: &Option<String>| {
        when.as_ref().and_then(|t| expr::parse(t).map_or_else(Some, |c| expr::why_not(&c, &about)))
    };
    let of = |(at, t): (u64, &Trigger)| Condition {
        trigger: Some(at),
        when: t.when.clone(),
        why_not: if listens(t) { why(&t.when) } else { Some("It is not for this event.".into()) },
    };
    let mut all: Vec<Condition> = (0..).zip(&d.on).map(of).collect();
    if d.when.is_some() {
        all.push(Condition { trigger: None, when: d.when.clone(), why_not: why(&d.when) });
    }
    let not = triggers::why_not(d, &on, event);
    Ok((all, not))
}

operation!(Past: PastIn => PastOut, "workflows.past", "Past events for a test", "What happened lately that a workflow listens for, newest first, to test it with.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowPastIn")]
pub struct PastIn {
    pub workflow: String,
    /// A text that is not saved. The version in force if left out.
    #[serde(default)]
    pub text: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowPastOut")]
pub struct PastOut {
    pub items: Vec<PastEvent>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PastEvent")]
pub struct PastEvent {
    pub position: Position,
    pub event: Value,
}
impl Query for Past {
    fn run(v: &View, i: PastIn) -> Result<PastOut, Fault> {
        // Read in parts from the end, and never more than this.
        const PART: u64 = 500;
        const PARTS: usize = 10;
        const MOST: usize = 30;
        let w = workflow(v, &i.workflow)?;
        let d = match &i.text {
            Some(text) => definition::read(text).map_err(|p| Fault::invalid(p.message))?,
            None => version(v, &w.id, w.version)?.definition,
        };
        let mut items = Vec::new();
        let mut until = v.position()?;
        for _ in 0..PARTS {
            let from = until.saturating_sub(PART);
            let (all, _) = v.events(from, usize::try_from(until - from).unwrap_or(0))?;
            let mut found = Vec::new();
            let mut last = (0, 0);
            for h in all {
                last = if last.0 == h.seq { (h.seq, last.1 + 1) } else { (h.seq, 0) };
                if !triggers::hearing(v, &w, &d, &h.event.kind, &h.event.scope)?.is_empty() {
                    let position = Position { seq: h.seq, nth: last.1 };
                    found.push(PastEvent { position, event: triggers::past(v, &h) });
                }
            }
            items.extend(found.into_iter().rev());
            until = from;
            if until == 0 || items.len() >= MOST {
                break;
            }
        }
        items.truncate(MOST);
        Ok(PastOut { items })
    }
}

operation!(Tests: TestsIn => Page<Run>, "workflows.tests", "Tests of a workflow", "The tests of a workflow, newest first. They are not among its runs.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowTestsIn")]
pub struct TestsIn {
    pub workflow: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for Tests {
    fn run(v: &View, i: TestsIn) -> Result<Page<Run>, Fault> {
        let w = workflow(v, &i.workflow)?;
        v.by("tests", &(&w.id,), i.after.as_deref(), 50)
    }
}

/// Keeps the text of a test that is not saved.
pub(crate) fn keep(tx: &mut Tx, run: &Run, definition: Definition) -> Result<(), Fault> {
    tx.put(&Tried { run: run.id.clone(), place: run.place.clone(), definition })
}
