//! What moves runs and steps. Everything here happens inside one commit, as the system, in answer
//! to something a person, a runner, a timer or another area did. The moves themselves are decided
//! by `rules::runs` and the money by `rules::budget`.

use crate::authors::{self, Held};
use crate::definition::{After, Definition, IfUnknown, Kind, OverlapName, Size, Step};
use crate::deploy::{self, PartOf};
use crate::doors::{self, Behind, Door};
use crate::expr;
use crate::hands::{self, Closing};
use crate::in_code::Repositories;
use crate::model::*;
use crate::spending::{Spent, What};
use crate::stands;
use crate::trial::{self, Instead, Trial};
use crate::trouble;
use kernel::access::{ForRun, Subject, Token};
use kernel::log::sha256_hex;
use kernel::{Actor, Author, Event, Fault, Level, Member, Scope, Tx, View};
use rules::budget;
use rules::runs::{self, Admit, RunFacts, RunMove, StepFacts, StepMove};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Rings to look for queued runs of a workflow that can start.
pub const QUEUE: &str = "workflows.queue";
/// Rings when something in a run reaches a time limit.
pub const ALARM: &str = "workflows.alarm";
/// A budget that was used up starts again.
pub const RENEWED: &str = "budgets.renewed";
/// The wish for a step that acts in Plumbline.
pub const ACT: &str = "workflows.act";

/// The wish for a step that calls an outside service.
pub const CALL: &str = "workflows.call";

/// The most text a step's output may have.
pub const OUTPUT: usize = 64 * 1024;
/// The most steps of a run, counting every item of `each`.
const MOST_STEPS: usize = 2000;

fn broken(what: &str) -> Fault {
    Fault::Broken(format!("workflows: {what}"))
}

/// Who a run acts as: the workflow's owner, limited to what the workflow may do and to what
/// whoever asked for it could do (G9, FAC-26). It can read the code it is about, if its owner can,
/// without the workflow having to say so. Whoever made the workflow what it is limits it too (CODE-18).
fn actor_of(w: &Workflow, d: &Definition, run: &Run, held: &Held) -> Actor {
    let mut caps = authors::caps_of(w, d, held.heard.as_ref());
    if let Some(c) = &run.contents {
        let has = caps.places.entry(Scope::repo(&c.repo)).or_insert(Level::Read);
        *has = (*has).max(Level::Read);
    }
    let (mut caps, mut helps) = (vec![caps], Vec::new());
    let mut when_untrusted: BTreeSet<String> = d.may.when_untrusted.iter().cloned().collect();
    if let Some(w) = &run.within {
        caps.extend(w.caps.iter().cloned());
        helps.clone_from(&w.helps);
        when_untrusted = kernel::access::in_both(&when_untrusted, &w.when_untrusted);
    }
    if when_untrusted.contains("code.push") {
        // What Git does first when it pushes. People only know the other name.
        when_untrusted.insert("code.receive".into());
    }
    caps.extend(held.caps.iter().cloned());
    // A workbench acts as whoever opened it, with little of what they may do.
    if let (Some(b), Some(who)) = (&run.behind, &run.asked_by)
        && b.kind == doors::DoorKind::Workbench
    {
        // Its own limit is among those that hold it.
        // An agent does it within everything that limits it in its own run.
        let (mut caps, mut helps) = (held.caps.clone(), held.agents.to_vec());
        if let Some(w) = &run.within {
            caps.extend(w.caps.iter().cloned());
            helps.extend(w.helps.iter().cloned());
        }
        return Actor {
            audience: run.audience.clone(),
            owner: Some(w.owner.clone()),
            helps,
            caps,
            run: Some(run.id.clone()),
            untrusted: run.untrusted,
            when_untrusted: Some(BTreeSet::new()),
            ..Actor::member(who, "run")
        };
    }
    helps.extend(held.agents.iter().filter(|a| !helps.contains(a)).cloned().collect::<Vec<_>>());
    Actor {
        asked_by: run.asked_by.clone(),
        audience: run.audience.clone(),
        helps,
        caps,
        run: Some(run.id.clone()),
        untrusted: run.untrusted,
        when_untrusted: Some(when_untrusted),
        ..Actor::member(run.trial.as_ref().map_or(&w.owner, |t| &t.by.member), "run")
    }
}
pub fn version(v: &View, workflow: &str, number: u64) -> Result<Version, Fault> {
    v.get::<Version>(&(workflow.to_owned(), number))?.ok_or_else(|| broken("a version is missing"))
}

/// Whether agent activity in this place is stopped (FAC-17).
pub fn stopped(v: &View, place: &Scope) -> Result<bool, Fault> {
    Ok(v.get::<Stop>(&place.0)?.is_some() || v.get::<Stop>(&Scope::org().0)?.is_some())
}
/// Why what `owner` owns cannot go on: they are not a member, an agent has no sponsor, or it was
/// paused itself or with an agent that added it.
fn owner_is_missing(v: &View, owner: &str) -> Result<Option<PauseCause>, Fault> {
    let Some(m) = v.get::<Member>(&owner.to_owned())?.filter(|m| m.active) else { return Ok(Some(PauseCause::Owner)) };
    if !v.is_paused(&m)? {
        return Ok(None);
    }
    let held = v.held_by(&m)?.is_some() || !v.holds(&m.id)?.is_empty();
    Ok(Some(if held { PauseCause::Author } else { PauseCause::Owner }))
}
/// Pauses what is under way for whoever is no longer here (ACC-5). It loses their access by itself,
/// but a command on a machine asks for none and would go on. It continues once they answer for it again.
pub fn on_people(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    const PEOPLE: [&str; 6] =
        ["member.removed", "team.left", "team.joined", "team.placed", "team.taken_out", "agent.sponsor_changed"];
    if !PEOPLE.contains(&e.kind.as_str()) {
        return Ok(());
    }
    for r in tx.by::<Run>("open", &(), None, usize::MAX)?.items {
        let Some(w) = tx.get::<Workflow>(&r.workflow)? else { continue };
        let missing = owner_is_missing(tx, &w.owner)?;
        // The new cause comes first, so that the run does not go on in between.
        if let Some(cause) = missing.filter(|_| r.state != RunState::Queued) {
            pause(tx, &r.id, cause, None)?;
        }
        let Some(r) = tx.get::<Run>(&r.id)? else { continue };
        for cause in [PauseCause::Owner, PauseCause::Author].into_iter().filter(|c| missing != Some(*c)) {
            over(tx, &r, cause)?;
        }
    }
    Ok(())
}

/// Sets aside `most` in every budget, or in none and names the one that cannot cover it.
pub fn set_aside(tx: &mut Tx, draws: &[String], most: u64) -> Result<Result<(), String>, Fault> {
    let mut changed = Vec::new();
    for id in draws {
        let Some(m) = tx.get::<Money>(id)? else { continue };
        let mut m = m.at(tx.now());
        if !m.lets(draws) {
            return Ok(Err(id.clone()));
        }
        match m.budget().set_aside(most) {
            Some(b) => m.set(b),
            None => {
                tell(tx, &mut m, true)?;
                return Ok(Err(id.clone()));
            }
        }
        changed.push(m);
    }
    for m in &changed {
        tx.put(m)?;
    }
    Ok(Ok(()))
}
/// Tells those who look after a budget when most of it is spent, and when it is used up (ADM-3).
fn tell(tx: &mut Tx, m: &mut Money, refused: bool) -> Result<(), Fault> {
    let now = budget::used(m.budget(), refused);
    let Some(now) = budget::to_tell(m.told.into(), now) else { return Ok(()) };
    m.told = now.into();
    tx.put(m)?;
    if m.told == Told::Up {
        until_renewed(tx, m)?;
    }
    // Whoever starts a run sees on it how its own budget stands.
    if m.id.starts_with("run:") {
        return Ok(());
    }
    tx.emit(&m.place, &format!("budget:{}", m.id), &BudgetLow { budget: m.id.clone(), used: m.told })
}
/// Takes back what was set aside, less what it came to, which is written down for whoever and
/// whatever it was spent on.
pub fn settle(tx: &mut Tx, draws: &[String], most: u64, cost: u64, on: &Spent) -> Result<(), Fault> {
    if most == 0 {
        return Ok(());
    }
    crate::spending::write_down(tx, on, cost.min(most))?;
    for id in draws {
        if let Some(m) = tx.get::<Money>(id)? {
            let mut m = m.at(tx.now());
            m.set(m.budget().settle(most, cost));
            tx.put(&m)?;
            tell(tx, &mut m, false)?;
        }
    }
    Ok(())
}

/// What each budget that a run draws on still has, at the least. `more` are budgets that only this
/// piece of work draws on, such as an agent's.
pub fn left(v: &View, run: &Run, more: &[String]) -> Result<u64, Fault> {
    left_in(v, &run.draws.iter().chain(more).cloned().collect::<Vec<_>>())
}
/// What a run may cost, and how much of that it still has.
pub fn own_money(v: &View, run: &Run) -> Result<Option<(u64, u64)>, Fault> {
    Ok(v.get::<Money>(&format!("run:{}", run.id))?.map(|m| (m.limit, m.budget().left())))
}
/// The least that any of these budgets still has.
pub fn left_in(v: &View, draws: &[String]) -> Result<u64, Fault> {
    let mut least = u64::MAX;
    for id in draws {
        if let Some(m) = v.get::<Money>(id)? {
            let m = m.at(v.now());
            least = least.min(if m.lets(draws) { m.budget().left() } else { 0 });
        }
    }
    Ok(least)
}
/// Sets money aside for something inside a step, such as one request to a model (G16). Answers
/// with the budgets it came from, or with the one that cannot cover it.
pub fn reserve(tx: &mut Tx, run: &Run, more: &[String], most: u64) -> Result<Result<Vec<String>, String>, Fault> {
    let draws = once(run.draws.iter().chain(more));
    Ok(set_aside(tx, &draws, most)?.map(|()| draws))
}
/// Each budget once, so that nothing counts twice against one.
fn once<'a>(all: impl Iterator<Item = &'a String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for b in all {
        if !found.contains(b) {
            found.push(b.clone());
        }
    }
    found
}
/// Takes back what [`reserve`] set aside, less what it came to, which is added to the step.
pub fn spend(tx: &mut Tx, a: &Attempt, agent: &str, draws: &[String], most: u64, cost: u64) -> Result<(), Fault> {
    if let Some(run) = tx.get::<Run>(&a.run)? {
        let on = Spent { agent: agent.into(), ..Spent::by_run(tx, &run, What::Model)? };
        settle(tx, draws, most, cost, &on)?;
        crate::spending::write_goal(tx, &run, What::Model, cost.min(most))?;
    }
    if let Some(mut s) = tx.get::<StepRun>(&(a.run.clone(), a.at, a.item))?.filter(|_| cost > 0) {
        s.cost += cost.min(most);
        tx.put(&s)?;
    }
    Ok(())
}
/// Stands for the limit of one task of an agent, where a budget is named.
pub const TASK: &str = "step:";
/// The same for how often it may ask its model, and for how long it may work.
pub const REQUESTS: &str = "step:requests";
pub const TIME: &str = "step:time";
/// Its model does not answer. Nobody can give more of that.
pub const MODEL: &str = "step:model";
/// A budget cannot cover what a step has to do next, so its run pauses.
pub fn short_of_money(tx: &mut Tx, a: &Attempt, budget: &str) -> Result<(), Fault> {
    if Doing::load(tx, &a.run)?.live(a).is_some() && pause(tx, &a.run, PauseCause::Budget, None)? {
        let mut doing = Doing::load(tx, &a.run)?;
        doing.is_short_of(tx, budget)?;
        doing.save(tx)?;
    }
    Ok(())
}
/// A run may cost this much more, and at least what an agent in it has `left` of its own limit. If that is
/// what it waited for, it goes on.
pub fn give_more(tx: &mut Tx, run: &Run, more: u64, left: u64) -> Result<(), Fault> {
    if let Some(mut m) = tx.get::<Money>(&format!("run:{}", run.id))? {
        let b = m.budget();
        let b = b.with_limit(b.limit.saturating_add(more));
        m.set(b.with_limit(b.limit.saturating_add(left.saturating_sub(b.left()))));
        m.told = budget::used(m.budget(), false).into();
        tx.put(&m)?;
    }
    over(tx, run, PauseCause::Budget)
}
/// A run may work for this many minutes more. If that is what it waited for, it goes on.
pub fn more_time(tx: &mut Tx, run: &Run, minutes: u64) -> Result<(), Fault> {
    let mut run = tx.get::<Run>(&run.id)?.ok_or_else(|| broken("no run"))?;
    run.limits.minutes = Some((run.limits.millis() / 60_000).saturating_add(minutes));
    tx.put(&run)?;
    if run.stands.is_some() { stands::go_on(tx, &run.id, minutes) } else { over(tx, &run, PauseCause::Budget) }
}
/// Whether this step can wait for a model that does not answer. Nobody waits with it where someone looks at
/// a test, where the workflow goes on without the step, or while it cleans up.
pub fn can_wait(v: &View, a: &Attempt) -> Result<bool, Fault> {
    let doing = Doing::load(v, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(false) };
    let is_test = doing.run.trial.is_some() || doing.run.rehearsal;
    Ok(!is_test && doing.run.state != RunState::Cancelling && !doing.step(i)?.may_fail)
}
/// The note of a run that nobody cancelled, but that was paused until its limit.
pub const PAUSED_TOO_LONG: &str = "It was paused for longer than its limit.";
/// A model does not answer, so its run pauses until that does.
pub fn no_answer(tx: &mut Tx, a: &Attempt) -> Result<(), Fault> {
    pause(tx, &a.run, PauseCause::Model, None).map(drop)
}

