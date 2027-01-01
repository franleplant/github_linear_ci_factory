//! Work given to an agent directly, by a person or by another agent that wants help (FAC-10).
//!
//! It is a run like any other, of a workflow with one step that Plumbline keeps for the agent. So all
//! that holds for runs holds here too: limits, budgets, the emergency stop, and what it may do.

use crate::definition::{self, millionths};
use crate::ops::Agent;
use crate::talk::Use;
use crate::work::{At, Heard, Session};
use crate::{operation, work};
use kernel::op::RefusalCode;
use kernel::*;
use rules::wish::{self as rule, Origin};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use workflows::definition::{AgentStep, Definition, Input, OverlapName, Step, Trigger};
use workflows::engine::{self, Doing, Start};
use workflows::expr;
use workflows::model::{Cause, Money, Run, RunState, StartedBy, Status, StepRun, StepState, Version, Within, Workflow};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Assign>()
}

/// The longest a task can be, in bytes.
const LONGEST: usize = 50_000;

/// What a helper or a person is still doing for an agent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Awaited {
    /// Such as `run:12`.
    pub id: String,
    pub session: At,
    /// Of the asking agent's own limit, in millionths.
    pub aside: u64,
}
impl Record for Awaited {
    const TABLE: &'static str = "agent_awaits";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        work::sealed()
    }
}

/// How it works on what it is given.
#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    Itself,
    /// A version that is only tried out.
    Rehearses,
    /// It only looks something up, and can change nothing.
    Reads,
}
/// Begins the name of a workflow in which an agent only reads. No kind of place is called that.
fn reading(agent: &str) -> String {
    format!("{agent}-reads-")
}
/// Whether an agent only looks something up in this run, or helps one that does.
pub(crate) fn only_reads(v: &View, run: &str) -> Result<bool, Fault> {
    v.as_system("only whether it can change anything", |v| {
        let mut next = Some(run.to_owned());
        while let Some(r) = next.map(|id| v.get::<Run>(&id)).transpose()?.flatten() {
            let w = v.get::<Workflow>(&r.workflow)?;
            if w.is_some_and(|w| w.of_agent.as_ref().is_some_and(|a| w.id.starts_with(&reading(a)))) {
                return Ok(true);
            }
            next = r.within.as_ref().and(r.cause.run.clone());
        }
        Ok(false)
    })
}

