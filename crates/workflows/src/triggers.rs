//! Matching what happens to workflows, inside the commit it happens in, so that nothing is missed
//! and nothing is matched twice (G10).

use crate::definition::{Definition, Trigger};
use crate::engine::{self, Doing, Start, start, version};
use crate::expr;
use crate::model::*;
use crate::ops::operation;
use crate::trial::is_of_test;
use crate::{in_code, schedule, secrets, vault};
use kernel::access::Member;
use kernel::op::RefusalCode;
use kernel::tx::Happened;
use kernel::{Actor, Command, Event, Fault, Level, Operation, Scope, Tx, View};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

/// Rings when a schedule is due.
pub const SCHEDULE: &str = "workflows.schedule";

/// What areas tell about the subject of an event, for conditions to read as `event.about`.
pub trait About: Send + Sync {
    /// Only parts with set values, and no text that people wrote. None if there is nothing to say.
    fn about(&self, v: &View, subject: &str) -> Result<Option<Value>, Fault>;
}
#[derive(Clone)]
pub struct Subjects(pub Arc<dyn About>);
pub(crate) fn with_subject(v: &View, mut event: Value) -> Result<Value, Fault> {
    if let (Ok(s), Some(subject)) = (v.service::<Subjects>(), event["subject"].as_str())
        && let Some(about) = s.0.about(v, subject)?
    {
        event["about"] = about;
    }
    Ok(event)
}

/// An event as conditions read it.
pub fn seen(tx: &Tx, e: &Event) -> Value {
    read_as(tx, e, tx.actor(), tx.now())
}
/// The same for one of the past.
pub(crate) fn past(v: &View, h: &Happened) -> Value {
    read_as(v, &h.event, &h.actor, h.at)
}
fn read_as(v: &View, e: &Event, who: &Actor, at: u64) -> Value {
    // A workflow for what people do names this, so that it never starts from its own work.
    let is_agent = || v.as_system("what kind of member did it", |v| v.get::<Member>(&who.member)).ok().flatten();
    // Someone who pushes from a workbench does it themselves.
    let at_work = || crate::workbenches::at_work(v, who).is_ok_and(|d| d.is_some());
    let by = match who {
        a if a.run.is_some() && at_work() => "person",
        a if a.run.is_some() => "workflow",
        a if a.route == "system" || a.member.is_empty() => "system",
        _ if is_agent().is_some_and(|m| m.is_agent()) => "agent",
        _ => "person",
    };
    json!({
        "kind": e.kind, "subject": e.subject, "place": e.scope, "data": e.data, "at": at,
        "actor": who.member, "by": by, "untrusted": e.untrusted,
    })
}

/// Something that an outside service said happened. It starts workflows like an event, but is not in
/// the log, which has no text that people wrote.
pub fn arrived(tx: &mut Tx, kind: &str, subject: &str, scope: &kernel::Scope, data: Value) -> Result<(), Fault> {
    let e = Event {
        kind: kind.into(),
        subject: subject.into(),
        scope: scope.clone(),
        data,
        untrusted: true,
        audited: false,
    };
    on_event(tx, &e)
}