/// Everything that decides what a new run is.
pub struct Start {
    pub cause: Cause,
    /// Which piece of work this is, where one workflow does many alike. It follows the name.
    pub called: Option<String>,
    pub inputs: BTreeMap<String, Value>,
    pub contents: Option<Contents>,
    pub asked_by: Option<String>,
    /// Where its result will be read, if it may see only what everyone there may (CHAT-8).
    pub audience: Option<Scope>,
    pub untrusted: bool,
    /// Of a version that only a branch has. See [`crate::in_code`].
    pub edited: bool,
    /// Nothing else starts because of it. Whoever starts it keeps its steps from changing anything.
    pub rehearsal: bool,
    /// It is help for this agent.
    pub within: Option<Within>,
    /// See [`Run::under`].
    pub under: Vec<(String, u64)>,
    /// The run that led to this one.
    pub parent: Option<Run>,
    /// Budgets of the run that started it, and of the agent it helps, which it draws on too (FAC-10).
    pub draws: Vec<String>,
    /// The most it may cost, in millionths, if that is less than its workflow allows.
    pub most: Option<u64>,
    /// Failures of earlier runs that this one has to try again (MQ-5).
    pub cases: Vec<FailedCase>,
    /// The run does only one step, for a deployment.
    pub deploys: Option<PartOf>,
    /// The run does only one step, for as long as people use it.
    pub behind: Option<Behind>,
    /// Only a test, of this text.
    pub trial: Option<(Trial, Definition)>,
}
impl Start {
    pub fn new(cause: Cause) -> Self {
        Start {
            contents: contents(&cause.event),
            cause,
            called: None,
            inputs: BTreeMap::new(),
            asked_by: None,
            audience: None,
            untrusted: false,
            edited: false,
            rehearsal: false,
            within: None,
            under: Vec::new(),
            parent: None,
            draws: Vec::new(),
            most: None,
            cases: Vec::new(),
            deploys: None,
            behind: None,
            trial: None,
        }
    }
}
/// The exact version an event is about, if it names one.
fn contents(event: &Value) -> Option<Contents> {
    let text = |name: &str| event["data"][name].as_str().map(str::to_owned);
    let moved = || text("to").filter(|_| text("branch").or_else(|| text("tag")).is_some());
    // Where a branch or a tag moved to, or the last commit of a pull request.
    let commit = text("commit").or_else(moved).or_else(|| text("head"))?;
    Some(Contents { repo: text("repo")?, commit })
}

/// Whether these contents can be relied on. Without anything that knows about code, nothing can.
fn is_trusted(v: &View, c: &Contents) -> Result<bool, Fault> {
    match v.service::<Repositories>() {
        Ok(r) => r.0.is_trusted(v, &c.repo, &c.commit),
        Err(_) => Ok(false),
    }
}
/// Whose authors limit a run. Someone who tries a workflow does it themselves, with what they may do.
fn made_by(workflow: &str, number: u64, trial: bool) -> impl Iterator<Item = (String, u64)> {
    (!trial).then(|| (workflow.to_owned(), number)).into_iter()
}
/// At the end of what a run is about, when its version is one that only a branch has.
pub const EDITED: &str = "#edited";

/// Who answers for what is started: for the workflow, or for an agent that asked another one from outside.
fn answers_for(v: &View, w: &Workflow, cause: &Cause) -> Result<Option<Subject>, Fault> {
    let asked = cause.author.as_ref().filter(|a| w.of_agent.is_some() && cause.run.is_none() && !a.member.is_empty());
    let who = asked.map_or(&w.owner, |a| &a.member);
    let m = v.as_system("only who answers for it", |v| v.get::<Member>(who))?;
    Ok(m.and_then(|m| if m.is_agent() { m.sponsor } else { Some(Subject::Member(m.id)) }))
}

/// Makes a run and puts it in line, or gives the reason it was not (G10).
pub fn start(tx: &mut Tx, w: &Workflow, number: u64, s: Start) -> Result<Result<Run, (Reason, String)>, Fault> {
    const HOUR: u64 = 3_600_000;
    let d = match &s.trial {
        Some((_, d)) => d.clone(),
        None => version(tx, &w.id, number)?.definition,
    };
    let Some(depth) = runs::next_depth(s.parent.as_ref().map(|r| r.depth)) else {
        let why =
            format!("Workflows started each other {} times in a row, so this looks like a loop.", runs::DEPTH + 1);
        return Ok(Err((Reason::Loop, why)));
    };
    let alone = s.deploys.is_some() || s.behind.is_some();
    let made: Vec<_> = made_by(&w.id, number, s.trial.is_some()).chain(s.under.iter().cloned()).collect();
    let by_agent = || Ok::<_, Fault>(!authors::held(tx, &made, &[], None)?.agents.is_empty());
    let has_agent = !alone && (d.steps.iter().any(|s| s.kind() == Kind::Agent) || by_agent()?);
    if has_agent && stopped(tx, &w.place)? {
        return Ok(Err((
            Reason::Emergency,
            "All agent activity here is stopped. Someone who manages this place can lift the stop.".into(),
        )));
    }
    if let Ok(r) = tx.service::<Repositories>()
        && r.0.is_at_rest(tx, &w.place)?
    {
        return Ok(Err((Reason::Paused, "The repository is archived.".into())));
    }
    // What tells the world about a branch would tell it about the fix.
    let checks = s.cause.by == StartedBy::Event && d.steps.iter().any(|s| s.check.is_some());
    if matches!(s.cause.by, StartedBy::Event | StartedBy::Schedule)
        && let Ok(r) = tx.service::<Repositories>()
        && r.0.is_kept_out(tx, &w.place, &s.cause.event, checks)?
    {
        let why = "This is a private copy for a fix. Only checks run here, and everything else runs in the original.";
        return Ok(Err((Reason::Condition, why.into())));
    }
    let per_hour = usize::try_from(d.limits.per_hour()).unwrap_or(usize::MAX);
    let counts = !alone && s.trial.is_none();
    // The newest are first. If the last that is allowed is too recent, all before it are.
    let last = tx.as_system("how often it ran is only counted", |tx| {
        tx.nth_by::<Run>("workflow", &(&w.id,), per_hour.saturating_sub(1))
    })?;
    if counts && last.is_some_and(|r| tx.now().saturating_sub(r.created_at) < HOUR) {
        return Ok(Err((Reason::TooMany, format!("It already started {per_hour} times in the last hour."))));
    }
    let about = match &d.subject {
        None => s.cause.event["subject"].as_str().unwrap_or_default().to_owned(),
        Some(t) => match expr::fill(&t.as_str().into(), &json!({ "event": s.cause.event, "inputs": s.inputs })) {
            Ok(Value::String(s)) => s,
            Ok(v) => v.to_string(),
            Err(why) => return Ok(Err((Reason::Broken, why))),
        },
    };
    let about = s.deploys.as_ref().map_or(about, |p| format!("deployment:{}", p.deployment));
    let about = s.behind.as_ref().map_or(about, |b| match b.kind {
        doors::DoorKind::Workbench => format!("workbench:{}", b.door),
        _ => format!("preview:{}", b.door),
    });
    if has_agent && let Some(why) = steered(tx, &w.place, &about, None, w.of_agent.as_deref())? {
        return Ok(Err((Reason::Paused, why)));
    }
    // The branch's version and the one in force run side by side, and do not wait for each other.
    let about = if s.edited { format!("{about}{EDITED}") } else { about };
    let id = tx.new_id();
    // A test waits for nothing, and nothing waits for it.
    let about = if s.trial.is_some() { format!("test:{id}") } else { about };
    let untrusted = s.untrusted || !s.contents.as_ref().map_or(Ok(true), |c| is_trusted(tx, c))?;
    let mut cases = s.cases;
    if let (Some(c), Ok(r)) = (&s.contents, tx.service::<Repositories>()) {
        cases.extend(r.0.cases(tx, &w.id, c)?);
        cases.sort();
        cases.dedup();
    }
    let overlap = if alone { runs::Overlap::Wait } else { d.limits.overlap.into() };
    let older = tx.by::<Run>("unfinished", &(&w.id, &about), None, usize::MAX)?.items;
    match runs::admit(overlap, !older.is_empty()) {
        Admit::Queue => {}
        Admit::Refuse => {
            let why = format!("Another run{} has not ended, and this workflow skips those.", on_what(&about));
            return Ok(Err((Reason::Overlap, why)));
        }
        Admit::StopOlderAndQueue => {
            for r in older {
                stop(tx, &r.id, "A newer run took its place.")?;
            }
        }
    }
    let mut draws = vec![format!("run:{id}"), format!("workflow:{}", w.id), w.place.0.clone()];
    if w.place != Scope::org() {
        draws.push(Scope::org().0);
    }
    // What an agent added spends from its budget, and from that of whoever added it (CODE-18).
    for b in authors::budgets(tx, &made)?.into_iter().chain(s.draws) {
        if (b.starts_with("run:") || b.starts_with("agent:")) && !draws.contains(&b) {
            draws.push(b);
        }
    }
    let mut limits = d.limits.clone();
    if let Some(most) = s.most.filter(|m| *m < limits.cost()) {
        #[allow(clippy::cast_precision_loss)]
        let dollars = most as f64 / 1e6;
        limits.dollars = Some(dollars);
    }
    if let Some(b) = &s.behind {
        // The door ends it, in an orderly way, after what its workflow says about doors.
        limits.minutes = Some(doors::load(tx, &b.door)?.lasts());
    }
    let answers = answers_for(tx, w, &s.cause)?;
    let run = Run {
        id: id.clone(),
        workflow: w.id.clone(),
        version: number,
        place: w.place.clone(),
        name: s.called.map_or_else(|| w.name.clone(), |of| format!("{}: {}", w.name, expr::cut(&of, 120))),
        state: RunState::Queued,
        note: String::new(),
        cause: s.cause,
        about,
        ahead: None,
        contents: s.contents,
        inputs: s.inputs,
        output: Value::Null,
        partly: false,
        depth,
        asked_by: s.asked_by,
        answers,
        audience: s.audience,
        within: s.within,
        under: s.under,
        untrusted,
        began_untrusted: untrusted,
        edited: s.edited,
        rehearsal: s.rehearsal,
        cases,
        deploys: s.deploys,
        behind: s.behind,
        trial: s.trial.as_ref().map(|(t, _)| t.clone()),
        started: false,
        pause: None,
        stands: None,
        created_at: tx.now(),
        created_seq: tx.seq(),
        started_at: None,
        ended_at: None,
        worked: 0,
        waited: 0,
        since: None,
        limits: limits.clone(),
        draws,
        cleanup_aside: 0,
        has_agent,
        alarm: None,
    };
    let money = Money {
        id: format!("run:{id}"),
        place: w.place.clone(),
        limit: limits.cost(),
        spent: 0,
        aside: 0,
        period: None,
        since: tx.now(),
        told: Told::Little,
        extra: 0,
        first: vec![],
    };
    tx.put(&money)?;
    tx.put(&run)?;
    if run.trial.as_ref().is_some_and(|t| t.changed) {
        trial::keep(tx, &run, d.clone())?;
    }
    if run.untrusted {
        tx.mark_untrusted(&run.id);
    }
    note_reads(tx, &run)?;
    let door = run.behind.as_ref().map(|b| doors::load(tx, &b.door)).transpose()?;
    for (at, step) in (0..).zip(&d.steps).filter(|(at, _)| run.only().is_none_or(|only| only == *at)) {
        let step = match (&run.deploys, &door) {
            (Some(p), _) => &deploy::step_for(p, step),
            (None, Some(d)) => &doors::step_for(d, step),
            (None, None) => step,
        };
        tx.put(&fresh(&run, at, 0, step, door.as_ref().and_then(|d| d.each.clone())))?;
    }
    is_made(tx, &run, if alone { OverlapName::Wait } else { d.limits.overlap })?;
    // Started a moment later, in a commit of its own, so that whoever caused the event does not
    // wait for it, and nothing in a workflow can make what they did fail (QUAL-4).
    tx.at(QUEUE, &w.place, json!({ "workflow": w.id }), tx.now())?;
    Ok(Ok(run))
}
/// What later steps see of one that ended.
fn seen(s: &StepRun) -> (String, Value) {
    (s.id.clone(), json!({ "state": s.state, "output": s.output, "note": s.note }))
}
/// Notes what a new run was given to read, which decides where it can put its results (FAC-27).
fn note_reads(tx: &mut Tx, run: &Run) -> Result<(), Fault> {
    tx.begin_run(&run.id, &run.workflow)?;
    if let Some(c) = &run.contents {
        tx.has_read(&run.id, &Scope::repo(&c.repo))?;
    }
    if run.cause.by == StartedBy::Event {
        note_event(tx, &run.id, &run.cause.event)?;
    } else if let Some(parent) = &run.cause.run {
        // It was given inputs. What an event says only refers to things.
        tx.has_read_all(&run.id, parent)?;
    }
    match &run.cause.repeats {
        Some(old) => tx.has_read_all(&run.id, old),
        None => Ok(()),
    }
}
fn note_event(tx: &mut Tx, run: &str, event: &Value) -> Result<(), Fault> {
    match event["place"].as_str() {
        Some(place) => tx.has_read(run, &Scope(place.into())),
        None => Ok(()),
    }
}
/// What one of several is called: `node 22, os alpine`.
fn label(each: &Value) -> String {
    let plain = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
    match each {
        Value::Object(m) => m.iter().map(|(k, v)| format!("{k} {}", plain(v))).collect::<Vec<_>>().join(", "),
        v => plain(v),
    }
}
/// ` about ticket:k3f9`, or nothing if all runs of the workflow are about the same.
fn on_what(about: &str) -> String {
    match about.trim_end_matches(EDITED) {
        a if a.is_empty() || a.starts_with("workflow:") => String::new(),
        a => format!(" about {a}"),
    }
}
fn fresh(run: &Run, at: u64, item: u64, step: &Step, each: Option<Value>) -> StepRun {
    StepRun {
        run: run.id.clone(),
        at,
        item,
        place: run.place.clone(),
        id: step.id.clone(),
        name: step.title().to_owned(),
        kind: step.kind(),
        state: StepState::Pending,
        note: String::new(),
        each,
        items: None,
        attempt: 0,
        failures: 0,
        offered: None,
        offered_at: None,
        machines: step.machines.clone().unwrap_or_default(),
        hold: None,
        runner: None,
        started_at: None,
        ended_at: None,
        directly: false,
        reached: Vec::new(),
        until: None,
        output: Value::Null,
        awaits: None,
        child: None,
        decision: None,
        deployment: None,
        door: None,
        size: None,
        also_pays: Vec::new(),
        rest: None,
        stood: None,
        aside: 0,
        cost: 0,
        reused_from: None,
        would: None,
    }
}
fn moved(tx: &mut Tx, run: &Run) -> Result<(), Fault> {
    let (id, workflow, state) = (run.id.clone(), run.workflow.clone(), run.state);
    if state.is_final() {
        tx.emit(&run.place, &run_subject(&run.id), &RunEnded { run: id, workflow, state })
    } else {
        tx.emit(&run.place, &run_subject(&run.id), &RunMoved { run: id, workflow, state, line: None, overlap: None })
    }
}
/// Says of a new run with which others it takes turns. What it is about may be in someone's words, so only a
/// hash of that is told.
fn is_made(tx: &mut Tx, run: &Run, overlap: OverlapName) -> Result<(), Fault> {
    let line = sha256_hex(format!("{}\n{}", run.workflow, run.about).as_bytes())[..16].to_owned();
    let (id, workflow, state) = (run.id.clone(), run.workflow.clone(), run.state);
    let e = RunMoved { run: id, workflow, state, line: Some(line), overlap: Some(overlap) };
    tx.emit(&run.place, &run_subject(&run.id), &e)
}