/// The workflow for what is given to this agent at this place, saying what the agent is now.
fn workflow(tx: &mut Tx, m: &Member, a: &Agent, place: &Scope, how: How) -> Result<Workflow, Fault> {
    let at = place.0.replace(':', "-");
    let (id, called) = match how {
        // It has its own, so that it never takes the place of what is in force.
        How::Rehearses => (format!("{}-{at}-version-{}", m.id, a.version), format!("{}, rehearsal", m.name)),
        How::Reads => (reading(&m.id) + &at, m.name.clone()),
        How::Itself => (format!("{}-{at}", m.id), m.name.clone()),
    };
    let step = Step {
        id: "work".into(),
        name: "Work".into(),
        agent: Some(AgentStep { agent: m.id.clone(), task: "{{ inputs.task }}".into(), dollars: None }),
        ..Step::default()
    };
    let mut d = Definition {
        name: called,
        about: "What this agent is asked to do directly.".into(),
        on: vec![Trigger { by_hand: true, ..Trigger::default() }],
        inputs: vec![Input { name: "task".into(), ..Input::default() }],
        steps: vec![step],
        outputs: BTreeMap::from([("report".into(), json!("{{ steps.work.output }}"))]),
        ..Definition::default()
    };
    // People ask for things side by side, and each is its own task.
    d.limits.overlap = OverlapName::Both;
    d.limits.dollars = a.definition.limits.dollars;
    (d.limits.at_once, d.limits.per_hour) = (Some(50), Some(1000));
    let may = &a.definition.may;
    if how == How::Reads {
        d.may.read = [&may.read, &may.write, &may.manage].into_iter().flatten().cloned().collect();
    } else {
        (d.may.read, d.may.write, d.may.manage) = (may.read.clone(), may.write.clone(), may.manage.clone());
        d.may.when_untrusted.clone_from(&may.when_untrusted);
    }
    let uses = a.definition.places().into_keys().filter(|p| p.0.starts_with("connection:"));
    let more: Vec<Scope> = uses.filter(|p| !d.may.read.contains(p)).collect();
    d.may.read.extend(more);
    let old = tx.get::<Workflow>(&id)?;
    if let Some(w) = &old
        && tx.get::<Version>(&(id.clone(), w.version))?.is_some_and(|v| v.definition == d)
    {
        return Ok(w.clone());
    }
    let by = Author { member: m.id.clone(), client: None, run: None };
    let w = Workflow {
        id: id.clone(),
        place: place.clone(),
        // The agent answers for it, so it is limited by who answers for the agent.
        owner: m.id.clone(),
        name: d.name.clone(),
        about: d.about.clone(),
        status: Status::On,
        version: old.as_ref().map_or(1, |w| w.version + 1),
        latest: old.as_ref().map_or(1, |w| w.version + 1),
        path: None,
        of_agent: Some(m.id.clone()),
        listens: Vec::new(),
        everywhere: Vec::new(),
        missed: 0,
        created_at: old.map_or(tx.now(), |w| w.created_at),
        created_by: by.clone(),
        reviewed: false,
        waits: None,
        uses: Vec::new(),
        shared: false,
        repairs: false,
        held: false,
        paused_by: None,
    };
    let text = workflows::definition::write(&d).map_err(|why| Fault::Broken(format!("agents: {why}")))?;
    tx.put(&Version { workflow: id, number: w.version, place: place.clone(), text, definition: d, by, at: tx.now() })?;
    tx.put(&w)?;
    Ok(w)
}

/// What an agent does for itself goes on with what the agent is now, after someone gave it more.
pub(crate) fn as_it_is_now(tx: &mut Tx, run: &str, agent: &str) -> Result<(), Fault> {
    let Some(r) = tx.get::<Run>(&run.to_owned())? else { return Ok(()) };
    let own = tx.get::<Workflow>(&r.workflow)?.is_some_and(|w| w.of_agent.as_deref() == Some(agent));
    let (Some(m), Some(a)) = (tx.get::<Member>(&agent.to_owned())?, tx.get::<Agent>(&agent.to_owned())?) else {
        return Ok(());
    };
    if !own || r.rehearsal {
        return Ok(());
    }
    // Being given more is no reason to change anything while it only looks something up.
    let how = if r.workflow.starts_with(&reading(agent)) { How::Reads } else { How::Itself };
    let w = workflow(tx, &m, &a, &r.place, how)?;
    tx.put(&Run { version: w.version, ..r })
}