/// Every event of the product comes through here once. Faults only when storage or Plumbline itself is
/// broken: whatever is wrong with a workflow becomes a recorded reason.
pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let listening = listening(tx, &e.kind, &e.scope)?;
    let waiting = tx.by::<StepRun>("awaits", &(&e.kind,), None, usize::MAX)?.items;
    // What the branch says that the event is about, if it differs from the default branch.
    let branch = e.data["branch"].as_str().or_else(|| e.data["source_branch"].as_str());
    let (repo, branch) = (e.data["repo"].as_str(), branch);
    let own = match (repo, branch) {
        (Some(r), Some(b)) => in_code::of_branch(tx, r, b)?,
        _ => Vec::new(),
    };
    // What a merge queue tests can define its checks itself, once someone accepted that.
    let agreed = match (repo, e.data["commit"].as_str()) {
        (Some(r), Some(c)) => in_code::agreed(tx, r, c)?,
        _ => Vec::new(),
    };
    if listening.is_empty() && waiting.is_empty() && own.is_empty() && agreed.is_empty() {
        return Ok(());
    }
    if is_of_test(tx, e)? {
        return Ok(());
    }
    let why = "conditions are the workflow owner's, whose access is checked before each";
    let v: &View = tx;
    let event = v.as_system(why, |v| with_subject(v, seen(tx, e)))?;
    // The run that made it happen: its own identity, or the run the event is about.
    let me = tx.actor().run.clone().filter(|_| event["by"] != "person");
    let cause = me.or_else(|| {
        let about_run = e.kind.starts_with("run.") || e.kind.starts_with("step.") || e.kind.starts_with("check.");
        e.data["run"].as_str().filter(|_| about_run).map(str::to_owned)
    });
    let parent = cause.map(|r| tx.get::<Run>(&r)).transpose()?.flatten();
    if parent.as_ref().is_some_and(|p| p.rehearsal) {
        return Ok(());
    }
    for w in listening.into_iter().filter(|w| agreed.iter().all(|(id, _)| *id != w.id)) {
        let d = version(tx, &w.id, w.version)?.definition;
        let on = hearing(tx, &w, &d, &e.kind, &e.scope)?;
        let changed = own.iter().any(|o| o.workflow == w.id && o.widens.is_empty());
        // Where a branch changes a check, both say what they find, and the one that others agreed on
        // is the one that counts (CODE-17). Anything else is done once, as the branch says.
        if !changed || d.steps.iter().any(|s| s.check.is_some()) {
            consider(tx, &w, &d, (w.version, false), &on, StartedBy::Event, e, &event, parent.as_ref())?;
        }
    }
    for (id, number) in &agreed {
        let Some(w) = tx.get::<Workflow>(id)? else { continue };
        let d = version(tx, id, *number)?.definition;
        let on = hearing(tx, &w, &d, &e.kind, &e.scope)?;
        if !on.is_empty() {
            consider(tx, &w, &d, (*number, false), &on, StartedBy::Event, e, &event, parent.as_ref())?;
        }
    }
    for o in own.iter().filter(|o| o.widens.is_empty() && agreed.iter().all(|(id, _)| *id != o.workflow)) {
        let Some(mut w) = tx.get::<Workflow>(&o.workflow)? else { continue };
        let d = version(tx, &w.id, o.version)?.definition;
        let on = hearing(tx, &w, &d, &e.kind, &e.scope)?;
        if on.is_empty() {
            continue;
        }
        if w.status == Status::Draft {
            // Only this branch has it, so whoever brought it there answers for it.
            w.owner.clone_from(&o.by.member);
        }
        consider(tx, &w, &d, (o.version, true), &on, StartedBy::Event, e, &event, parent.as_ref())?;
    }
    for s in waiting {
        awaited(tx, &s, e, &event)?;
    }
    Ok(())
}

/// Starts one run or records one reason (G10), for the triggers `on` that this is an event for.
/// `edited` says that only a branch has this version, and its results are kept apart (CODE-17).
#[allow(clippy::too_many_arguments)]
fn consider(
    tx: &mut Tx,
    w: &Workflow,
    d: &Definition,
    (number, edited): (u64, bool),
    on: &[Trigger],
    by: StartedBy,
    e: &Event,
    event: &Value,
    parent: Option<&Run>,
) -> Result<(), Fault> {
    // First of all, because the reason a condition gives says what was there.
    let (mut outcome, mut event) = (Ok(()), event.clone());
    if !can_see(tx, w, d, by, &event, e)? {
        outcome = Err((Reason::Access, format!("Its owner, or the workflow itself, cannot read {}.", e.scope.0)));
        event["about"].take();
    }
    if let (Ok(()), Some(why)) = (&outcome, why_not(d, on, &event)) {
        outcome = Err((Reason::Condition, why));
    }
    if outcome.is_ok() && w.status == Status::Paused {
        outcome = Err((Reason::Paused, "The workflow was paused.".into()));
        tx.put(&Workflow { missed: w.missed + 1, ..w.clone() })?;
    }
    let outcome = match outcome {
        Ok(()) => {
            let cause = Cause {
                by,
                event: event.clone(),
                author: None,
                run: parent.map(|p| p.id.clone()),
                repeats: None,
                replays: None,
            };
            let s = Start { untrusted: e.untrusted, parent: parent.cloned(), edited, ..Start::new(cause) };
            start(tx, w, number, s)?.map(|r| r.id)
        }
        Err(why) => Err(why),
    };
    if let (Err((Reason::Loop, _)), Some(p)) = (&outcome, parent) {
        let looped = Looped { workflow: w.id.clone(), run: p.id.clone(), owner: w.owner.clone() };
        tx.emit(&w.place, &subject(&w.id), &looped)?;
    }
    let considered = Considered {
        from: parent.map(|p| p.id.clone()),
        id: tx.new_id(),
        workflow: w.id.clone(),
        place: w.place.clone(),
        seq: tx.seq(),
        at: tx.now(),
        event: event.clone(),
        outcome: match outcome {
            Ok(run) => Outcome::Started { run },
            Err((reason, why)) => Outcome::Not { reason, why },
        },
        replayed: None,
    };
    tx.put(&considered)
}