/// Starts every queued run of a workflow whose turn it is (LIFE-4, WF-10, WF-11).
pub fn start_queued(tx: &mut Tx, workflow: &str) -> Result<(), Fault> {
    let mut after = None;
    loop {
        let page = tx.by::<Run>("queued", &(workflow,), after.as_deref(), 100)?;
        for run in page.items {
            let at_once = run.limits.at_once();
            let most = usize::try_from(at_once).unwrap_or(usize::MAX);
            // Those for deployments come first in line, and need no place of their own.
            if run.only().is_none()
                && run.trial.is_none()
                && tx
                    .as_system("how many run is only counted", |v| {
                        v.nth_by::<Run>("active", &(workflow,), most.saturating_sub(1))
                    })?
                    .is_some()
            {
                return Ok(());
            }
            let first = tx.by::<Run>("unfinished", &(workflow, &run.about), None, 1)?.items.into_iter().next();
            let ahead = first.filter(|f| f.id != run.id);
            let d = trial::definition(tx, &run)?;
            // What a deployment stopped has to end before it does the next thing.
            let overlap = if run.only().is_some() { runs::Overlap::Wait } else { d.limits.overlap.into() };
            if !runs::may_start(overlap, ahead.is_some()) {
                let paused = ahead.as_ref().is_some_and(|a| a.state == RunState::Paused);
                let what = if paused { "is paused" } else { "has not ended" };
                let note = format!("Waiting its turn: an earlier run{} {what}.", on_what(&run.about));
                let Some(ahead) = ahead else { continue };
                if let Some(p) = ahead.pause.as_ref().filter(|p| !p.told) {
                    let owner = tx.get::<Workflow>(&ahead.workflow)?.map(|w| w.owner).unwrap_or_default();
                    let held = HeldUp {
                        workflow: ahead.workflow.clone(),
                        run: ahead.id.clone(),
                        waiting: run.id.clone(),
                        owner,
                    };
                    tx.emit(&ahead.place, &run_subject(&ahead.id), &held)?;
                    tx.put(&Run { pause: Some(Pause { told: true, ..p.clone() }), ..ahead.clone() })?;
                }
                if run.note != note {
                    tx.put(&Run { note, ahead: Some(ahead.id), ..run })?;
                }
                continue;
            }
            let mut doing = Doing::load(tx, &run.id)?;
            doing.run.ahead = None;
            doing.begin(tx)?;
            doing.save(tx)?;
        }
        after = page.next;
        if after.is_none() {
            return Ok(());
        }
    }
}

/// Goes on with a run as far as it can go now.
pub fn advance(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, run)?;
    doing.go(tx)?;
    doing.save(tx)
}

/// Stops a run (WF-15). Cleanup still runs. Answers whether there was anything to stop.
pub fn stop(tx: &mut Tx, run: &str, why: &str) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, run)?;
    let Some(to) = doing.would(tx, RunMove::Stop)? else { return Ok(false) };
    let was_paused = doing.run.state == RunState::Paused;
    doing.set(tx, to)?;
    doing.run.note = why.into();
    if was_paused {
        doing.run.pause = None;
    }
    for i in 0..doing.steps.len() {
        doing.cancel(tx, i)?;
    }
    let children = doing.children();
    if to == RunState::Cancelled {
        doing.finish(tx)?;
    } else {
        doing.go(tx)?;
    }
    // Saved first, so that what these runs do when they end finds this one already stopped.
    doing.save(tx)?;
    for child in children {
        stop(tx, &child, "The run that started it was stopped.")?;
    }
    Ok(true)
}

/// Pauses a run. What was being done stops, and is done again later if that is safe. One that is
/// paused already keeps this cause too. Answers whether that changed anything.
pub fn pause(tx: &mut Tx, run: &str, cause: PauseCause, by: Option<Author>) -> Result<bool, Fault> {
    pause_and(tx, run, cause, by, runs::holds_still(cause.into()))
}
/// `still` says whether the machines of its agents may hold still, with what is on them.
fn pause_and(tx: &mut Tx, run: &str, cause: PauseCause, by: Option<Author>, still: bool) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, run)?;
    if doing.run.state == RunState::Paused {
        let at = tx.now();
        let Some(p) = doing.run.pause.as_mut().filter(|p| !p.has(cause)) else { return Ok(false) };
        // Only an emergency stops a cleanup.
        if p.was_cancelling && cause != PauseCause::Emergency {
            return Ok(false);
        }
        p.also.push(PausedBy { cause, by, at });
        p.changed(at);
        let children = doing.children();
        if cause == PauseCause::Emergency {
            doing.lets_machines_go(tx)?;
        }
        doing.pause_changed(tx)?;
        if cause == PauseCause::Emergency {
            children.iter().try_for_each(|child| stands::over(tx, child))?;
        }
        return Ok(true);
    }
    if !doing.pause_and(tx, cause, by, still)? {
        return Ok(false);
    }
    let children = doing.children();
    let (workflow, place) = (doing.run.workflow.clone(), doing.run.place.clone());
    doing.save(tx)?;
    // Those in line behind it say what they wait for.
    tx.at(QUEUE, &place, json!({ "workflow": workflow }), tx.now())?;
    for child in children {
        pause_and(tx, &child, PauseCause::Parent, None, still)?;
    }
    Ok(true)
}

/// Ends one cause of a pause, if it is over, and continues the run if no other is left.
pub fn over(tx: &mut Tx, run: &Run, cause: PauseCause) -> Result<(), Fault> {
    if run.stands.is_some() && cause == if run.stands_for_model() { PauseCause::Model } else { PauseCause::Budget } {
        return stands::go_on(tx, &run.id, 0);
    }
    if run.pause.as_ref().is_some_and(|p| p.has(cause)) {
        let _ = resume(tx, &run.id, runs::End::Over(cause.into()))?;
    }
    Ok(())
}
/// A run is over, so what waited behind it goes on, once nothing else goes first.
fn goes_first_no_more(tx: &mut Tx, run: &Run) -> Result<(), Fault> {
    for id in &run.draws {
        let Some(mut m) = tx.get::<Money>(id)?.filter(|m| m.first.contains(&run.id)) else { continue };
        m.first.retain(|f| *f != run.id);
        tx.put(&m)?;
        if m.first.is_empty() {
            // Not in between, because this run is still being written down.
            tx.at(RENEWED, &m.place, json!({ "budget": m.id, "free": true }), tx.now())?;
        }
    }
    Ok(())
}
/// A budget was raised, so what waited for it is tried again.
pub fn has_more(tx: &mut Tx, budget: &str) -> Result<(), Fault> {
    tx.as_system("what waited for this budget is tried again", |tx| {
        let m = tx.get::<Money>(&budget.to_owned())?.map(|m| m.at(tx.now()));
        for r in tx.by::<Run>("open", &(), None, usize::MAX)?.items {
            // A run does not say which agents spend from budgets of their own in it.
            // More for all of them does not raise what one task may use.
            if r.is_short().is_some_and(|(s, ..)| s == REQUESTS || s == TIME || s == TASK && r.stands.is_some()) {
                continue;
            }
            if m.as_ref().is_some_and(|m| !m.lets(&r.draws)) {
                if r.is_short().is_some_and(|(s, ..)| s == budget) {
                    // It says from now on that it waits behind others.
                    let mut doing = Doing::load(tx, &r.id)?;
                    doing.is_short_of(tx, budget)?;
                    doing.save(tx)?;
                }
                continue;
            }
            if r.draws.iter().any(|d| d == budget) || r.has_agent && budget.starts_with("agent:") {
                over(tx, &r, PauseCause::Budget)?;
            }
        }
        Ok(())
    })
}
/// Something did not fit in a budget, and is tried again once that starts again.
pub(crate) fn until_renewed(tx: &mut Tx, m: &Money) -> Result<(), Fault> {
    if let Some(period) = m.period {
        tx.at(RENEWED, &m.place, json!({ "budget": m.id, "since": m.since }), m.since.saturating_add(period))?;
    }
    Ok(())
}
pub fn on_renewed(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["budget"].as_str().unwrap_or_default();
    let Some(m) = tx.get::<Money>(&id.to_owned())? else { return Ok(()) };
    // If someone made the period longer meanwhile, there is another of these for when that is over.
    if payload["free"] == true || payload["since"].as_u64().is_none_or(|since| m.at(tx.now()).since > since) {
        has_more(tx, id)?;
    }
    Ok(())
}
/// Whether a person did this themselves or with a program of theirs, and not an agent or a run.
pub(crate) fn is_by_person(v: &View, a: &Author) -> Result<bool, Fault> {
    Ok(a.run.is_none() && authors::member(v, &a.member)?.is_none_or(|m| !m.is_agent()))
}

/// Says why agents cannot work in a place on something, because all agent work for it is paused
/// (FAC-34). For a run that is paused with others, also why it still is. `crates/app` fills it in.
pub struct Pauses(pub WhyPaused);
/// The last is the agent whose own task it is.
type WhyPaused = fn(&View, &Scope, &str, Option<&Run>, Option<&str>) -> Result<Option<String>, Fault>;
fn steered(
    v: &View,
    place: &Scope,
    about: &str,
    run: Option<&Run>,
    agent: Option<&str>,
) -> Result<Option<String>, Fault> {
    v.service::<Pauses>().map(|p| p.0).map_or(Ok(None), |held| held(v, place, about, run, agent))
}
/// Why an agent cannot begin with a step of a run now, because its work there is paused. One that
/// cleans up is let through.
pub fn agent_paused(v: &View, run: &Run, agent: &str) -> Result<Option<String>, Fault> {
    if run.state == RunState::Cancelling {
        return Ok(None);
    }
    steered(v, &run.place, &run.about, None, Some(agent))
}
/// Pauses a run together with all agent work there. Answers whether it did. One that cleans up goes
/// on with that.
pub fn pause_with(tx: &mut Tx, run: &str, steering: &str, by: Author) -> Result<bool, Fault> {
    if tx.get::<Run>(&run.to_owned())?.is_none_or(|r| r.state == RunState::Cancelling) {
        return Ok(false);
    }
    Ok(pause(tx, run, PauseCause::Steered, Some(by))? && passes_to(tx, run, steering)?)
}
/// Says which pause of all agent work holds a run.
pub fn passes_to(tx: &mut Tx, run: &str, steering: &str) -> Result<bool, Fault> {
    let Some(mut r) = tx.get::<Run>(&run.to_owned())? else { return Ok(false) };
    let Some(p) = r.pause.as_mut() else { return Ok(false) };
    p.steering = Some(steering.to_owned());
    tx.put(&r)?;
    Ok(true)
}

/// Ends the causes of a pause that can end this way, and continues the run if none is left (LIFE-4).
/// The answer says why nothing could change.
pub fn resume(tx: &mut Tx, run: &str, how: runs::End) -> Result<Result<(), String>, Fault> {
    let mut doing = Doing::load(tx, run)?;
    let Some(pause) = doing.run.pause.clone().filter(|_| doing.run.state == RunState::Paused) else {
        return Ok(Err("This run is not paused.".into()));
    };
    let mut left = Vec::new();
    for b in pause.all() {
        let by_person = b.by.as_ref().map_or(Ok(true), |a| is_by_person(tx, a))?;
        if !runs::ends(b.cause.into(), by_person, how, doing.holds(tx, b.cause)?) {
            left.push(b);
        }
    }
    let ended = left.len() < pause.all().len();
    // What would pause it again at once keeps it paused.
    for cause in [PauseCause::Emergency, PauseCause::Owner, PauseCause::Author] {
        if !left.iter().any(|b| b.cause == cause) && doing.holds(tx, cause)? {
            left.push(PausedBy { cause, by: None, at: tx.now() });
        }
    }
    if let Some(first) = left.first() {
        if !ended {
            return Ok(Err(first.cause.to_do().into()));
        }
        if first.cause != pause.cause {
            doing.run.note = first.cause.note().into();
        }
        let with_others = pause.all().into_iter().find(|b| b.cause == PauseCause::Steered);
        let mut kept = pause.kept_by(left);
        if let Some((p, s)) = kept.as_mut().zip(with_others).filter(|(p, _)| !p.has(PauseCause::Steered)) {
            // The time that it was paused with others does not count towards the limit of a pause.
            p.until = p.until.saturating_add(tx.now().saturating_sub(s.at));
            p.steering = None;
        }
        if let Some(p) = kept.as_mut() {
            p.changed(tx.now());
        }
        doing.run.pause = kept;
        doing.pause_changed(tx)?;
        return Ok(Ok(()));
    }
    if doing.run.has_agent
        && let agent = tx.get::<Workflow>(&doing.run.workflow)?.and_then(|w| w.of_agent)
        && let Some(why) = steered(tx, &doing.run.place, &doing.run.about, None, agent.as_deref())?
    {
        return Ok(Err(why));
    }
    let Some(to) = doing.would(tx, RunMove::Resume)? else {
        return Ok(Err("This run cannot be continued now. Look at its page for what holds it.".into()));
    };
    doing.run.pause = None;
    doing.run.note = String::new();
    doing.set(tx, to)?;
    if to == RunState::Cancelling {
        doing.go(tx)?;
    }
    let children = doing.children();
    let workflow = doing.run.workflow.clone();
    let place = doing.run.place.clone();
    doing.save(tx)?;
    tx.at(QUEUE, &place, json!({ "workflow": workflow }), tx.now())?;
    for child in children {
        if let Some(child) = tx.get::<Run>(&child)? {
            over(tx, &child, PauseCause::Parent)?;
        }
    }
    Ok(Ok(()))
}