/// Something for an agent to do that did not come through [`Assign`], such as being mentioned.
pub struct Task {
    /// The agent's identifier or name.
    pub agent: String,
    /// The team, repository or other place that it works for, where people see the run.
    pub place: Scope,
    /// What to do. This is an instruction, so it is only what the person who asks wrote, or our own words.
    pub text: String,
    /// What else it should know, such as the conversation so far. It is marked as information, and
    /// never counts as an instruction.
    pub information: Vec<String>,
    /// What made this happen, who asked, and whether any of it came from outside.
    pub start: Start,
}
/// Starts an agent on it, or says in words why it cannot work. The caller decided that whoever asked
/// may do this. It can do no more than they could.
pub fn start(tx: &mut Tx, t: Task) -> Result<Result<Run, String>, Fault> {
    start_as(tx, t, How::Itself)
}
/// The same, to look something up. It can read what it may otherwise read or change, and changes nothing.
pub fn start_reading(tx: &mut Tx, t: Task) -> Result<Result<Run, String>, Fault> {
    start_as(tx, t, How::Reads)
}
fn start_as(tx: &mut Tx, t: Task, how: How) -> Result<Result<Run, String>, Fault> {
    let (m, a) = match known(tx, &t.agent)? {
        Ok(found) => found,
        Err(why) => return Ok(Err(why)),
    };
    let text = expr::cut(t.text.trim(), LONGEST);
    let information: Vec<String> = t.information.iter().map(|i| expr::cut(i, LONGEST)).collect();
    let inputs = task(&(text + &work::set_apart(&information)));
    tx.as_system("whoever starts it decided that they may", |tx| {
        give(tx, &m, &a, &t.place, how, Start { inputs, ..t.start })
    })
}
/// Tells an agent more while it works on what [`start`] gave it, and says whether it was in time.
/// The caller decided that whoever writes may.
pub fn tell(tx: &mut Tx, run: &str, by: Author, text: &str, untrusted: bool) -> Result<bool, Fault> {
    let Some(s) = tx.get::<Session>(&(run.to_owned(), 0, 0))? else { return Ok(false) };
    tell_one(tx, s, by, text, untrusted)
}
/// The same for one agent of a run, whatever step it is in.
pub fn tell_one(tx: &mut Tx, mut s: Session, by: Author, text: &str, untrusted: bool) -> Result<bool, Fault> {
    let over = tx.get::<StepRun>(&s.key())?.is_none_or(|s| s.state.is_over());
    if over || s.phase == work::Phase::Ended || s.told.len() >= 50 {
        return Ok(false);
    }
    if untrusted {
        tx.mark_untrusted(&s.run);
    }
    s.told.push(work::Told { by, text: expr::cut(text.trim(), LONGEST) });
    tx.put(&s)?;
    Ok(true)
}
/// Tells every agent that works in a run now, whatever step it is in.
pub fn tell_all(tx: &mut Tx, run: &str, by: &Author, text: &str, untrusted: bool) -> Result<(), Fault> {
    for s in tx.list::<Session>(&(run,), None, usize::MAX)?.items {
        tell_one(tx, s, by.clone(), text, untrusted)?;
    }
    Ok(())
}
/// Plumbline itself tells an agent something about the work it does in a run, which it reads before it finishes.
pub fn news(tx: &mut Tx, run: &str, agent: &str, text: &str) -> Result<(), Fault> {
    for mut s in tx.list::<Session>(&(run,), None, usize::MAX)?.items {
        let over = tx.get::<StepRun>(&s.key())?.is_none_or(|s| s.state.is_over());
        if s.agent != agent || over || s.phase == work::Phase::Ended {
            continue;
        }
        // More than a few that it has not read yet say nothing new.
        if s.news.len() < 50 && !s.news.iter().any(|n| n == text) {
            s.news.push(text.to_owned());
            s.must_read = true;
            tx.put(&s)?;
        }
    }
    Ok(())
}
/// Tells an agent what a person said in every task that it is at, which it reads before it finishes. Whether
/// there was one that can hear it. The caller decided that whoever says it may.
pub fn tell_agent(tx: &mut Tx, agent: &str, by: &Author, text: &str) -> Result<bool, Fault> {
    // The latest first. One that is still at an older task than these has more to do than to listen.
    const LOOK: usize = 50;
    let mut any = false;
    for s in tx.by::<Session>("agent", &(agent,), None, LOOK)?.items {
        if tx.get::<Run>(&s.run)?.is_some_and(|r| !r.rehearsal) {
            any |= tell_one(tx, s, by.clone(), text, false)?;
        }
    }
    Ok(any)
}
/// Every run leads back to someone (G17): a person, another run, or an agent that works from outside
/// and has someone who answers for it.
fn may_begin(v: &View, s: &Start) -> Result<bool, Fault> {
    let (mut person, mut outside) = (false, false);
    for id in s.asked_by.iter().chain(s.cause.author.as_ref().map(|a| &a.member)) {
        let m = v.as_system("only what kind of member it is", |v| v.get::<Member>(id))?;
        person |= m.as_ref().is_some_and(|m| !m.is_agent());
        outside |= m.is_some_and(|m| m.is_agent() && m.sponsor.is_some());
    }
    // What an agent is given directly has a workflow that nobody chose.
    Ok(rule::may_begin(Origin { person, run: s.cause.run.is_some(), workflow: false, outside }))
}
/// Gives an agent a task at a place. The caller decided that this is allowed.
fn give(tx: &mut Tx, m: &Member, a: &Agent, place: &Scope, how: How, s: Start) -> Result<Result<Run, String>, Fault> {
    if !may_begin(tx, &s)? {
        return Ok(Err("Nobody answers for whoever asked for this, so it cannot start.".into()));
    }
    let how = if s.rehearsal { How::Rehearses } else { how };
    let w = workflow(tx, m, a, place, how)?;
    Ok(engine::start(tx, &w, w.version, s)?.map_err(|(_, why)| why))
}
/// Has a version of an agent do a past task again without keeping anything. The caller marks the run.
pub(crate) fn rehearse(
    tx: &mut Tx,
    m: &Member,
    a: &Agent,
    place: &Scope,
    text: &str,
    s: Start,
) -> Result<Result<Run, String>, Fault> {
    give(tx, m, a, place, How::Rehearses, Start { inputs: task(text), ..s })
}
fn task(text: &str) -> BTreeMap<String, Value> {
    BTreeMap::from([("task".to_owned(), Value::from(text))])
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentAssignIn")]
pub struct AssignIn {
    /// Its identifier or its name.
    pub agent: String,
    /// What it should do, in plain words.
    pub task: String,
    /// What the task is about, such as `ticket:k3f9`.
    #[serde(default)]
    pub about: Option<String>,
    /// The team or repository to work for. That of what it is about, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// The most this may cost.
    #[serde(default)]
    pub dollars: Option<f64>,
}
operation!(Assign: AssignIn => Run, "agents.assign", "Assign a task to an agent", "Starts an agent on a task of its own. It can do no more for you than you could, and tells how it went when it is done.");
impl Command for Assign {
    fn run(tx: &mut Tx, i: AssignIn) -> Result<Run, Fault> {
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A run gets help from other agents with the tool called helper, so that everyone sees them together.",
            ));
        }
        if i.task.trim().is_empty() || i.task.len() > LONGEST {
            return Err(Fault::invalid("Say what the agent should do, in up to 50,000 characters."));
        }
        let place = match (i.place, &i.about) {
            (Some(p), _) => p,
            (None, Some(about)) => tx.place_of(about)?.ok_or_else(|| Fault::not_found("what the task is about"))?,
            (None, None) => return Err(Fault::invalid("Say for which team or repository, or what it is about.")),
        };
        tx.require(&place, Level::Write)?;
        let me = tx.actor().clone();
        let event = json!({
            "kind": "assigned", "subject": i.about.unwrap_or_default(), "place": place, "data": {},
            "at": tx.now(), "actor": me.member,
        });
        let cause =
            Cause { by: StartedBy::Hand, event, run: None, author: Some(me.author()), repeats: None, replays: None };
        let start = Start {
            asked_by: Some(me.asked_by.unwrap_or(me.member)),
            most: i.dollars.map(millionths),
            called: i.task.trim().lines().next().map(|l| expr::cut(l, 60)),
            ..Start::new(cause)
        };
        // They can write here, which is what giving out work takes.
        self::start(tx, Task { agent: i.agent, place, text: i.task, information: Vec::new(), start })?
            .map_err(Fault::conflict)
    }
}
/// An agent that can be given work, or why not.
pub(crate) fn known(v: &View, name: &str) -> Result<Result<(Member, Agent), String>, Fault> {
    Ok(match v.as_system("only to find it", |v| work::agent(v, name))? {
        Some((m, a)) if m.active && !v.is_paused(&m)? => Ok((m, a)),
        Some((m, _)) if m.active => Err(crate::added::why_paused(v, &m)?),
        // Its name may say something that whoever asks was not told.
        Some(_) => Err("This agent was removed.".into()),
        None => Err(format!("There is no agent called {name} that Plumbline runs.")),
    })
}