/// Whether something happened inside of a place, as far as whoever listens there is told: everyone who
/// can read the workflow can read where it happened, and its owner too. Nothing says what was left
/// out, because that would tell that it happened.
fn is_inside(v: &View, w: &Workflow, at: &Scope, scope: &Scope) -> Result<bool, Fault> {
    let inside = match (at.0.strip_prefix("team:"), scope.0.strip_prefix("team:")) {
        _ if at == scope => return Ok(true),
        _ if *at == Scope::org() => true,
        (Some(outer), Some(team)) => v.teams_around(team)?.iter().any(|t| t == outer),
        _ => false,
    };
    let all = Actor { audience: Some(w.place.clone()), ..Actor::member(&w.owner, "run") };
    Ok(inside && v.level_for(&all, scope)? >= Level::Read)
}
/// What of a workflow listens for something that happens here.
pub(crate) fn hearing(
    v: &View,
    w: &Workflow,
    d: &Definition,
    kind: &str,
    scope: &Scope,
) -> Result<Vec<Trigger>, Fault> {
    let mut all = Vec::new();
    for t in d.on.iter().filter(|t| t.event.as_deref() == Some(kind)) {
        let at = t.at(&w.place);
        if at == scope || (t.everywhere && is_inside(v, w, at, scope)?) {
            all.push(t.clone());
        }
    }
    Ok(all)
}
/// Every workflow that listens for something that happens here.
pub fn listening(v: &View, kind: &str, scope: &Scope) -> Result<Vec<Workflow>, Fault> {
    let mut all = v.by::<Workflow>("listens", &(kind, &scope.0), None, usize::MAX)?.items;
    for w in v.by::<Workflow>("everywhere", &(kind,), None, usize::MAX)?.items {
        if all.iter().any(|a| a.id == w.id) {
            continue;
        }
        for (k, at) in &w.everywhere {
            if k == kind && is_inside(v, &w, at, scope)? {
                all.push(w.clone());
                break;
            }
        }
    }
    Ok(all)
}
/// The place inside of another one that a run may read because it was started from there.
pub(crate) fn place_heard(
    v: &View,
    w: &Workflow,
    d: &Definition,
    by: StartedBy,
    event: &Value,
) -> Result<Option<Scope>, Fault> {
    let (Some(kind), Some(place)) = (event["kind"].as_str(), event["place"].as_str()) else { return Ok(None) };
    if by != StartedBy::Event || !d.on.iter().any(|t| t.everywhere && t.event.as_deref() == Some(kind)) {
        return Ok(None);
    }
    let place = Scope(place.into());
    let on = hearing(v, w, d, kind, &place)?;
    Ok(on.iter().any(|t| t.everywhere).then_some(place))
}

/// Whether the workflow, with its owner's present access, can read where the event happened.
fn can_see(tx: &Tx, w: &Workflow, d: &Definition, by: StartedBy, event: &Value, e: &Event) -> Result<bool, Fault> {
    let heard = place_heard(tx, w, d, by, event)?;
    let me = crate::authors::reader(tx, w, d, heard.as_ref())?;
    Ok(tx.level_for(&me, &e.scope)? >= Level::Read)
}

/// `None` if one of the triggers and the workflow's own condition hold for the event.
pub fn why_not(d: &Definition, on: &[Trigger], event: &Value) -> Option<String> {
    let about = json!({ "event": event });
    let holds = |when: &Option<String>| match when.as_ref().map(|t| expr::parse(t)) {
        None => None,
        Some(Ok(c)) => expr::why_not(&c, &about),
        Some(Err(why)) => Some(why),
    };
    let mut first = None;
    for t in on {
        match holds(&t.when) {
            None => return holds(&d.when),
            why => first = first.or(why),
        }
    }
    first.or_else(|| Some("It does not listen to this event here.".into()))
}