/// Why a step gets no machine.
pub(crate) enum Unoffered {
    /// This budget cannot cover one.
    Short(String),
    /// Nobody provides what it asks for.
    Nobody(String),
}

/// One attempt at a step, as whoever does it knows it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "StepAttempt")]
pub struct Attempt {
    pub run: String,
    pub at: u64,
    pub item: u64,
    pub attempt: u64,
}

/// Takes the result of an attempt. An answer from an earlier attempt, or for a run that was
/// stopped or paused meanwhile, changes nothing (G11).
pub fn finish_step(tx: &mut Tx, a: &Attempt, ok: bool, output: Value, note: &str) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(false) };
    // The machine that an agent worked on keeps its files first, and finishes the step then.
    let step = doing.step(i)?;
    if doing.steps[i].hold.is_some()
        && !(step.keep.is_empty() && step.cache.is_empty())
        && let Some(mut d) = hands::desk(tx, &doing.steps[i])?
    {
        d.closing = Some(Closing { ok, output, note: note.into() });
        tx.put(&d)?;
        return Ok(true);
    }
    doing.end(tx, i, ok, output, note)?;
    doing.go(tx)?;
    doing.save(tx)?;
    Ok(true)
}
/// An agent has nothing to do until people or other agents are done, so its run waits, and its time
/// does not run. With a machine it goes on instead, because what is on that would be lost. Answers
/// whether it waits.
pub fn rest(tx: &mut Tx, a: &Attempt) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.live(a).filter(|i| doing.steps[*i].offered.is_none() && doing.steps[*i].hold.is_none()) else {
        return Ok(false);
    };
    doing.shift(tx, i, StepMove::Wait)?;
    let s = &mut doing.steps[i];
    let left = s.until.take().unwrap_or(tx.now()).saturating_sub(tx.now());
    s.rest = Some(Rest { left, over: false });
    doing.go(tx)?;
    doing.save(tx)?;
    Ok(true)
}
/// What an agent waited for happened. It goes on now, or when its run does. The step says so with
/// the event that also began it.
pub fn rested(tx: &mut Tx, a: &Attempt) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.find(a.at, a.item).filter(|i| doing.steps[*i].attempt == a.attempt) else { return Ok(()) };
    if let Some(r) = doing.steps[i].rest.as_mut() {
        r.over = true;
        doing.go(tx)?;
        doing.save(tx)?;
    }
    Ok(())
}

/// The machine that an agent worked on is done, or gave up.
pub(crate) fn machine_done(
    tx: &mut Tx,
    mut doing: Doing,
    i: usize,
    a: &Attempt,
    ok: bool,
    note: &str,
) -> Result<bool, Fault> {
    match hands::desk(tx, &doing.steps[i])?.and_then(|d| d.closing) {
        Some(c) => {
            let note = if ok || !c.ok { &c.note } else { note };
            doing.end(tx, i, c.ok && ok, c.output, note)?;
            doing.go(tx)?;
        }
        None => hands::gone(tx, &mut doing, i, a, note)?,
    }
    doing.save(tx)?;
    Ok(true)
}

/// A decision that a step asked for was answered, or was not, with the reason.
pub fn decided(tx: &mut Tx, decision: &str, answer: Result<&str, &str>) -> Result<(), Fault> {
    for s in tx.by::<StepRun>("decision", &(decision,), None, usize::MAX)?.items {
        let mut doing = Doing::load(tx, &s.run)?;
        let Some(i) = doing.find(s.at, s.item) else { continue };
        let note = answer.err().unwrap_or_default();
        doing.wake(tx, i, answer.is_ok(), json!({ "answer": answer.ok(), "decision": decision }), note)?;
        doing.go(tx)?;
        doing.save(tx)?;
    }
    Ok(())
}
/// The deployment that a step waits for came to an end.
pub(crate) fn deployed(
    tx: &mut Tx,
    run: &str,
    at: u64,
    deployment: &str,
    ok: bool,
    output: Value,
    note: &str,
) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, run)?;
    let Some(i) = doing.find(at, 0) else { return Ok(()) };
    if doing.steps[i].deployment.as_deref() != Some(deployment) || doing.steps[i].state != StepState::Waiting {
        return Ok(());
    }
    doing.wake(tx, i, ok, output, note)?;
    doing.go(tx)?;
    doing.save(tx)
}
/// Ends the step that waits until a preview can be visited.
pub(crate) fn shown(tx: &mut Tx, d: &Door, ok: bool, note: &str) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, &d.from)?;
    let Some(i) = doing.find(d.at, d.item) else { return Ok(()) };
    if doing.steps[i].door.as_deref() != Some(&d.id) || doing.steps[i].state != StepState::Waiting {
        return Ok(());
    }
    let output = json!({ "preview": d.id });
    doing.wake(tx, i, ok, output, note)?;
    doing.go(tx)?;
    doing.save(tx)
}
/// The question of a step could not be asked, so the step fails.
pub fn cannot_ask(tx: &mut Tx, a: &Attempt, why: &str) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.find(a.at, a.item).filter(|i| doing.steps[*i].attempt == a.attempt) else { return Ok(()) };
    doing.wake(tx, i, false, json!({ "refused": why }), why)?;
    doing.go(tx)?;
    doing.save(tx)
}
/// Remembers which decision a waiting step asked for.
pub fn asked(tx: &mut Tx, a: &Attempt, decision: &str) -> Result<(), Fault> {
    let Some(mut s) = tx.get::<StepRun>(&(a.run.clone(), a.at, a.item))? else { return Ok(()) };
    if s.attempt == a.attempt && s.state == StepState::Waiting {
        s.decision = Some(decision.into());
        tx.put(&s)?;
    }
    Ok(())
}

/// An outside service answered, or certainly was not asked. An answer that comes after the run was
/// stopped or paused still says what happened, so it settles what was unknown.
pub fn call_ended(tx: &mut Tx, a: &Attempt, ok: bool, output: Value, note: &str, untrusted: bool) -> Result<(), Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.find(a.at, a.item).filter(|i| doing.steps[*i].attempt == a.attempt) else { return Ok(()) };
    let output = match serde_json::from_str(&crate::secrets::hidden(tx, &doing, i, &output.to_string())?) {
        Ok(v) => v,
        Err(_) => Value::Null,
    };
    if doing.steps[i].state == StepState::Unknown {
        doing.shift(tx, i, StepMove::Settle { ok })?;
        let s = &mut doing.steps[i];
        (s.output, s.note, s.until) = (output, note.into(), None);
        doing.report(tx, i)?;
    } else if doing.live(a).is_some() {
        doing.end(tx, i, ok, output, note)?;
    } else {
        return Ok(());
    }
    doing.run.untrusted |= untrusted;
    if !doing.run.state.is_final() {
        doing.go(tx)?;
    }
    doing.save(tx)
}
/// It is not known whether a call was made. Answers whether to make it again now, because that is
/// safe.
pub fn call_interrupted(tx: &mut Tx, a: &Attempt, why: &str) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.live(a) else { return Ok(false) };
    if doing.step(i)?.is_repeatable() {
        return Ok(true);
    }
    doing.interrupt(tx, i, why)?;
    doing.go(tx)?;
    doing.save(tx)?;
    Ok(false)
}

/// A person says how a step with an unknown result went (LIFE-5).
pub fn settle_unknown(tx: &mut Tx, run: &str, at: u64, item: u64, ok: bool, by: &str) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, run)?;
    let Some(i) = doing.find(at, item).filter(|i| doing.steps[*i].state == StepState::Unknown) else {
        return Ok(false);
    };
    doing.shift(tx, i, StepMove::Settle { ok })?;
    let s = &mut doing.steps[i];
    s.note = format!("Recorded by hand as {}.", if ok { "done" } else { "not done" });
    s.output = json!({ "recorded_by": by });
    s.until = None;
    doing.report(tx, i)?;
    if !doing.run.state.is_final() {
        doing.go(tx)?;
    }
    doing.save(tx)?;
    Ok(true)
}

/// A run with everything needed to move it.
pub struct Doing {
    pub run: Run,
    pub workflow: Workflow,
    pub d: Definition,
    pub steps: Vec<StepRun>,
    /// For a deployment, what the steps before it gave in the run that asked for it.
    before: Value,
    stored: Vec<StepRun>,
    stored_run: Run,
    /// Runs that help an agent of this one.
    helpers: Vec<String>,
    held: Held,
}
impl Doing {
    pub fn load(tx: &View, run: &str) -> Result<Self, Fault> {
        let run = tx.get::<Run>(&run.to_owned())?;
        Self::read(tx, run.ok_or_else(|| Fault::not_found("such run"))?, true)
    }
    /// `limits` says whether to look up what holds it back because of who made the workflow. That is
    /// long where there are thousands of places.
    fn read(tx: &View, run: Run, limits: bool) -> Result<Self, Fault> {
        let workflow = tx.get::<Workflow>(&run.workflow)?.ok_or_else(|| broken("a workflow is missing"))?;
        let mut d = trial::definition(tx, &run)?;
        let steps = tx.list::<StepRun>(&(&run.id,), None, usize::MAX)?.items;
        let mut before = Value::Null;
        if let Some(p) = &run.deploys {
            // The others belong to the run that asked for the deployment.
            for (at, s) in (0..).zip(&mut d.steps) {
                *s = if at == p.at { deploy::step_for(p, s) } else { Step { cleanup: false, ..s.clone() } };
            }
            d.outputs.clear();
            before = deploy::given(tx, p)?.1;
        }
        if let Some(b) = &run.behind {
            let door = doors::load(tx, &b.door)?;
            for (at, s) in (0..).zip(&mut d.steps) {
                *s = if at == b.at { doors::step_for(&door, s) } else { Step { cleanup: false, ..s.clone() } };
            }
            d.outputs.clear();
            let ended = tx.list::<StepRun>(&(&door.from,), None, usize::MAX)?.items;
            let ended = ended.iter().filter(|s| s.item == 0 && s.ended_at.is_some());
            before = Value::Object(ended.map(seen).collect());
        }
        for s in d.steps.iter_mut().filter(|s| s.deploy.is_some()) {
            // Trying again is for the runs that it starts.
            s.retries = 0;
        }
        if let Some(t) = &run.trial {
            // What was not done fails the same way again.
            for s in d.steps.iter_mut().filter(|s| t.steps.get(&s.id) != Some(&trial::How::Act)) {
                s.retries = 0;
            }
        }
        let led_to = tx.by::<Run>("cause", &(&run.id,), None, usize::MAX)?.items;
        let helpers = led_to
            .into_iter()
            .filter(|r| r.within.is_some() && r.behind.is_none() && !r.state.is_final())
            .map(|r| r.id)
            .collect();
        let held = if limits { Self::limits(tx, &workflow, &d, &run)? } else { Held::nothing() };
        Ok(Doing { held, helpers, stored: steps.clone(), stored_run: run.clone(), run, workflow, d, steps, before })
    }
    fn limits(tx: &View, workflow: &Workflow, d: &Definition, run: &Run) -> Result<Held, Fault> {
        let made: Vec<_> =
            made_by(&run.workflow, run.version, run.trial.is_some()).chain(run.under.iter().cloned()).collect();
        let own: Vec<Scope> =
            run.contents.iter().map(|c| Scope::repo(&c.repo)).chain([workflow.place.clone()]).collect();
        let heard = crate::triggers::place_heard(tx, workflow, d, run.cause.by, &run.cause.event)?;
        let mut held = authors::held(tx, &made, &own, heard.as_ref())?;
        if run.behind.as_ref().is_some_and(|b| b.kind == doors::DoorKind::Workbench) {
            held.caps.push(crate::workbenches::caps(tx, &workflow.place));
        }
        Ok(held)
    }
    /// The same for a run that a machine named, which may not exist.
    pub fn named(tx: &View, a: &Attempt) -> Result<Self, Fault> {
        Self::read_named(tx, a, true)
    }
    /// The same, only to look at the run and its steps. Whatever acts as this one may do nothing.
    /// Hundreds of steps say something each second, so they need this to be quick (QUAL-2).
    pub fn to_look(tx: &View, a: &Attempt) -> Result<Self, Fault> {
        Self::read_named(tx, a, false)
    }
    fn read_named(tx: &View, a: &Attempt, limits: bool) -> Result<Self, Fault> {
        // A machine can name any run, so this is not a defect.
        match tx.get::<Run>(&a.run)? {
            Some(run) => Self::read(tx, run, limits),
            None => Err(Fault::conflict("This step is no longer yours.")),
        }
    }
    pub fn actor(&self) -> Actor {
        actor_of(&self.workflow, &self.d, &self.run, &self.held)
    }
    /// The same without what the workflow says it may do, for what it says in another way, such as
    /// where it deploys.
    pub fn whoever(&self) -> Actor {
        Actor { caps: self.held.caps.clone(), ..self.actor() }
    }
    /// The network addresses that its commands and calls can reach.
    pub fn reach(&self) -> Vec<String> {
        self.held.reach(&self.d.may.reach)
    }
    /// Whose authors also limit what this run starts.
    pub fn under(&self) -> Vec<(String, u64)> {
        let own = made_by(&self.run.workflow, self.run.version, self.run.trial.is_some());
        own.chain(self.run.under.iter().cloned()).collect()
    }
    /// What limits a run that this one starts and that is under it, leaving out what [`Doing::under`]
    /// brings back. What people could do is not kept where the run is shown.
    pub fn own_caps(&self, mut all: Vec<kernel::Caps>) -> Vec<kernel::Caps> {
        all.retain(|c| !self.held.caps.contains(c));
        all
    }
    /// Who an agent's step acts as: the agent, limited by everything that limits the run and by
    /// what the agent itself was given.
    pub fn agent(&self, member: &str, own: kernel::Caps) -> Actor {
        let mut me = self.actor();
        me.caps.push(own);
        Actor { owner: Some(me.member), member: member.into(), ..me }
    }
    pub fn step(&self, i: usize) -> Result<&Step, Fault> {
        let at = usize::try_from(self.steps[i].at).unwrap_or(usize::MAX);
        self.d.steps.get(at).ok_or_else(|| broken("a step is missing from its workflow"))
    }
    pub fn find(&self, at: u64, item: u64) -> Option<usize> {
        self.steps.iter().position(|s| s.at == at && s.item == item)
    }
    /// The step, if this attempt at it still counts.
    pub fn live(&self, a: &Attempt) -> Option<usize> {
        let i = self.find(a.at, a.item)?;
        let s = &self.steps[i];
        (s.attempt == a.attempt && s.state == StepState::Running).then_some(i)
    }