/// What an agent is told about the others it can ask.
pub(crate) fn about(d: &definition::Definition) -> String {
    if d.helpers.is_empty() {
        return String::new();
    }
    format!(
        "\n         - Other agents can do parts of your work, with the tool `helper`: {}. Use them for parts that stand on \
         their own, and do small things yourself.",
        d.helpers.join(", ")
    )
}

pub(crate) struct Helper {
    pub name: String,
    pub id: String,
    pub aside: u64,
}
/// Starts another agent on a part of this one's work: at the same place, for whoever asked for it,
/// from the same budgets, and within what this agent can do (FAC-10).
pub(crate) fn help(tx: &mut Tx, s: &Session, what: &Use) -> Result<Result<Helper, String>, Fault> {
    let i = &what.input;
    let (name, part) = (i["agent"].as_str().unwrap_or_default(), i["task"].as_str().unwrap_or_default());
    let own = s.definition(tx)?.map(|d| d.helpers).unwrap_or_default();
    let (m, a) = match known(tx, name)? {
        Ok(found) => found,
        Err(why) => return Ok(Err(why)),
    };
    if !own.iter().any(|h| *h == m.id || h.trim().eq_ignore_ascii_case(m.name.trim())) {
        return Ok(Err(format!("You cannot ask {} for help. You may ask: {}.", m.name, own.join(", "))));
    }
    if part.trim().is_empty() || part.len() > LONGEST {
        return Ok(
            Err("Give a task of up to 50,000 characters, with everything the other agent needs to know.".into()),
        );
    }
    let Some(me) = work::actor(tx, s)? else { return Ok(Err("You were removed.".into())) };
    let doing = Doing::load(tx, &s.run)?;
    // Those that wait for this, and not those that only made the workflow what it is.
    let mut helps = doing.run.within.as_ref().map(|w| w.helps.clone()).unwrap_or_default();
    helps.push(me.member);
    helps.sort();
    helps.dedup();
    if helps.contains(&m.id) {
        return Ok(Err(format!("{} waits for this already, so it cannot help with it.", m.name)));
    }
    let aside = i["dollars"].as_f64().map_or(s.rest() / 2, millionths);
    if aside == 0 || aside > s.rest() {
        return Ok(Err("You do not have that much left to spend. Give less, or do it yourself.".into()));
    }
    let run = doing.run.clone();
    let cause = Cause {
        by: StartedBy::Workflow,
        event: run.cause.event.clone(),
        author: None,
        run: Some(s.run.clone()),
        repeats: None,
        replays: None,
    };
    let mut draws = run.draws.clone();
    draws.extend(crate::added::budgets(tx, &s.agent)?);
    let start = Start {
        inputs: task(part),
        contents: run.contents.clone(),
        asked_by: run.asked_by.clone(),
        audience: run.audience.clone(),
        untrusted: run.untrusted || tx.is_untrusted_run(&s.run)?,
        within: Some(Within {
            at: s.at,
            item: s.item,
            helps,
            caps: doing.own_caps(me.caps),
            when_untrusted: me.when_untrusted.unwrap_or_default(),
        }),
        under: doing.under(),
        draws,
        most: Some(aside),
        ..Start::new(cause)
    };
    let place = run.place.clone();
    let helper = match give(tx, &m, &a, &place, How::Itself, Start { parent: Some(run), ..start })? {
        Ok(run) => run,
        Err(why) => return Ok(Err(why)),
    };
    // It may allow itself less than it was offered.
    let aside = aside.min(helper.limits.cost());
    let id = format!("run:{}", helper.id);
    tx.put(&Awaited { id: id.clone(), session: s.key(), aside })?;
    Ok(Ok(Helper { name: m.name, id, aside }))
}