/// The next time each schedule of a workflow is due after `now`, with the position of its trigger.
pub fn due(d: &Definition, now: u64) -> impl Iterator<Item = (usize, u64)> {
    d.on.iter().enumerate().filter_map(move |(i, t)| {
        let s = schedule::read(t.schedule.as_ref()?, t.zone.as_deref()).ok()?;
        Some((i, s.next(now)?))
    })
}
/// Sets a timer for each schedule. Timers of earlier versions do nothing when they ring.
pub fn arm(tx: &mut Tx, w: &Workflow, d: &Definition) -> Result<(), Fault> {
    for (trigger, at) in due(d, tx.now()) {
        ring_at(tx, w, trigger, at)?;
    }
    Ok(())
}
fn ring_at(tx: &mut Tx, w: &Workflow, trigger: usize, at: u64) -> Result<(), Fault> {
    let what = json!({ "workflow": w.id, "version": w.version, "trigger": trigger, "due": at });
    tx.at(SCHEDULE, &w.place, what, at).map(|_| ())
}
/// A schedule is due. After a time when no server ran, it starts once and not once for each time
/// missed.
pub fn on_due(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["workflow"].as_str().unwrap_or_default().to_owned();
    let Some(w) = tx.get::<Workflow>(&id)? else { return Ok(()) };
    if payload["version"] != w.version || w.status == Status::Removed {
        return Ok(());
    }
    let trigger = payload["trigger"].as_u64().and_then(|t| usize::try_from(t).ok()).unwrap_or(usize::MAX);
    let d = version(tx, &w.id, w.version)?.definition;
    let Some(t) = d.on.get(trigger) else { return Ok(()) };
    if let Some((_, at)) = due(&d, tx.now()).find(|(i, _)| *i == trigger) {
        ring_at(tx, &w, trigger, at)?;
    }
    let e = Event {
        kind: "schedule".into(),
        subject: subject(&w.id),
        scope: w.place.clone(),
        data: json!({ "schedule": t.schedule, "zone": t.zone, "due": payload["due"] }),
        untrusted: false,
        audited: false,
    };
    let event = seen(tx, &e);
    consider(tx, &w, &d, (w.version, false), std::slice::from_ref(t), StartedBy::Schedule, &e, &event, None)
}

/// Goes on with a step that waited for this event.
fn awaited(tx: &mut Tx, s: &StepRun, e: &Event, event: &Value) -> Result<(), Fault> {
    let doing = Doing::load(tx, &s.run)?;
    let Some(i) = doing.find(s.at, s.item) else { return Ok(()) };
    if tx.level_for(&doing.actor(), &e.scope)? < Level::Read {
        return Ok(());
    }
    let mut about = doing.about(Some(i));
    about["cause"] = about["event"].take();
    about["event"] = event.clone();
    let when = doing.step(i)?.wait.as_ref().and_then(|w| w.when.clone());
    let holds = when.is_none_or(|t| expr::parse(&t).is_ok_and(|c| expr::holds(&c, &about)));
    if holds { engine::happened(tx, doing, i, event.clone(), e.untrusted) } else { Ok(()) }
}

operation!(Receive: ReceiveIn => Received, "workflows.receive", "Receive a web request", "For other services: starts the workflow that listens for this request. It is let in by its signature and needs no account.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowReceiveIn")]
pub struct ReceiveIn {
    pub workflow: String,
    /// The name of the request in the workflow.
    pub name: String,
    /// The request's body, exactly as it was signed. At most 64 KB.
    pub body: String,
    /// HMAC-SHA256 of the body with the shared secret, in hexadecimal, with or without `sha256=`.
    pub signature: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowReceived")]
pub struct Received {
    /// Whether a run started, or why not, is for those who can see the workflow.
    pub received: bool,
}
impl Command for Receive {
    fn run(tx: &mut Tx, i: ReceiveIn) -> Result<Received, Fault> {
        tx.as_system("the sender is let in by its signature", |tx| {
            // The same for everything that is wrong, so that nothing can be found out by trying.
            let no = || Fault::refuse(RefusalCode::SignIn, "Nothing listens here, or the signature is wrong.");
            let w = tx.get::<Workflow>(&i.workflow)?.ok_or_else(no)?;
            if !matches!(w.status, Status::On | Status::Paused) {
                return Err(no());
            }
            let d = version(tx, &w.id, w.version)?.definition;
            let t = d.on.iter().find(|t| t.request.as_ref() == Some(&i.name)).ok_or_else(no)?;
            let key = secrets::shared(tx, &w.place, t.signed_with.as_deref().unwrap_or_default())?.ok_or_else(no)?;
            if !vault::signed(&key, i.body.as_bytes(), &i.signature) {
                return Err(no());
            }
            if i.body.len() > engine::OUTPUT {
                return Err(Fault::invalid("A request has at most 64 KB."));
            }
            let body = serde_json::from_str(&i.body).unwrap_or(Value::String(i.body));
            let e = Event {
                kind: "request".into(),
                subject: subject(&w.id),
                scope: w.place.clone(),
                data: json!({ "name": i.name, "body": body }),
                // A signature says who sent it, and not that what it says can be relied on (ACC-14).
                untrusted: true,
                audited: false,
            };
            let event = seen(tx, &e);
            consider(tx, &w, &d, (w.version, false), std::slice::from_ref(t), StartedBy::Request, &e, &event, None)?;
            Ok(Received { received: true })
        })
    }
}