    /// The same, if it may do anything now. While its run is paused, its machine only holds still for it.
    pub fn acts(&self, a: &Attempt) -> Option<usize> {
        self.live(a).filter(|_| !matches!(self.run.state, RunState::Paused | RunState::Queued))
    }

    /// What the values of a step can read. A shared step reads what it is given, and nothing else of
    /// the workflow it is in.
    pub fn about(&self, i: Option<usize>) -> Value {
        let outer = self.around(i);
        let shared = i.and_then(|i| self.step(i).ok()).filter(|s| s.uses.is_some());
        match shared.map(|s| expr::fill(&json!(s.with), &outer)) {
            None => outer,
            // Said by `given` before the step starts.
            Some(Err(_)) => json!({ "inputs": {}, "run": outer["run"] }),
            Some(Ok(inputs)) => json!({ "inputs": inputs, "run": outer["run"] }),
        }
    }
    /// Why what a shared step is given does not fit, if so.
    fn given(&self, step: &Step, outer: &Value) -> Result<(), String> {
        if step.uses.is_none() {
            return Ok(());
        }
        expr::fill(&json!(step.with), outer).map(|_| ())
    }
    /// What conditions, lists, and the values of a step that is not shared can read.
    fn around(&self, i: Option<usize>) -> Value {
        let mut steps = self.before.as_object().cloned().unwrap_or_default();
        steps.extend(self.steps.iter().filter(|s| s.item == 0).map(seen));
        json!({
            "event": self.run.cause.event, "inputs": self.run.inputs, "steps": steps,
            "each": i.and_then(|i| self.steps[i].each.clone()),
            "run": { "id": self.run.id, "workflow": self.run.workflow, "contents": self.run.contents, "attempt": i.map(|i| self.steps[i].attempt) },
        })
    }

    fn emergency(&self, tx: &Tx) -> Result<bool, Fault> {
        Ok(self.run.has_agent && stopped(tx, &self.run.place)?)
    }
    fn would(&self, tx: &Tx, by: RunMove) -> Result<Option<RunState>, Fault> {
        let facts = RunFacts {
            started: self.run.started,
            emergency: self.emergency(tx)?,
            was_cancelling: self.run.pause.as_ref().is_some_and(|p| p.was_cancelling),
        };
        Ok(runs::run(self.run.state.into(), by, facts).map(Into::into))
    }
    fn set(&mut self, tx: &mut Tx, to: RunState) -> Result<(), Fault> {
        let now = tx.now();
        if let Some(since) = self.run.since.take() {
            self.run.worked += now.saturating_sub(since);
        }
        if to == RunState::Running {
            self.run.since = Some(now);
            self.run.started_at.get_or_insert(now);
        }
        self.run.state = to;
        self.run.stands = None;
        // However it ends, there is nobody left to help.
        if to == RunState::Cancelling || to.is_final() {
            for run in std::mem::take(&mut self.helpers) {
                stop(tx, &run, "What it helped with is over.")?;
            }
        }
        Ok(())
    }
    fn move_run(&mut self, tx: &mut Tx, by: RunMove) -> Result<(), Fault> {
        let to = self.would(tx, by)?.ok_or_else(|| broken(&format!("{by:?} from {:?}", self.run.state)))?;
        self.set(tx, to)
    }

    fn facts(&self, i: usize) -> Result<StepFacts, Fault> {
        let d = self.step(i)?;
        Ok(StepFacts {
            repeatable: d.is_repeatable(),
            retry_unknown: d.if_unknown == IfUnknown::Retry,
            retries_left: self.steps[i].failures <= d.retries,
            cleanup: d.cleanup,
        })
    }
    fn could(&self, i: usize, by: StepMove) -> Result<Option<StepState>, Fault> {
        Ok(runs::step(self.steps[i].state.into(), by, self.facts(i)?).map(Into::into))
    }
    fn shift(&mut self, tx: &Tx, i: usize, by: StepMove) -> Result<(), Fault> {
        let to = self.could(i, by)?;
        let to =
            to.ok_or_else(|| broken(&format!("{by:?} from {:?} in step {}", self.steps[i].state, self.steps[i].id)))?;
        let s = &mut self.steps[i];
        s.state = to;
        match to {
            StepState::Running => {
                s.started_at = Some(tx.now());
                s.ended_at = None;
            }
            _ if runs::Step::from(to).has_ended() => s.ended_at = Some(tx.now()),
            _ => {}
        }
        Ok(())
    }

    /// The runs started by steps that are still waiting for them, or were until just now.
    pub(crate) fn children(&self) -> Vec<String> {
        let mut all: Vec<String> = self.steps.iter().filter_map(|s| s.child.clone()).collect();
        all.extend(self.helpers.iter().cloned());
        all
    }
    fn is_group(&self, i: usize) -> Result<bool, Fault> {
        Ok(self.steps[i].item == 0 && self.step(i)?.is_many())
    }
    /// Whether it was skipped and something before it failed, however many others were skipped between.
    fn follows_a_failure(&self, i: usize) -> Result<bool, Fault> {
        let mut look = vec![i];
        let mut seen = BTreeSet::new();
        while let Some(j) = look.pop() {
            let s = &self.steps[j];
            if matches!(s.state, StepState::Failed | StepState::Unknown) && !self.step(j)?.may_fail {
                return Ok(true);
            }
            if s.state == StepState::Skipped && seen.insert(j) {
                let needs = self.d.needs(usize::try_from(s.at).unwrap_or(usize::MAX));
                look.extend(
                    self.steps.iter().enumerate().filter(|(_, s)| s.item == 0 && needs.contains(&s.id)).map(|(k, _)| k),
                );
            }
        }
        Ok(false)
    }
    /// Nothing will move it any more by itself, and a person will not be asked.
    fn is_settled(&self, i: usize) -> bool {
        let s = &self.steps[i];
        match s.state {
            StepState::Failed => s.until.is_none(),
            StepState::Unknown => self.run.state == RunState::Cancelling,
            s => runs::Step::from(s).has_ended(),
        }
    }

    pub(crate) fn size(&self, i: usize) -> Result<Size, Fault> {
        Ok(self.steps[i].size.unwrap_or(self.step(i)?.size))
    }
    pub(crate) fn wait_for(&mut self, i: usize, kind: String, note: &str) {
        (self.steps[i].machines, self.steps[i].note) = (kind, note.into());
    }
    /// Nobody can take the step any more, so it ends instead of waiting for ever.
    pub(crate) fn refuse_offer(&mut self, tx: &mut Tx, i: usize, why: &str) -> Result<(), Fault> {
        self.withdraw(tx, i)?;
        self.undoable(tx, i, why)
    }
    /// Trying again would not help, so it does not.
    fn undoable(&mut self, tx: &mut Tx, i: usize, why: &str) -> Result<(), Fault> {
        self.launch(tx, i)?;
        self.steps[i].failures = self.step(i)?.retries;
        self.end(tx, i, false, Value::Null, why)
    }
    /// Offers a step that runs already to runners, because its agent wants a machine.
    pub(crate) fn offer_running(
        &mut self,
        tx: &mut Tx,
        i: usize,
        least: Size,
        budgets: Vec<String>,
    ) -> Result<Result<(), Unoffered>, Fault> {
        if self.steps[i].offered.is_some() {
            return Ok(Ok(()));
        }
        let size = self.step(i)?.size.max(least);
        let (kind, note) = match crate::kinds::wanted(tx, self, self.step(i)?, size)? {
            Ok(found) => found,
            Err(why) => return Ok(Err(Unoffered::Nobody(why))),
        };
        let left = self.steps[i].until.unwrap_or(u64::MAX).saturating_sub(tx.now()).min(self.step(i)?.millis());
        let most = budget::cost(left, size.per_minute());
        self.steps[i].also_pays = budgets;
        if let Err(short) = set_aside(tx, &self.payers(i), most)? {
            return Ok(Err(Unoffered::Short(short)));
        }
        let s = &mut self.steps[i];
        (s.aside, s.size, s.offered) = (most, Some(size), Some(tx.seq()));
        self.wait_for(i, kind, note);
        Ok(Ok(()))
    }
    /// Pays for the machine of a step that goes on without it.
    pub(crate) fn leave_machine(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        self.pay(tx, i)?;
        let s = &mut self.steps[i];
        (s.hold, s.offered) = (None, None);
        s.note = String::new();
        Ok(())
    }

    /// The budgets that a step's machine is paid from.
    pub(crate) fn payers(&self, i: usize) -> Vec<String> {
        once(self.run.draws.iter().chain(&self.steps[i].also_pays))
    }
    /// Takes back what was set aside for the attempt, less what it cost.
    fn pay(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        self.moves_again(tx, i)?;
        if self.steps[i].hold.is_some() {
            doors::machine_left(tx, &self.steps[i])?;
        }
        let most = std::mem::take(&mut self.steps[i].aside);
        let s = &self.steps[i];
        let cost = match &s.hold {
            Some(h) if s.state == StepState::Running => {
                budget::cost(tx.now().saturating_sub(h.since), self.size(i)?.per_minute()).min(most)
            }
            _ => 0,
        };
        self.steps[i].cost += cost;
        // The machine of an agent is paid from the agent's budget too.
        let mut agent = self.steps[i].also_pays.first().and_then(|b| b.strip_prefix("agent:")).unwrap_or_default();
        // So is one that it opened to work in.
        if self.run.behind.is_some() && self.run.within.is_some() {
            agent = self.run.asked_by.as_deref().unwrap_or_default();
        }
        let on = Spent { agent: agent.into(), ..Spent::by_run(tx, &self.run, What::Machine)? };
        settle(tx, &self.payers(i), most, cost, &on)?;
        crate::spending::write_goal(tx, &self.run, What::Machine, cost.min(most))
    }

    pub fn end(&mut self, tx: &mut Tx, i: usize, ok: bool, output: Value, note: &str) -> Result<(), Fault> {
        self.pay(tx, i)?;
        self.shift(tx, i, StepMove::End { ok })?;
        let group = self.is_group(i)?;
        let step = self.step(i)?.clone();
        let stopping = self.run.state == RunState::Cancelling && !step.cleanup;
        let s = &mut self.steps[i];
        (s.hold, s.until, s.awaits, s.offered, s.rest) = (None, None, None, None, None);
        s.note = expr::cut(note, 2000);
        s.output = if output.to_string().len() <= OUTPUT { output } else { Value::Null };
        if !ok {
            s.failures += 1;
            if s.failures <= step.retries && !stopping && !group {
                s.until = Some(tx.now().saturating_add(step.retry_delay(s.failures)));
            }
        }
        self.report(tx, i)
    }
    /// Ends a step that was waiting.
    fn wake(&mut self, tx: &mut Tx, i: usize, ok: bool, output: Value, note: &str) -> Result<(), Fault> {
        if self.could(i, StepMove::Wake)?.is_some() {
            self.shift(tx, i, StepMove::Wake)?;
            self.end(tx, i, ok, output, note)?;
        }
        Ok(())
    }
    /// Whoever was doing it is gone, or has to stop.
    pub(crate) fn interrupt(&mut self, tx: &mut Tx, i: usize, note: &str) -> Result<(), Fault> {
        self.pay(tx, i)?;
        self.shift(tx, i, StepMove::Interrupt)?;
        let step = self.step(i)?.clone();
        let s = &mut self.steps[i];
        (s.hold, s.until, s.offered) = (None, None, None);
        s.note = note.into();
        if s.state == StepState::Unknown {
            s.failures += 1;
            s.note = format!("{note} Nobody knows whether it was done.");
            if step.if_unknown == IfUnknown::Retry && s.failures <= step.retries {
                s.until = Some(tx.now().saturating_add(step.retry_delay(s.failures)));
            }
        }
        Ok(())
    }
    fn cancel(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        if self.step(i)?.cleanup {
            // Under an emergency stop nothing is cleaned up, and the run says what was not.
            if self.run.state == RunState::Cancelled && self.could(i, StepMove::Skip)?.is_some() {
                self.pay(tx, i)?;
                self.shift(tx, i, StepMove::Skip)?;
                self.steps[i].note = "Not cleaned up, because the run was cancelled during an emergency stop.".into();
            }
            return Ok(());
        }
        let certain = self.is_group(i)? || self.step(i)?.is_repeatable();
        if self.steps[i].state == StepState::Running && !certain {
            self.interrupt(tx, i, "The run was stopped during this call.")?;
        } else if self.could(i, StepMove::Cancel)?.is_some() {
            self.pay(tx, i)?;
            self.shift(tx, i, StepMove::Cancel)?;
            self.report(tx, i)?;
        }
        let s = &mut self.steps[i];
        (s.hold, s.until, s.offered, s.awaits, s.rest) = (None, None, None, None, None);
        Ok(())
    }