/// Rings when something that an agent waits for happened.
pub const HEARD: &str = "agents.heard";

/// A run ended. If it was help for an agent, that is told, in a commit of its own.
pub(crate) fn on_finished(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let run = e.data["run"].as_str().unwrap_or_default();
    if tx.get::<Awaited>(&format!("run:{run}"))?.is_some() {
        tx.at(HEARD, &e.scope, json!({ "run": run }), tx.now())?;
    }
    Ok(())
}
pub(crate) fn on_heard(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let run = payload["run"].as_str().unwrap_or_default().to_owned();
    let id = format!("run:{run}");
    let Some(w) = tx.get::<Awaited>(&id)? else { return Ok(()) };
    tx.remove(&w)?;
    let r = tx.get::<Run>(&run)?.ok_or_else(|| Fault::Broken("agents: no run".into()))?;
    if let Some(parent) = &r.cause.run {
        // What it says may come from anything it read.
        tx.has_read_all(parent, &r.id)?;
        if tx.is_untrusted_run(&r.id)? {
            tx.mark_untrusted(parent);
        }
    }
    let (text, failed) = match r.state {
        RunState::Succeeded => (format!("{} reports: {}", r.name, r.output["report"]), false),
        _ => (format!("{} did not do it. {}", r.name, r.note), true),
    };
    let spent = tx.get::<Money>(&id)?.map_or(0, |m| m.spent);
    work::heard(tx, &w.session, Heard { id, text, failed, aside: w.aside, spent, stop: false })
}