    /// Records the result of a step that is a check.
    fn report(&self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        if self.run.trial.is_some() {
            return Ok(());
        }
        let s = &self.steps[i];
        let (Some(name), Some(contents), 0) = (&self.step(i)?.check, &self.run.contents, s.item) else {
            return Ok(());
        };
        // Or whoever manages one repository could say that the checks of another passed.
        if self.run.place.0.strip_prefix("repo:").is_some_and(|own| own != contents.repo) {
            return Ok(());
        }
        // Shown next to the result of the version in force, and never in its place (CODE-17).
        let name = &if self.run.edited { format!("{name}{}", rules::branch::AS_CHANGED) } else { name.clone() };
        let key = (contents.repo.clone(), contents.commit.clone(), name.clone());
        let mut c = tx.get::<Check>(&key)?.unwrap_or_else(|| Check {
            contents: contents.clone(),
            name: name.clone(),
            state: CheckState::None,
            results: Vec::new(),
            workflow: None,
            run: None,
            reported_by: None,
            link: None,
        });
        // A run that has been overtaken by a newer one for the same contents adds its result but
        // does not decide the state.
        let mine = c.run.as_ref() == Some(&self.run.id);
        let starting = !runs::Step::from(s.state).has_ended() && s.state != StepState::Unknown;
        if starting || c.run.is_none() {
            c.run = Some(self.run.id.clone());
            c.workflow = Some((self.run.workflow.clone(), self.run.version));
        }
        let passed = match s.state {
            StepState::Succeeded => Some(true),
            StepState::Failed => Some(false),
            _ => None,
        };
        if starting || mine || c.run.as_ref() == Some(&self.run.id) {
            c.state = match passed {
                Some(true) => CheckState::Passed,
                // Another attempt follows.
                Some(false) if s.until.is_some() => CheckState::Running,
                Some(false) => CheckState::Failed,
                None if starting => CheckState::Running,
                None => CheckState::None,
            };
        }
        if let Some(passed) = passed {
            c.results.push(CheckResult { run: Some(self.run.id.clone()), attempt: s.attempt, passed, at: tx.now() });
        }
        tx.put(&c)?;
        if let Some(passed) = passed {
            let e = CheckEnded { repo: key.0, commit: key.1, name: key.2, passed, run: Some(self.run.id.clone()) };
            tx.emit(&Scope::repo(&contents.repo), &format!("check:{}/{}/{name}", contents.repo, contents.commit), &e)?;
        }
        Ok(())
    }

    /// Queued to running.
    fn begin(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        if self.would(tx, RunMove::Start)?.is_none() {
            return Ok(());
        }
        if let Some(cause) = owner_is_missing(tx, &self.workflow.owner)? {
            self.pause(tx, cause, None)?;
            return Ok(());
        }
        if self.holds(tx, PauseCause::Author)? {
            self.pause(tx, PauseCause::Author, None)?;
            return Ok(());
        }
        // Cleanup is paid for before anything can need it (G16).
        if !self.run.started && self.run.cleanup_aside == 0 {
            let most = self.d.cleanup_cost();
            if let Err(short) = set_aside(tx, &self.run.draws, most)? {
                self.pause(tx, PauseCause::Budget, None)?;
                self.is_short_of(tx, &short)?;
                self.run.note = format!("{} cannot cover the cost of cleaning up after this run.", budget_name(&short));
                return Ok(());
            }
            self.run.cleanup_aside = most;
        }
        self.run.note = String::new();
        self.move_run(tx, RunMove::Start)?;
        // What held still on its machine goes on there.
        self.stands_no_more(tx, 0)?;
        self.go(tx)
    }

    /// Whether what a cause of a pause is about is so now.
    fn holds(&self, tx: &Tx, cause: PauseCause) -> Result<bool, Fault> {
        Ok(match cause {
            // Whether a budget can cover the next step, or a model answers, shows when that is tried.
            PauseCause::Person | PauseCause::Budget | PauseCause::Model => false,
            PauseCause::Emergency => self.emergency(tx)?,
            PauseCause::Owner => owner_is_missing(tx, &self.workflow.owner)? == Some(PauseCause::Owner),
            PauseCause::Parent => match &self.run.cause.run {
                Some(r) => tx.get::<Run>(r)?.is_some_and(|r| r.state == RunState::Paused),
                None => false,
            },
            PauseCause::Author => {
                if owner_is_missing(tx, &self.workflow.owner)? == Some(PauseCause::Author) {
                    return Ok(true);
                }
                for (workflow, number) in self.under() {
                    if authors::away(tx, &workflow, number)?.is_some() {
                        return Ok(true);
                    }
                }
                false
            }
            PauseCause::Steered => steered(tx, &self.run.place, &self.run.about, Some(&self.run), None)?.is_some(),
        })
    }
    /// It stays paused, for other causes than before.
    fn pause_changed(self, tx: &mut Tx) -> Result<(), Fault> {
        let (run, workflow, place) = (self.run.id.clone(), self.run.workflow.clone(), self.run.place.clone());
        self.save(tx)?;
        tx.emit(&place, &run_subject(&run), &PauseChanged { run: run.clone(), workflow })
    }
    /// Says which budget keeps it paused.
    pub(crate) fn is_short_of(&mut self, v: &View, budget: &str) -> Result<(), Fault> {
        let waits_behind = v.get::<Money>(&budget.to_owned())?.is_some_and(|m| !m.at(v.now()).lets(&self.run.draws));
        self.run.note = match budget {
            REQUESTS => "Paused, because it asked its model as often as one task may.".into(),
            TIME => "Paused, because it worked for as long as one task may.".into(),
            _ if waits_behind => format!("Paused, because {} goes to other work first.", budget_name(budget)),
            _ => format!("Paused, because {} cannot cover the next step.", budget_name(budget)),
        };
        if let Some(p) = &mut self.run.pause {
            p.short = Some(budget.to_owned());
        }
        Ok(())
    }
    pub(crate) fn pause(&mut self, tx: &mut Tx, cause: PauseCause, by: Option<Author>) -> Result<bool, Fault> {
        self.pause_and(tx, cause, by, runs::holds_still(cause.into()))
    }
    fn pause_and(&mut self, tx: &mut Tx, cause: PauseCause, by: Option<Author>, still: bool) -> Result<bool, Fault> {
        let Some(to) = self.would(tx, RunMove::Pause)? else { return Ok(false) };
        let was_cancelling = self.run.state == RunState::Cancelling;
        self.set(tx, to)?;
        let now = tx.now();
        let mut pause = Pause {
            cause,
            by,
            at: now,
            also: Vec::new(),
            until: now.saturating_add(self.run.limits.paused()),
            was_cancelling,
            steering: None,
            told: false,
            short: None,
            still_since: None,
            machine_until: None,
        };
        pause.changed(now);
        self.run.pause = Some(pause);
        self.run.note = cause.note().into();
        let mut until = None;
        for i in 0..self.steps.len() {
            if self.steps[i].state == StepState::Running && !self.is_group(i)? {
                if still && !was_cancelling && self.holds_still(tx, i)? {
                    until = until.max(self.steps[i].stood.map(|s| s.since.saturating_add(stands::KEPT)));
                    continue;
                }
                if self.steps[i].kind == Kind::Agent && self.steps[i].hold.is_some() {
                    until = until.max(Some(now));
                }
                self.interrupt(tx, i, "The run was paused.")?;
            } else if self.steps[i].offered.is_some() {
                self.withdraw(tx, i)?;
            }
        }
        if let Some(p) = &mut self.run.pause {
            p.machine_until = until;
        }
        Ok(true)
    }
    /// Takes back an offer to runners that nobody took up.
    fn withdraw(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        self.steps[i].offered = None;
        if self.step(i)?.cleanup {
            self.run.cleanup_aside += std::mem::take(&mut self.steps[i].aside);
            return Ok(());
        }
        self.pay(tx, i)
    }

    /// The end of the run's time, if it is running.
    fn deadline(&self) -> Option<u64> {
        let left = self.run.limits.millis().saturating_sub(self.run.worked);
        self.run.since.map(|s| s.saturating_add(left))
    }
    fn work_is_settled(&self) -> Result<bool, Fault> {
        for i in 0..self.steps.len() {
            if !self.step(i)?.cleanup && !self.is_settled(i) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Not a rehearsal or a test, which nobody waits for, nor help, which whoever asked for it decides about.
    fn is_an_agents_task(&self) -> bool {
        let r = &self.run;
        self.workflow.of_agent.is_some() && r.within.is_none() && r.trial.is_none() && !r.rehearsal
    }
    fn is_steered(&self) -> bool {
        self.run.pause.as_ref().is_some_and(|p| p.has(PauseCause::Steered))
    }
    /// Does everything that can be done now, until nothing changes.
    pub fn go(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        if self.run.state == RunState::Paused {
            let over = self.run.pause.as_ref().is_some_and(|p| p.until <= tx.now());
            // One that is paused with others waits for as long as they do, and one that waits for nothing but a
            // model until that answers.
            let waits = self.is_steered() || self.run.pause.as_ref().is_some_and(|p| p.is_only(PauseCause::Model));
            if over && !waits && !self.emergency(tx)? {
                return self.pause_is_over(tx);
            }
            return self.held_long_enough(tx);
        }
        if !matches!(self.run.state, RunState::Running | RunState::Waiting | RunState::Cancelling) {
            return Ok(());
        }
        if self.stood_too_long(tx)? {
            return Ok(());
        }
        if self.run.state != RunState::Cancelling && self.deadline().is_some_and(|d| d <= tx.now()) {
            // What an agent was asked to do is not lost for that. Whoever answers for it says if it is worth more.
            let waits = self.is_an_agents_task() && !self.work_is_settled()?;
            let stands = match self.program(tx)?.filter(|_| waits) {
                Some(i) => self.stand(tx, i, TIME)?,
                None => false,
            };
            if !stands {
                if waits && self.pause(tx, PauseCause::Budget, None)? {
                    self.is_short_of(tx, TIME)?;
                    return Ok(());
                }
                self.time_is_up(tx)?;
            }
        }
        let mut short = None;
        loop {
            let mut changed = false;
            let mut i = 0;
            // Steps with `each` add to the list while it is read.
            while i < self.steps.len() {
                changed |= self.one(tx, i, &mut short)?;
                i += 1;
            }
            if !changed {
                break;
            }
        }
        let settled = (0..self.steps.len()).all(|i| self.is_settled(i));
        if self.run.state == RunState::Cancelling {
            if settled {
                self.move_run(tx, RunMove::CleanedUp)?;
                self.finish(tx)?;
            }
            return Ok(());
        }
        let busy = self.is_busy()?;
        if settled {
            if self.run.state == RunState::Waiting {
                self.move_run(tx, RunMove::Wake)?;
            }
            let mut failed = Vec::new();
            for i in 0..self.steps.len() {
                if self.steps[i].item == 0 && self.steps[i].state == StepState::Failed && !self.step(i)?.may_fail {
                    failed.push(self.steps[i].name.clone());
                }
            }
            if failed.is_empty() {
                match expr::fill(&json!(self.d.outputs), &self.about(None)) {
                    Ok(v) => self.run.output = v,
                    Err(why) => failed.push(why),
                }
                self.run.note = String::new();
                self.run.partly = self.steps.iter().any(|s| {
                    s.kind == Kind::Agent
                        && s.items.is_none()
                        && (s.state == StepState::Failed || s.output["outcome"] == "partly")
                });
            }
            if !failed.is_empty() {
                self.run.note = format!("Failed: {}.", failed.join(", "));
            }
            self.move_run(tx, RunMove::End { ok: failed.is_empty() })?;
            return self.finish(tx);
        }
        match short {
            Some(budget) if !busy => {
                self.pause(tx, PauseCause::Budget, None)?;
                self.is_short_of(tx, &budget)?;
            }
            _ if busy && self.run.state == RunState::Waiting => self.move_run(tx, RunMove::Wake)?,
            _ if !busy && self.run.state == RunState::Running => self.move_run(tx, RunMove::Wait)?,
            _ => {}
        }
        if self.run.state != RunState::Paused {
            let unknown = self.steps.iter().any(|s| s.state == StepState::Unknown && s.until.is_none());
            self.run.note = match self.run.state {
                RunState::Waiting if unknown => "Someone has to say how a step went.".into(),
                RunState::Waiting => self
                    .steps
                    .iter()
                    .find(|s| s.state == StepState::Waiting)
                    .map(|s| format!("Waiting in {}.", s.name))
                    .unwrap_or_default(),
                _ => String::new(),
            };
        }
        Ok(())
    }
    /// Whether anything is being done, or offered to be done.
    fn is_busy(&self) -> Result<bool, Fault> {
        for (i, s) in self.steps.iter().enumerate() {
            if s.offered.is_some() && s.state == StepState::Pending
                || s.state == StepState::Running && !self.is_group(i)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
    fn pause_is_over(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.move_run(tx, RunMove::Stop)?;
        self.run.pause = None;
        self.run.note = PAUSED_TOO_LONG.into();
        for i in 0..self.steps.len() {
            self.cancel(tx, i)?;
        }
        if self.run.state == RunState::Cancelled { self.finish(tx) } else { self.go(tx) }
    }
    fn time_is_up(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        const WHY: &str = "The run reached its time limit.";
        for i in 0..self.steps.len() {
            if self.step(i)?.cleanup {
                continue;
            }
            self.steps[i].until = None;
            match self.steps[i].state {
                StepState::Pending => {
                    if self.steps[i].offered.is_some() {
                        self.withdraw(tx, i)?;
                    }
                    self.skip(tx, i, WHY)?;
                }
                StepState::Waiting => self.wake(tx, i, false, Value::Null, WHY)?,
                StepState::Running if self.is_group(i)? => {}
                StepState::Running if !self.step(i)?.is_repeatable() => self.interrupt(tx, i, WHY)?,
                StepState::Running => self.end(tx, i, false, Value::Null, WHY)?,
                _ => {}
            }
            self.steps[i].until = None;
        }
        Ok(())
    }
    fn skip(&mut self, tx: &mut Tx, i: usize, why: &str) -> Result<(), Fault> {
        self.shift(tx, i, StepMove::Skip)?;
        self.steps[i].note = expr::cut(why, 2000);
        self.report(tx, i)
    }

    /// Moves one step if it can move now. Answers whether it did.
    fn one(&mut self, tx: &mut Tx, i: usize, short: &mut Option<String>) -> Result<bool, Fault> {
        let now = tx.now();
        if self.is_closing(tx, i)? {
            return Ok(true);
        }
        let s = &self.steps[i];
        let due = s.until.is_some_and(|u| u <= now);
        match s.state {
            StepState::Running if self.is_group(i)? => {
                let at = s.at;
                let items: Vec<usize> =
                    (0..self.steps.len()).filter(|j| self.steps[*j].at == at && self.steps[*j].item > 0).collect();
                if !items.iter().all(|j| self.is_settled(*j)) {
                    return Ok(false);
                }
                let bad = items.iter().filter(|j| self.steps[**j].state == StepState::Failed).count();
                let output = items.iter().map(|j| self.steps[*j].output.clone()).collect();
                let note = if bad > 0 { format!("{bad} of {} failed.", items.len()) } else { String::new() };
                self.end(tx, i, bad == 0, output, &note)?;
            }
            StepState::Running if due => {
                let why = format!("It reached its time limit of {} minutes.", self.step(i)?.millis() / 60_000);
                if self.step(i)?.is_repeatable() {
                    self.end(tx, i, false, Value::Null, &why)?;
                } else {
                    self.interrupt(tx, i, &why)?;
                }
            }
            StepState::Running if s.hold.as_ref().is_some_and(|h| h.until <= now) => {
                self.interrupt(tx, i, "The machine running it stopped answering.")?;
            }
            StepState::Waiting if s.rest.is_some_and(|r| r.over) => {
                let left = self.steps[i].rest.take().map_or(0, |r| r.left);
                let began = self.steps[i].started_at;
                self.shift(tx, i, StepMove::Wake)?;
                let s = &mut self.steps[i];
                (s.until, s.started_at) = (Some(now.saturating_add(left)), began);
                self.works(tx, i)?;
            }
            StepState::Waiting if due => {
                let time = self.step(i)?.wait.as_ref().is_some_and(|w| w.minutes.is_some());
                let note = if time { "" } else { "What it waited for did not happen in time." };
                self.wake(tx, i, time, Value::Null, note)?;
            }
            StepState::Failed | StepState::Unknown if due => {
                self.steps[i].until = None;
                if self.could(i, StepMove::Retry)?.is_none() {
                    return Ok(false);
                }
                self.shift(tx, i, StepMove::Retry)?;
                self.steps[i].offered = None;
            }
            StepState::Unknown if self.step(i)?.if_unknown == IfUnknown::Fail => {
                self.shift(tx, i, StepMove::Settle { ok: false })?;
                self.report(tx, i)?;
            }
            StepState::Pending if s.offered.is_none() => return self.pending(tx, i, short),
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn pending(&mut self, tx: &mut Tx, i: usize, short: &mut Option<String>) -> Result<bool, Fault> {
        let step = self.step(i)?.clone();
        let (at, item) = (self.steps[i].at, self.steps[i].item);
        if item == 0 {
            if step.cleanup {
                let mut before = true;
                for j in 0..self.steps.len() {
                    before &= (self.step(j)?.cleanup && self.steps[j].at >= at) || self.is_settled(j);
                }
                if !before {
                    return Ok(false);
                }
            } else {
                let needs = self.d.needs(usize::try_from(at).unwrap_or(usize::MAX));
                let mut all_good = true;
                let mut any_bad = false;
                for n in &needs {
                    let Some(j) = self.steps.iter().position(|s| s.id == *n && s.item == 0) else { continue };
                    if !self.is_settled(j) {
                        return Ok(false);
                    }
                    let failed = matches!(self.steps[j].state, StepState::Failed | StepState::Unknown);
                    let good = self.steps[j].state == StepState::Succeeded || (failed && self.step(j)?.may_fail);
                    all_good &= good;
                    if failed || self.follows_a_failure(j)? {
                        any_bad = true;
                    }
                }
                let goes = match step.after {
                    After::Success => all_good,
                    After::Failure => any_bad,
                    After::Any => true,
                };
                if !goes {
                    let why = if step.after == After::Failure {
                        "Nothing it needs failed."
                    } else {
                        "Something it needs did not succeed."
                    };
                    self.skip(tx, i, why)?;
                    return Ok(true);
                }
            }
        } else if self.find(at, 0).is_none_or(|g| self.steps[g].state != StepState::Running) {
            return Ok(false);
        }
        let around = self.around(Some(i));
        // With `each`, the condition is about each item.
        if let Some(when) = step.when.as_ref().filter(|_| item > 0 || !step.is_many()) {
            let why = expr::parse(when).map_or_else(Some, |e| expr::why_not(&e, &around));
            if let Some(why) = why {
                self.skip(tx, i, &why)?;
                return Ok(true);
            }
        }
        // The list is about where the step is, and each item about the step itself.
        let about = if step.is_many() && item == 0 { around.clone() } else { self.about(Some(i)) };
        if let Err(why) = self.given(&step, &around) {
            self.launch(tx, i)?;
            self.end(tx, i, false, Value::Null, &why)?;
            return Ok(true);
        }
        match trial::instead(tx, self, i, &step, &about)? {
            Instead::Nothing => {}
            Instead::Refuse(why) => {
                self.launch(tx, i)?;
                self.end(tx, i, false, Value::Null, &why)?;
                return Ok(true);
            }
            Instead::End { ok, output, note, would, from } => {
                self.launch(tx, i)?;
                self.end(tx, i, ok, output, note)?;
                (self.steps[i].would, self.steps[i].reused_from) = (would, from);
                return Ok(true);
            }
            Instead::Rehearse(would) => {
                self.launch(tx, i)?;
                self.steps[i].would = Some(would);
                if let Err(why) = self.perform(tx, i, &step, &about)? {
                    self.end(tx, i, false, Value::Null, &why)?;
                }
                return Ok(true);
            }
        }
        if step.needs_runner() && !(item == 0 && step.is_many()) {
            if let Some((from, output)) = crate::reuse::find(tx, self, i)? {
                self.launch(tx, i)?;
                self.end(
                    tx,
                    i,
                    true,
                    output,
                    "Nothing it depends on changed, so this is the result of an earlier run.",
                )?;
                let first = tx.get::<StepRun>(&(from.clone(), at, item))?.and_then(|s| s.reused_from);
                self.steps[i].reused_from = Some(first.unwrap_or(from));
                // The steps after it look there for its files, and may start before the run is saved.
                tx.put(&self.steps[i])?;
                return Ok(true);
            }
            return self.offer(tx, i, &step, short);
        }
        self.launch(tx, i)?;
        let started = if item == 0 && step.is_many() {
            let key = (self.run.id.clone(), self.steps[i].at);
            if step.split.is_some() && tx.get::<crate::results::Took>(&key)?.is_none() {
                let files = crate::results::took(tx, &self.run.workflow, &step.id)?;
                let (run, at, place) = (self.run.id.clone(), self.steps[i].at, self.run.place.clone());
                tx.put(&crate::results::Took { run, at, place, files })?;
            }
            self.expand(tx, i, &step, &about)?
        } else {
            self.perform(tx, i, &step, &about)?
        };
        if let Err(why) = started {
            self.end(tx, i, false, Value::Null, &why)?;
        }
        Ok(true)
    }
    /// Tells whoever runs agents that this one can work now.
    pub(crate) fn works(&self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        let StepRun { run, at, item, attempt, .. } = self.steps[i].clone();
        tx.emit(&self.run.place, &run_subject(&self.run.id), &StepWorks { run, at, item, attempt })
    }
    /// Counts one more attempt and starts it.
    fn launch(&mut self, tx: &mut Tx, i: usize) -> Result<(), Fault> {
        let limit = self.step(i)?.millis();
        self.shift(tx, i, StepMove::Start)?;
        self.run.started = true;
        let group = self.is_group(i)?;
        let s = &mut self.steps[i];
        s.attempt += 1;
        s.note = String::new();
        s.until = (!group).then(|| tx.now().saturating_add(limit));
        self.report(tx, i)
    }
    /// Sets money aside and lets runners take it.
    fn offer(&mut self, tx: &mut Tx, i: usize, step: &Step, short: &mut Option<String>) -> Result<bool, Fault> {
        let (kind, note) = match crate::kinds::wanted(tx, self, step, step.size)? {
            Ok(found) => found,
            Err(why) => {
                self.undoable(tx, i, &why)?;
                return Ok(true);
            }
        };
        let most = if step.cleanup {
            // Already set aside when the run started.
            let most = step.most();
            let Some(rest) = self.run.cleanup_aside.checked_sub(most) else {
                // Only after its machines were lost more often than it may be retried.
                self.launch(tx, i)?;
                self.end(tx, i, false, Value::Null, "What was set aside for cleanup is used up.")?;
                return Ok(true);
            };
            self.run.cleanup_aside = rest;
            most
        } else {
            let most = step.most();
            if let Err(budget) = set_aside(tx, &self.run.draws, most)? {
                *short = Some(budget);
                return Ok(false);
            }
            most
        };
        let directly = crate::kinds::may_directly(self, step);
        let s = &mut self.steps[i];
        s.aside = most;
        s.offered = Some(tx.seq());
        s.offered_at = Some(tx.now());
        s.size = Some(step.size);
        s.directly = directly;
        self.wait_for(i, kind, note);
        Ok(true)
    }
    /// An agent is done, and the machine it worked on was to keep its files, but did not in time.
    /// Its result counts nevertheless, and nothing is done again.
    fn is_closing(&mut self, tx: &mut Tx, i: usize) -> Result<bool, Fault> {
        let s = &self.steps[i];
        let Some(h) = s.hold.as_ref().filter(|_| s.state == StepState::Running) else { return Ok(false) };
        if h.until.min(s.until.unwrap_or(u64::MAX)) > tx.now() {
            return Ok(false);
        }
        let Some(c) = hands::desk(tx, &self.steps[i])?.and_then(|d| d.closing) else { return Ok(false) };
        let note = if c.note.is_empty() { "Its files were not kept, because its machine was lost." } else { &c.note };
        self.end(tx, i, c.ok, c.output, note)?;
        Ok(true)
    }
    /// A runner takes an offered step.
    pub fn take(&mut self, tx: &mut Tx, i: usize, runner: &str, until: u64) -> Result<(), Fault> {
        if self.steps[i].state == StepState::Running {
            self.steps[i].note = String::new();
        } else {
            self.launch(tx, i)?;
        }
        self.steps[i].offered = None;
        let asked = self.steps[i].offered_at.take();
        self.run.waited += asked.map_or(0, |at| tx.now().saturating_sub(at));
        self.steps[i].runner = Some(runner.into());
        self.steps[i].hold = Some(Hold { runner: runner.into(), until, since: tx.now(), client: None });
        Ok(())
    }

    /// Lets whoever has the step act as the run until the step ends. Only the hash of the token
    /// is known here.
    pub fn let_in(&mut self, tx: &mut Tx, i: usize, hash: String) -> Result<(), Fault> {
        let me = match hands::desk(tx, &self.steps[i])? {
            Some(d) => self.agent(&d.lent.member, d.lent.caps),
            None => self.actor(),
        };
        let s = &mut self.steps[i];
        let Some(hold) = s.hold.as_mut() else { return Err(broken("a token for a step that nobody has")) };
        let t = Token {
            hash,
            member: me.member,
            name: format!("{}: {}", self.run.name, s.name),
            caps: me.caps,
            expires: s.until,
            created: tx.now(),
            last_used: None,
            made_by: None,
            for_run: Some(ForRun {
                run: self.run.id.clone(),
                asked_by: me.asked_by,
                owner: me.owner,
                audience: me.audience,
                when_untrusted: me.when_untrusted,
                helps: me.helps,
            }),
            connection: None,
            may_end: false,
        };
        hold.client = Some(t.client());
        tx.put(&t)
    }

    fn expand(&mut self, tx: &mut Tx, i: usize, step: &Step, about: &Value) -> Result<Result<(), String>, Fault> {
        let list = match &step.each {
            Some(each) => match expr::fill(each, about) {
                Ok(list) => list,
                Err(why) => return Ok(Err(why)),
            },
            None => step.combinations().into(),
        };
        let Value::Array(list) = list else { return Ok(Err("What each goes through is not a list.".into())) };
        if list.len() > crate::definition::MOST || self.steps.len() + list.len() > MOST_STEPS {
            return Ok(Err(format!("There are too many items: {}. Divide them among several runs.", list.len())));
        }
        let at = self.steps[i].at;
        // Items that a repeat kept. They are only good for the same item of the same list.
        let mut kept = BTreeMap::new();
        for s in self.steps.iter().filter(|s| s.at == at && s.item > 0) {
            let same = usize::try_from(s.item - 1).ok().and_then(|n| list.get(n)) == s.each.as_ref();
            if !same {
                tx.remove(s)?;
            }
            kept.insert(s.item, same);
        }
        self.steps.retain(|s| s.at != at || s.item == 0 || kept.get(&s.item) == Some(&true));
        let i = self.find(at, 0).unwrap_or(i);
        self.steps[i].items = Some(list.len() as u64);
        for (item, each) in (1..).zip(list).filter(|(item, _)| kept.get(item) != Some(&true)) {
            let label = label(&each);
            let mut s = fresh(&self.run, at, item, step, Some(each));
            s.name = format!("{} ({})", step.title(), expr::cut(&label, 60));
            self.steps.push(s);
        }
        Ok(Ok(()))
    }
    /// Starts a step that Plumbline does itself.
    fn perform(&mut self, tx: &mut Tx, i: usize, step: &Step, about: &Value) -> Result<Result<(), String>, Fault> {
        let s = &self.steps[i];
        let me = Attempt { run: s.run.clone(), at: s.at, item: s.item, attempt: s.attempt };
        if step.act.is_some() {
            tx.effect(ACT, &self.run.place, serde_json::to_value(&me)?, tx.now())?;
            return Ok(Ok(()));
        }
        if step.agent.is_some() {
            // The agent hears this once the step is saved, and ends the step with `finish_step`.
            self.works(tx, i)?;
            return Ok(Ok(()));
        }
        if let Some(w) = &step.wait {
            self.shift(tx, i, StepMove::Wait)?;
            let minutes = w.minutes.or(w.at_most_minutes);
            let s = &mut self.steps[i];
            s.until = minutes.map(|m| tx.now().saturating_add(m * 60_000));
            s.awaits.clone_from(&w.event);
            return Ok(Ok(()));
        }
        if let Some(a) = &step.ask {
            if let Err(why) = expr::fill(&a.question.as_str().into(), about) {
                return Ok(Err(why));
            }
            self.shift(tx, i, StepMove::Wait)?;
            self.steps[i].until = a.hours.map(|h| tx.now().saturating_add(h * 3_600_000));
            // Whoever makes the decision hears this once the step is saved, and calls `asked`.
            let Attempt { run, at, item, attempt } = me;
            tx.emit(&self.run.place, &run_subject(&self.run.id), &StepAsks { run, at, item, attempt })?;
            return Ok(Ok(()));
        }
        if let Some(c) = &step.workflow {
            let inputs = match expr::fill(&json!(c.inputs), about) {
                Ok(v) => serde_json::from_value(v)?,
                Err(why) => return Ok(Err(why)),
            };
            return match self.child(tx, c, inputs)? {
                Ok(run) => {
                    self.shift(tx, i, StepMove::Wait)?;
                    let s = &mut self.steps[i];
                    (s.child, s.until) = (Some(run), None);
                    Ok(Ok(()))
                }
                Err(why) => Ok(Err(why)),
            };
        }
        if let Some(d) = &step.deploy {
            return match deploy::ask(tx, self, i, d)? {
                Ok(id) => {
                    self.shift(tx, i, StepMove::Wait)?;
                    let s = &mut self.steps[i];
                    (s.deployment, s.until) = (Some(id), None);
                    Ok(Ok(()))
                }
                Err(why) => Ok(Err(why)),
            };
        }
        if let Some(p) = &step.preview {
            return match doors::ask(tx, self, i, p)? {
                Ok(id) => {
                    self.shift(tx, i, StepMove::Wait)?;
                    let s = &mut self.steps[i];
                    (s.door, s.until) = (Some(id), None);
                    Ok(Ok(()))
                }
                Err(why) => Ok(Err(why)),
            };
        }
        if step.workbench.is_some() {
            return Ok(Err("Nothing starts a workbench. People open it, on the page of the repository.".into()));
        }
        if step.call.is_some() {
            tx.effect(CALL, &self.run.place, serde_json::to_value(&me)?, tx.now())?;
            return Ok(Ok(()));
        }
        Err(broken("a step that does nothing"))
    }
    fn child(
        &self,
        tx: &mut Tx,
        c: &crate::definition::Child,
        given: BTreeMap<String, Value>,
    ) -> Result<Result<String, String>, Fault> {
        let missing = || Ok(Err("There is no such workflow, or this one has no access to it.".into()));
        let Some(w) = tx.get::<Workflow>(&c.id)? else { return missing() };
        let me = self.actor();
        // The same access as someone starting it by hand (ACC-13).
        if tx.level_for(&me, &w.place)? < Level::Write {
            return missing();
        }
        let d = version(tx, &w.id, w.version)?.definition;
        if w.status != Status::On || !d.on.iter().any(|t| t.called) {
            return Ok(Err(format!("{} is not on, or does not let other workflows run it.", w.name)));
        }
        let n = c.version.unwrap_or(w.version);
        let d = if n == w.version {
            d
        } else {
            let old = (n < w.version).then(|| tx.get::<Version>(&(w.id.clone(), n))).transpose()?.flatten();
            let Some(old) = old.filter(|o| o.definition.on.iter().any(|t| t.called)) else {
                return Ok(Err(format!("{} has no version {n} that other workflows can run.", w.name)));
            };
            // Its owner may have taken something away from it for a reason.
            if !crate::in_code::widens(Some(&d), &old.definition, &w.place).is_empty() {
                return Ok(Err(format!(
                    "Version {n} of {} could do more than the one in force. Use version {}.",
                    w.name, w.version
                )));
            }
            old.definition
        };
        let inputs = match crate::definition::inputs(&d, &given) {
            Ok(i) => i,
            Err(why) => return Ok(Err(why)),
        };
        let cause = Cause {
            by: StartedBy::Workflow,
            event: self.run.cause.event.clone(),
            author: None,
            run: Some(self.run.id.clone()),
            repeats: None,
            replays: None,
        };
        let s = Start {
            inputs,
            contents: self.run.contents.clone(),
            // It does no more than whoever is behind this run could have started by hand.
            asked_by: me.asked_by.or(Some(me.member)),
            audience: self.run.audience.clone(),
            under: self.under(),
            untrusted: self.run.untrusted || tx.is_untrusted_run(&self.run.id)?,
            parent: Some(self.run.clone()),
            draws: self.run.draws.clone(),
            ..Start::new(cause)
        };
        Ok(start(tx, &w, n, s)?.map(|r| r.id).map_err(|(_, why)| why))
    }

    /// The run ended. Gives back what was set aside, and lets others know.
    fn finish(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.run.ended_at = Some(tx.now());
        let rest = std::mem::take(&mut self.run.cleanup_aside);
        crate::usage::count(tx, &self.run, &self.steps)?;
        let on = Spent::by_run(tx, &self.run, What::Machine)?;
        settle(tx, &self.run.draws, rest, 0, &on)?;
        goes_first_no_more(tx, &self.run)
    }

    /// When something here next reaches a time limit.
    fn next_alarm(&self, now: u64) -> Result<Option<u64>, Fault> {
        if self.run.state == RunState::Paused {
            // Past its limit it is still paused only in an emergency stop, which gives it a new one.
            let still = self.steps.iter().filter(|s| s.stood.is_some());
            let mut all: Vec<u64> = still.filter_map(|s| s.hold.as_ref().map(|h| h.until)).collect();
            all.extend(self.run.pause.as_ref().filter(|_| !all.is_empty()).and_then(|p| p.machine_until));
            all.extend(self.run.pause.as_ref().map(|p| p.until));
            return Ok(all.into_iter().filter(|u| *u > now).min());
        }
        if self.run.state.is_final() || self.run.state == RunState::Queued {
            return Ok(None);
        }
        let mut all: Vec<u64> = Vec::new();
        for s in &self.steps {
            let live =
                matches!(s.state, StepState::Running | StepState::Waiting | StepState::Failed | StepState::Unknown);
            if live {
                all.extend(s.until);
                all.extend(s.hold.as_ref().map(|h| h.until));
            }
        }
        if self.run.state == RunState::Running && !self.work_is_settled()? {
            all.extend(self.deadline());
        }
        all.extend(self.run.stands.as_ref().map(|s| s.until));
        Ok(all.into_iter().min())
    }

    pub fn save(mut self, tx: &mut Tx) -> Result<(), Fault> {
        let now = tx.now();
        if let Some(next) = self.next_alarm(now)? {
            // One that will ring sooner looks again then, so there is no need for another.
            if self.run.alarm.is_none_or(|a| a <= now || next < a) {
                let due = next.max(now + 1);
                self.run.alarm = Some(due);
                tx.at(ALARM, &self.run.place, json!({ "run": self.run.id }), due)?;
            }
        }
        let old: BTreeMap<(u64, u64), &StepRun> = self.stored.iter().map(|s| ((s.at, s.item), s)).collect();
        for s in &self.steps {
            let before = old.get(&(s.at, s.item));
            if before == Some(&s) {
                continue;
            }
            tx.put(s)?;
            let client = |s: &StepRun| s.hold.as_ref().and_then(|h| h.client.clone());
            if let Some(ended) = before.and_then(|b| client(b)).filter(|c| client(s).as_ref() != Some(c)) {
                for t in tx.by::<Token>("client", &(ended,), None, usize::MAX)?.items {
                    tx.remove(&t)?;
                }
            }
            if let Some(d) = s.deployment.as_ref().filter(|_| s.state != StepState::Waiting)
                && before.is_some_and(|b| b.state == StepState::Waiting)
            {
                let note = if s.note.is_empty() { "The run that asked for it was cancelled." } else { &s.note };
                deploy::left(tx, d, note)?;
            }
            if before.is_none_or(|b| b.state != s.state || b.offered.is_some() != s.offered.is_some()) {
                let cleanup = self.d.steps.get(s.at as usize).map(|d| d.cleanup);
                let e = StepMoved { run: s.run.clone(), step: s.id.clone(), item: s.item, state: s.state, cleanup };
                tx.emit(&self.run.place, &run_subject(&self.run.id), &e)?;
            }
        }
        if self.run == self.stored_run {
            return Ok(());
        }
        tx.put(&self.run)?;
        if self.run.untrusted && !self.stored_run.untrusted {
            tx.mark_untrusted(&self.run.id);
        }
        if self.run.state != self.stored_run.state {
            moved(tx, &self.run)?;
            if self.run.state.is_final() {
                let queue = json!({ "workflow": self.run.workflow });
                tx.at(QUEUE, &self.run.place, queue, now)?;
                child_ended(tx, &self.run)?;
                let fatal = |at| self.d.steps.get(at as usize).is_some_and(|s| !s.may_fail);
                trouble::run_ended(tx, &self.run, &self.steps, fatal)?;
                if let Some(p) = &self.run.deploys {
                    deploy::run_ended(tx, &self.run, p)?;
                }
                if let Some(b) = &self.run.behind {
                    doors::run_ended(tx, &self.run, b)?;
                }
            }
        }
        Ok(())
    }
}
fn budget_name(id: &str) -> String {
    match id.split_once(':') {
        Some(("run", _)) => "the run's own budget".into(),
        Some(("workflow", _)) => "the workflow's budget".into(),
        Some(("step", _)) => "the limit of this step".into(),
        Some(("agent", _)) => "the agent's budget".into(),
        Some((_, name)) => format!("the budget of {name}"),
        None => "the organization's budget".into(),
    }
}

/// Tells the step that started this run how it went.
fn child_ended(tx: &mut Tx, child: &Run) -> Result<(), Fault> {
    let Some(parent) = child.cause.run.as_ref().filter(|_| child.cause.by == StartedBy::Workflow) else {
        return Ok(());
    };
    let mut doing = Doing::load(tx, parent)?;
    let Some(i) = doing.steps.iter().position(|s| s.child.as_ref() == Some(&child.id)) else { return Ok(()) };
    if doing.steps[i].state != StepState::Waiting {
        return Ok(());
    }
    let ok = child.state == RunState::Succeeded;
    let output = json!({ "run": child.id, "state": child.state, "outputs": child.output });
    doing.wake(tx, i, ok, output, &child.note)?;
    if child.untrusted || tx.is_untrusted_run(&child.id)? {
        doing.run.untrusted = true;
    }
    tx.has_read_all(parent, &child.id)?;
    doing.go(tx)?;
    doing.save(tx)
}

pub fn on_queue(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    start_queued(tx, payload["workflow"].as_str().unwrap_or_default())
}
pub fn on_alarm(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    advance(tx, payload["run"].as_str().unwrap_or_default())
}

/// What a waiting step waited for happened.
pub fn happened(tx: &mut Tx, mut doing: Doing, i: usize, event: Value, untrusted: bool) -> Result<(), Fault> {
    // From here on the run works with what the event says (ACC-14).
    doing.run.untrusted |= untrusted;
    note_event(tx, &doing.run.id, &event)?;
    doing.wake(tx, i, true, event, "")?;
    doing.go(tx)?;
    doing.save(tx)
}

/// An emergency stop from `since` was lifted. The time it lasted does not count towards the limit
/// of a pause (WF-11). Answers whether the run is still paused because of it.
pub fn stop_lifted(tx: &mut Tx, run: &str, since: u64) -> Result<bool, Fault> {
    let mut doing = Doing::load(tx, run)?;
    let now = tx.now();
    let Some(p) = doing.run.pause.as_mut() else { return Ok(false) };
    p.until = p.until.saturating_add(now.saturating_sub(since.max(p.at)));
    let ours = p.has(PauseCause::Emergency);
    doing.save(tx)?;
    Ok(ours)
}

/// Copies what succeeded in `old` into a new run that has not started, so that only the rest is
/// done again (WF-15).
pub fn keep_successes(tx: &mut Tx, old: &Run, new: &Run) -> Result<(), Fault> {
    let before = tx.list::<StepRun>(&(&old.id,), None, usize::MAX)?.items;
    let d = version(tx, &old.workflow, old.version)?.definition;
    let kept = |at: u64| before.iter().any(|s| s.at == at && s.item == 0 && s.state == StepState::Succeeded);
    // After a change only what comes before it, and is written as it was, has the same result.
    let now = version(tx, &new.workflow, new.version)?.definition;
    let same = d.steps.iter().zip(&now.steps).take_while(|(a, b)| a == b).count();
    let position = |id: &String| d.steps.iter().position(|s| s.id == *id).and_then(|at| u64::try_from(at).ok());
    for s in &before {
        let at = usize::try_from(s.at).unwrap_or(usize::MAX);
        // Cleanup belongs to the run it cleans up after.
        if at >= same || d.steps.get(at).is_none_or(|s| s.cleanup) {
            continue;
        }
        if !kept(s.at) {
            // Of a step that goes through a list, only the items that did not succeed are done
            // again, if what the list was made of stays as it is.
            let same = d.needs(at).iter().all(|n| position(n).is_some_and(kept));
            if s.item == 0 || s.state != StepState::Succeeded || !same {
                continue;
            }
            // The test files stay divided as they were, or some would be left out.
            if let Some(t) = tx.get::<crate::results::Took>(&(old.id.clone(), s.at))? {
                tx.put(&crate::results::Took { run: new.id.clone(), ..t })?;
            }
        }
        let from = s.reused_from.clone().unwrap_or_else(|| old.id.clone());
        let s = StepRun { run: new.id.clone(), cost: 0, aside: 0, reused_from: Some(from), ..s.clone() };
        tx.put(&s)?;
    }
    Ok(())
}