/// Rings when a step ended that perhaps had helpers.
pub const GONE: &str = "agents.gone";

/// A step can also end without its agent, such as when its time is up.
pub(crate) fn on_step(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let run = e.data["run"].as_str().unwrap_or_default().to_owned();
    if (e.data["state"] == "failed" || e.data["state"] == "cancelled") && !helpers(tx, &run)?.is_empty() {
        tx.at(GONE, &e.scope, json!({ "run": run }), tx.now())?;
    }
    Ok(())
}
pub(crate) fn on_gone(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let run = payload["run"].as_str().unwrap_or_default().to_owned();
    let doing = Doing::load(tx, &run)?;
    for (_, w) in helpers(tx, &run)? {
        let over = |s: &&StepRun| {
            (s.at, s.item) == (w.session.1, w.session.2) && matches!(s.state, StepState::Failed | StepState::Cancelled)
        };
        if doing.steps.iter().any(|s| over(&s))
            && let Some(s) = tx.get::<Session>(&w.session)?
        {
            dismiss(tx, &s)?;
        }
    }
    Ok(())
}
/// The runs that help agents of this one, and what waits for each.
fn helpers(v: &View, run: &str) -> Result<Vec<(Run, Awaited)>, Fault> {
    let mut all = Vec::new();
    for r in v.by::<Run>("cause", &(run,), None, usize::MAX)?.items {
        if let Some(w) = v.get::<Awaited>(&format!("run:{}", r.id))? {
            all.push((r, w));
        }
    }
    Ok(all)
}

/// Stops the helpers of an agent that is done.
pub(crate) fn dismiss(tx: &mut Tx, s: &Session) -> Result<(), Fault> {
    if !s.helped {
        return Ok(());
    }
    // Another agent of the same run may have asked for some.
    for (r, w) in helpers(tx, &s.run)?.into_iter().filter(|(_, w)| w.session == s.key()) {
        tx.remove(&w)?;
        engine::stop(tx, &r.id, "The agent that asked for it is done.")?;
    }
    Ok(())
}
