//! Deployments to targets such as staging and production (CI-12, CI-13, LIFE-7).
//!
//! A step with `deploy` makes a deployment and waits for it. The deployment goes out in parts. For
//! each part it starts a run that has only that step in it, so logs, machines, secrets, costs and
//! control are those of any run. Going back runs the step of the earlier deployment again, with the
//! contents and values that it had then.
//!
//! Everything moves in [`on_turn`], one deployment at a time, so that no run is changed while
//! another one is.

use crate::definition::{Deploy, IfUnhealthy, Step};
use crate::engine::{self, Doing, Start};
use crate::in_code::{Brought, Repositories};
use crate::model::*;
use crate::ops::operation;
use access::{Member, MemberKind};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use rules::access::Level;
use rules::deploy::{DeployFacts, DeployMove, Deployment as Rule, deployment as moves};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when a target or a deployment may have something to do.
pub const TURN: &str = "workflows.deploy";
const WHY: &str = "deployments go by the target's policy, which was checked when each was asked for";
const MINUTE: u64 = 60_000;
/// How many deployments to one target are looked through for the one that brought something.
pub(crate) const LOOK_BACK: usize = 200;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<SetTarget>()
        .command::<RemoveTarget>()
        .query::<Targets>()
        .query::<List>()
        .query::<Get>()
        .command::<Approve>()
        .command::<First>()
        .command::<PauseIt>()
        .command::<ResumeIt>()
        .command::<Promote>()
        .command::<RollBack>()
        .command::<Withdraw>()
        .command::<Health>()
        .timer(TURN, on_turn)
}

/// Somewhere that software runs, such as production.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeployTarget")]
pub struct Target {
    /// No other target ever has it, also not one of the same name later. Empty for one from before
    /// there were ids, until something needs it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub place: Scope,
    pub name: String,
    /// Where it can be seen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub policy: Policy,
    /// The deployment that is running there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live: Option<String>,
    /// The one that has the target to itself now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busy: Option<String>,
    /// In words, if what runs there is not certain.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeployPolicy")]
pub struct Policy {
    /// Only versions that are on one of these branches, such as `main` or `release/*`. Any, if empty.
    #[serde(default)]
    pub branches: Vec<String>,
    /// How many people have to approve each deployment.
    #[serde(default)]
    pub approvals: u64,
    /// The members who can approve. Everyone who manages the place, if empty.
    #[serde(default)]
    pub approvers: Vec<String>,
    /// Whoever asked for a deployment can also approve it.
    #[serde(default)]
    pub own: bool,
    /// Keep older deployments in line when a newer one arrives, instead of withdrawing them.
    #[serde(default)]
    pub keep_older: bool,
    /// People depend on what runs here, so when a deployment fails, that is the first thing whoever
    /// manages the place sees on Now. If this is not said, it is so for a target named `production`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub production: Option<bool>,
}
impl Record for Target {
    const TABLE: &'static str = "deploy_target";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.name.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
impl Deployment {
    /// Someone refused it or took it back, or a newer one took its place: nothing broke.
    pub(crate) fn was_decided(&self) -> bool {
        match self.state {
            DeploymentState::Rejected | DeploymentState::Withdrawn => true,
            DeploymentState::RolledBack => self.taken_back_by.is_some(),
            _ => false,
        }
    }
}
impl Target {
    pub(crate) fn is_production(&self) -> bool {
        self.policy.production.unwrap_or(self.name == "production")
    }
}
fn target_subject(t: &Target) -> String {
    format!("target:{}/{}", t.place.0, t.name)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Deployment {
    pub id: String,
    pub place: Scope,
    pub target: String,
    pub state: DeploymentState,
    /// In words, what it waits for or why it ended.
    #[serde(default)]
    pub note: String,
    /// Why it went back, or did not finish.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// Someone said that it goes to everyone without waiting between its parts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hurried: bool,
    /// Whoever took it back by hand. Absent if it went back by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taken_back_by: Option<Author>,
    /// The run and the step that asked for it.
    pub run: String,
    pub at: u64,
    pub step: String,
    pub workflow: String,
    pub version: u64,
    pub name: String,
    pub contents: Contents,
    /// The person or agent behind it.
    pub asked_by: Author,
    /// The parts it goes out in, in percent.
    pub parts: Vec<u64>,
    /// How many of them are out and healthy.
    pub done: u64,
    /// What it does next, unless something is being done.
    pub next: Phase,
    /// Not before then.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_before: Option<u64>,
    /// The run that carries out the current part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doing: Option<String>,
    /// Every run that it started, in order.
    #[serde(default)]
    pub runs: Vec<PartRun>,
    pub urgent: bool,
    #[serde(default)]
    pub approvals: Vec<Approval>,
    /// What was live when this one began, and what it can go back to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous: Option<String>,
    pub created_at: u64,
    pub created_seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ended_at: Option<u64>,
    /// Since when it is paused because something failed. Absent when it goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed_at: Option<u64>,
    /// What the steps before it gave, for its commands. Going back to it needs the same again.
    pub given: Value,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DeploymentPhase")]
pub enum Phase {
    /// Rolling out the next part.
    Part,
    /// Checking whether the last part is healthy.
    Health,
    /// Restoring the earlier version.
    Back,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentRun")]
pub struct PartRun {
    pub run: String,
    pub phase: Phase,
    pub percent: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentApproval")]
pub struct Approval {
    pub by: Author,
    pub at: u64,
    pub approved: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub why: String,
}
impl Record for Deployment {
    const TABLE: &'static str = "deployment";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let target = (&self.place.0, &self.target);
        let mut all = vec![index("target", (target.0, target.1, u64::MAX - self.created_seq))];
        if self.state == DeploymentState::Waiting {
            all.push(index("line", (target.0, target.1, !self.urgent, self.created_seq)));
        }
        all
    }
}
pub fn subject(id: &str) -> String {
    format!("deployment:{id}")
}

/// What a run does for a deployment. Such a run has only the deploying step in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RunForDeployment")]
pub struct PartOf {
    pub deployment: String,
    pub target: String,
    pub phase: Phase,
    pub percent: u64,
    /// The deployment whose step, contents and values are used. Another one, when going back.
    pub from: String,
    /// The step's position in the workflow.
    pub at: u64,
}

/// What a run for a deployment does, made of the step in its workflow.
pub(crate) fn step_for(p: &PartOf, s: &Step) -> Step {
    let mut s = s.clone();
    let deploy = s.deploy.take();
    if let (Phase::Health, Some(check)) = (p.phase, deploy.and_then(|d| d.healthy)) {
        s.run = Some(check);
        s.keep.clear();
    }
    let back = if p.phase == Phase::Back { "1" } else { "" };
    for (name, v) in [
        ("TARGET", p.target.as_str()),
        ("PERCENT", &p.percent.to_string()),
        ("DEPLOYMENT", &p.deployment),
        ("ROLLBACK", back),
    ] {
        s.env.insert(name.into(), v.into());
    }
    // The step that waits for the deployment is the one that others need and that is a check.
    (s.needs, s.when, s.check, s.may_fail) = (Some(Vec::new()), None, None, false);
    s
}

/// Goes for a target: its own place first, then the repository that the run is about, then the
/// organization.
fn find(v: &View, run: &Run, name: &str) -> Result<Option<Target>, Fault> {
    let repo = run.contents.as_ref().map(|c| Scope::repo(&c.repo));
    for place in [Some(run.place.clone()), repo, Some(Scope::org())].into_iter().flatten() {
        if let Some(t) = v.get::<Target>(&(place.0, name.to_owned()))? {
            return Ok(Some(t));
        }
    }
    Ok(None)
}

/// Where a target belongs that a workflow of this place names.
pub(crate) fn target(v: &View, place: &Scope, name: &str) -> Result<Option<Scope>, Fault> {
    for at in [place, &Scope::org()] {
        if let Some(t) = v.get::<Target>(&(at.0.clone(), name.to_owned()))? {
            return Ok(Some(t.place));
        }
    }
    Ok(None)
}

/// A step asks for a deployment. Gives its identifier, or in words why there is none.
pub(crate) fn ask(tx: &mut Tx, doing: &Doing, i: usize, d: &Deploy) -> Result<Result<String, String>, Fault> {
    let run = &doing.run;
    let Some(t) = find(tx, run, &d.to)? else {
        return Ok(Err(format!("There is no target called {}. Someone who manages {} can add it.", d.to, run.place.0)));
    };
    let Some(contents) = run.contents.clone() else {
        return Ok(Err("This run is not about any version of code, so there is nothing to deploy.".into()));
    };
    if run.untrusted || tx.is_untrusted_run(&run.id)? {
        let before = doing.steps.iter().find_map(|s| Some((s, s.reached.first()?)));
        return Ok(Err(before.map_or_else(
            || "This run has worked with content from outside that nobody accepted, so it cannot deploy. Someone who may accept that content can do so, and then run all of it again.".into(),
            |(s, host)| {
                format!(
                    "The step {} was connected to {host} before, and what comes from there can be anything, so this \
                     run cannot deploy. Do that in the step that deploys, or in a workflow of its own.",
                    s.id
                )
            },
        )));
    }
    // Its owner has to be able to change the target's place (ACC-13).
    if tx.level_for(&doing.whoever(), &t.place)? < Level::Write {
        return Ok(Err(format!("The workflow's owner cannot deploy to {}, which belongs to {}.", t.name, t.place.0)));
    }
    if !t.policy.branches.is_empty() {
        let on = match tx.service::<Repositories>() {
            Ok(code) => code.0.clone().is_on(tx, &contents.repo, &contents.commit, &t.policy.branches)?,
            Err(_) => false,
        };
        if !on {
            return Ok(Err(format!("{} only takes versions that are on {}.", t.name, t.policy.branches.join(" or "))));
        }
    }
    let s = &doing.steps[i];
    let mut given = doing.about(None)["steps"].take();
    if let Value::Object(all) = &mut given {
        all.retain(|_, s| s["state"] != "pending" && s["state"] != "running");
    }
    let id = tx.new_id();
    if !t.policy.keep_older {
        for old in tx.by::<Deployment>("line", &(&t.place.0, &t.name), None, usize::MAX)?.items {
            if old.workflow == run.workflow && old.step == s.id && !old.urgent {
                turn(tx, &t, Some(&old.id), Some("A newer deployment took its place."))?;
            }
        }
    }
    let mut parts = d.parts.clone();
    if parts.last() != Some(&100) {
        parts.push(100);
    }
    // For a push, whoever pushed.
    let pushed = || run.cause.event["actor"].as_str().filter(|_| run.cause.by == StartedBy::Event);
    let behind = run.asked_by.as_deref().or_else(pushed).unwrap_or(&doing.workflow.owner);
    let plain = |member: &str| Author { member: member.into(), client: None, run: None };
    // The program they used is known only for the one who started it.
    let by_hand = run.cause.author.clone().filter(|a| run.asked_by.as_ref().is_none_or(|m| *m == a.member));
    let new = Deployment {
        id: id.clone(),
        place: t.place.clone(),
        target: t.name.clone(),
        state: DeploymentState::Waiting,
        hurried: false,
        taken_back_by: None,
        note: String::new(),
        reason: String::new(),
        run: run.id.clone(),
        at: s.at,
        step: s.id.clone(),
        workflow: run.workflow.clone(),
        version: run.version,
        name: doing.step(i)?.title().to_owned(),
        contents,
        asked_by: by_hand.unwrap_or_else(|| plain(behind)),
        parts,
        done: 0,
        next: Phase::Part,
        not_before: None,
        doing: None,
        runs: Vec::new(),
        urgent: false,
        approvals: Vec::new(),
        previous: None,
        created_at: tx.now(),
        created_seq: tx.seq(),
        began_at: None,
        live_at: None,
        ended_at: None,
        failed_at: None,
        given,
    };
    tx.put(&new)?;
    moved(tx, &new)?;
    turn(tx, &t, None, None)?;
    Ok(Ok(id))
}
/// Keeps a change that leaves its state as it is.
fn went_on(tx: &mut Tx, d: &Deployment) -> Result<(), Fault> {
    tx.put(d)?;
    let e = DeploymentWentOn { deployment: d.id.clone(), target: d.target.clone(), parts: d.done };
    tx.emit(&d.place, &subject(&d.id), &e)
}
fn moved(tx: &mut Tx, d: &Deployment) -> Result<(), Fault> {
    let e = DeploymentMoved {
        deployment: d.id.clone(),
        target: d.target.clone(),
        repo: d.contents.repo.clone(),
        commit: d.contents.commit.clone(),
        state: d.state,
    };
    tx.emit(&d.place, &subject(&d.id), &e)
}
fn ring(tx: &mut Tx, place: &Scope, what: Value, at: u64) -> Result<(), Fault> {
    tx.at(TURN, place, what, at).map(|_| ())
}
/// Has a look at a target soon, first giving up one deployment if asked.
fn turn(tx: &mut Tx, t: &Target, give_up: Option<&str>, why: Option<&str>) -> Result<(), Fault> {
    let now = tx.now();
    ring(tx, &t.place, json!({ "place": t.place, "target": t.name, "give_up": give_up, "why": why }), now)
}
const HELD: &str = "It waits until a person has looked at odd behavior in the work that it brings.";
/// Whether something that it would put there waits for a person (FAC-30).
fn is_held(v: &View, d: &Deployment) -> Result<bool, Fault> {
    let Ok(code) = v.service::<Repositories>() else { return Ok(false) };
    let c = &d.contents;
    let before = d.previous.as_ref().map(|p| load(v, p)).transpose()?;
    let old = before.as_ref().map(|p| &p.contents).filter(|p| p.repo == c.repo).map(|p| p.commit.as_str());
    v.as_system(WHY, |v| code.0.is_held(v, &c.repo, &code.0.between(v, &c.repo, old, &c.commit)?))
}
/// Has every deployment that is under way see whether it can go on. Call it as the system.
pub fn look_again(tx: &mut Tx) -> Result<(), Fault> {
    for t in tx.list::<Target>(&(), None, usize::MAX)?.items {
        if t.busy.is_some() {
            turn(tx, &t, None, None)?;
        }
    }
    Ok(())
}
/// A step stopped waiting for its deployment for another reason, such as being cancelled.
pub(crate) fn left(tx: &mut Tx, deployment: &str, why: &str) -> Result<(), Fault> {
    let Some(d) = tx.get::<Deployment>(&deployment.to_owned())? else { return Ok(()) };
    let settled =
        matches!(d.state, DeploymentState::Live | DeploymentState::Replaced) || Rule::from(d.state).is_final();
    if settled {
        return Ok(());
    }
    let now = tx.now();
    ring(tx, &d.place, json!({ "place": d.place, "target": d.target, "give_up": d.id, "why": why }), now)
}
/// A run that carried out part of a deployment ended.
pub(crate) fn run_ended(tx: &mut Tx, run: &Run, p: &PartOf) -> Result<(), Fault> {
    let Some(d) = tx.get::<Deployment>(&p.deployment)? else { return Ok(()) };
    let now = tx.now();
    ring(tx, &d.place, json!({ "place": d.place, "target": d.target, "ended": run.id }), now)
}

/// A target with the deployments that matter now, while they are changed.
struct Site {
    t: Target,
}
fn load(v: &View, id: &str) -> Result<Deployment, Fault> {
    v.get::<Deployment>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such deployment"))
}
impl Site {
    fn of(v: &View, place: &Scope, name: &str) -> Result<Option<Self>, Fault> {
        Ok(v.get::<Target>(&(place.0.clone(), name.to_owned()))?.map(|t| Site { t }))
    }
    fn facts(&self, v: &View, d: &Deployment) -> Result<DeployFacts, Fault> {
        let agreed = d.approvals.iter().filter(|a| a.approved).count() as u64;
        let before = d.previous.as_ref().map(|p| v.get::<Deployment>(p)).transpose()?.flatten();
        Ok(DeployFacts {
            free: self.t.busy.as_ref().is_none_or(|b| *b == d.id),
            needs_approval: agreed < self.t.policy.approvals,
            can_return: before.is_some_and(|p| matches!(p.state, DeploymentState::Live | DeploymentState::Replaced)),
        })
    }
    /// Makes a move if it is allowed, and keeps the target in step with it.
    fn shift(&mut self, tx: &mut Tx, d: &mut Deployment, by: DeployMove, note: &str) -> Result<bool, Fault> {
        let facts = self.facts(tx, d)?;
        let Some(to) = moves(d.state.into(), by, facts) else { return Ok(false) };
        d.state = to.into();
        d.note = crate::expr::cut(note, 500);
        let now = tx.now();
        if to.holds_target() {
            self.t.busy = Some(d.id.clone());
        } else if self.t.busy.as_ref() == Some(&d.id) {
            self.t.busy = None;
        }
        if to != Rule::Paused {
            d.failed_at = None;
        }
        if to == Rule::InProgress && d.began_at.is_none() {
            (d.began_at, d.previous) = (Some(now), self.t.live.clone());
        }
        if to == Rule::Live {
            d.live_at = Some(now);
            self.t.live = Some(d.id.clone());
            self.t.note = String::new();
        }
        if to.is_final() {
            d.ended_at = Some(now);
        }
        tx.put(d)?;
        tx.put(&self.t)?;
        moved(tx, d)?;
        if !to.holds_target() {
            turn(tx, &self.t, None, None)?;
        }
        Ok(true)
    }
    /// Ends the step that waits for this deployment.
    fn tell(tx: &mut Tx, d: &Deployment, ok: bool) -> Result<(), Fault> {
        let output = json!({ "deployment": d.id, "state": d.state, "target": d.target });
        engine::deployed(tx, &d.run, d.at, &d.id, ok, output, &d.note)
    }

    /// Does what is due, until something has to be waited for.
    fn go(&mut self, tx: &mut Tx) -> Result<(), Fault> {
        loop {
            let Some(id) = self.t.busy.clone() else {
                let next = tx.by::<Deployment>("line", &(&self.t.place.0, &self.t.name), None, 1)?.items.pop();
                let Some(mut d) = next else { return Ok(()) };
                let note = match self.t.policy.approvals {
                    0 => String::new(),
                    1 => "Waiting for 1 approval.".into(),
                    n => format!("Waiting for {n} approvals."),
                };
                if !self.shift(tx, &mut d, DeployMove::Begin, &note)? {
                    return Err(Fault::Broken("a free target did not take a deployment".into()));
                }
                continue;
            };
            let mut d = load(tx, &id)?;
            let ready = match d.state {
                DeploymentState::InProgress => d.next != Phase::Back,
                DeploymentState::RollingBack => d.next == Phase::Back,
                _ => false,
            };
            if !ready || d.doing.is_some() {
                return Ok(());
            }
            if let Some(then) = d.not_before.filter(|t| *t > tx.now()) {
                let t = json!({ "place": self.t.place, "target": self.t.name });
                return ring(tx, &self.t.place, t, then);
            }
            // Going back is always possible. What is new waits, at every part, and is looked at again
            // when a person decided something: see [`look_again`].
            if d.next == Phase::Part && is_held(tx, &d)? {
                if d.note != HELD {
                    d.note = HELD.into();
                    went_on(tx, &d)?;
                }
                return Ok(());
            }
            match self.start(tx, &mut d)? {
                Ok(()) => return Ok(()),
                Err(why) => self.part_ended(tx, &mut d, false, &why)?,
            }
        }
    }
    /// Starts the run for what is next.
    fn start(&mut self, tx: &mut Tx, d: &mut Deployment) -> Result<Result<(), String>, Fault> {
        let from = match (d.next, &d.previous) {
            (Phase::Back, Some(p)) => load(tx, p)?,
            (Phase::Back, None) => {
                return Ok(Err("There is no earlier version to go back to. Deploy a repaired one instead.".into()));
            }
            _ => d.clone(),
        };
        let out = usize::try_from(d.done).unwrap_or(usize::MAX);
        let percent = match d.next {
            Phase::Back => 100,
            _ => d.parts.get(out).copied().unwrap_or(100),
        };
        let Some(w) = tx.get::<Workflow>(&from.workflow)? else { return Ok(Err("Its workflow is gone.".into())) };
        let parent = tx.get::<Run>(&d.run)?;
        let cause = Cause {
            by: StartedBy::Workflow,
            event: parent.as_ref().map_or(Value::Null, |r| r.cause.event.clone()),
            author: None,
            run: Some(d.run.clone()),
            repeats: None,
            replays: None,
        };
        let s = Start {
            contents: Some(from.contents.clone()),
            inputs: tx.get::<Run>(&from.run)?.map(|r| r.inputs).unwrap_or_default(),
            asked_by: parent.as_ref().and_then(|r| r.asked_by.clone()),
            deploys: Some(PartOf {
                deployment: d.id.clone(),
                target: d.target.clone(),
                phase: d.next,
                percent,
                from: from.id.clone(),
                at: from.at,
            }),
            under: parent.as_ref().map(|r| r.under.clone()).unwrap_or_default(),
            parent,
            ..Start::new(cause)
        };
        let run = match engine::start(tx, &w, from.version, s)? {
            Ok(r) => r,
            Err((_, why)) => return Ok(Err(why)),
        };
        d.runs.push(PartRun { run: run.id.clone(), phase: d.next, percent });
        d.note = match d.next {
            Phase::Part => format!("Rolling out {percent}%."),
            Phase::Health => format!("Checking whether {percent}% is healthy."),
            Phase::Back => "Restoring the earlier version.".into(),
        };
        (d.doing, d.not_before) = (Some(run.id), None);
        went_on(tx, d)?;
        Ok(Ok(()))
    }
    /// The run for the current phase ended, or could not start.
    fn part_ended(&mut self, tx: &mut Tx, d: &mut Deployment, ok: bool, why: &str) -> Result<(), Fault> {
        d.doing = None;
        let step = engine::version(tx, &d.workflow, d.version)?.definition.steps;
        let step = usize::try_from(d.at).ok().and_then(|at| step.into_iter().nth(at)).and_then(|s| s.deploy);
        let deploy = step.unwrap_or_default();
        // Whoever is in a hurry does not wait between the parts. Once everyone has it, it is watched for as long
        // as it always is.
        let is_last = d.done + 1 >= d.parts.len() as u64;
        let between = (!d.hurried || is_last).then(|| tx.now() + deploy.minutes * MINUTE);
        match (d.next, ok) {
            (Phase::Back, _) => {
                let note =
                    if ok { d.reason.clone() } else { format!("The earlier version could not be restored: {why}") };
                if !self.shift(tx, d, DeployMove::WentBack { ok }, &note)? {
                    return Ok(());
                }
                let before = d.previous.clone().map(|p| load(tx, &p)).transpose()?;
                if let Some(mut p) = before.filter(|_| ok) {
                    self.t.live = Some(p.id.clone());
                    self.t.note = String::new();
                    // While the later one was not live yet, this one never stopped being it.
                    if p.state == DeploymentState::Replaced {
                        self.shift(tx, &mut p, DeployMove::Return, "")?;
                    }
                } else {
                    self.t.note = format!("It is not certain what runs here, because {} could not go back.", d.name);
                    if self.t.live.as_ref() == Some(&d.id) {
                        self.t.live = None;
                    }
                }
                tx.put(&self.t)?;
                Self::tell(tx, d, false)
            }
            (Phase::Part, true) if deploy.healthy.is_some() => {
                (d.next, d.not_before) = (Phase::Health, between);
                d.note = match between {
                    Some(_) => format!("{} minutes until the health check.", deploy.minutes),
                    None => String::new(),
                };
                went_on(tx, d)
            }
            (_, true) => {
                d.done += 1;
                if d.done >= d.parts.len() as u64 {
                    return self.finish(tx, d);
                }
                let waited = d.next == Phase::Health;
                (d.next, d.not_before) = (Phase::Part, between.filter(|_| !waited));
                let out = d.parts[usize::try_from(d.done - 1).unwrap_or(0)];
                d.note = format!("{out}% is out{}.", if waited { " and healthy" } else { "" });
                went_on(tx, d)
            }
            (phase, false) => {
                let what =
                    if phase == Phase::Health { "The health check failed" } else { "A part could not be rolled out" };
                self.unhealthy(tx, d, deploy.if_unhealthy, &format!("{what}: {why}"))
            }
        }
    }
    fn finish(&mut self, tx: &mut Tx, d: &mut Deployment) -> Result<(), Fault> {
        let before = self.t.live.clone();
        if !self.shift(tx, d, DeployMove::Finish, "")? {
            // Paused meanwhile. It ends when it is resumed.
            return went_on(tx, d);
        }
        if let Some(b) = before.filter(|b| *b != d.id) {
            let mut b = load(tx, &b)?;
            self.shift(tx, &mut b, DeployMove::Replace, "")?;
        }
        Self::tell(tx, d, true)
    }
    fn unhealthy(&mut self, tx: &mut Tx, d: &mut Deployment, then: IfUnhealthy, why: &str) -> Result<(), Fault> {
        if then == IfUnhealthy::Pause && d.state != DeploymentState::Live {
            // What failed is tried again when someone resumes it.
            d.failed_at = Some(tx.now());
            if !self.shift(tx, d, DeployMove::Pause, why)? {
                d.note = why.to_owned();
                went_on(tx, d)?;
            }
            return Ok(());
        }
        self.back(tx, d, why).map(|_| ())
    }
    /// Goes back to the version before. Answers whether it can.
    fn back(&mut self, tx: &mut Tx, d: &mut Deployment, why: &str) -> Result<bool, Fault> {
        if d.state == DeploymentState::RollingBack {
            return Ok(true);
        }
        let old = d.doing.take();
        let was_live = d.state == DeploymentState::Live;
        (d.next, d.not_before) = (Phase::Back, None);
        d.reason = crate::expr::cut(why, 500);
        if !self.shift(tx, d, DeployMove::RollBack, why)? {
            return Ok(false);
        }
        if let Some(run) = old {
            engine::stop(tx, &run, "Its deployment is going back.")?;
        }
        if d.state == DeploymentState::Failed {
            self.t.note = format!("It is not certain what runs here, because {} did not finish.", d.name);
            tx.put(&self.t)?;
            if !was_live {
                Self::tell(tx, d, false)?;
            }
        }
        Ok(true)
    }
    fn give_up(&mut self, tx: &mut Tx, id: &str, why: &str) -> Result<(), Fault> {
        let mut d = load(tx, id)?;
        if self.shift(tx, &mut d, DeployMove::Withdraw, why)? {
            Self::tell(tx, &d, false)
        } else if matches!(d.state, DeploymentState::InProgress | DeploymentState::Paused) {
            self.back(tx, &mut d, why).map(|_| ())
        } else {
            Ok(())
        }
    }
}

fn on_turn(tx: &mut Tx, p: &Value) -> Result<(), Fault> {
    let place: Scope = serde_json::from_value(p["place"].clone())?;
    let Some(mut s) = Site::of(tx, &place, p["target"].as_str().unwrap_or_default())? else { return Ok(()) };
    if let Some(id) = p["give_up"].as_str() {
        s.give_up(tx, id, p["why"].as_str().unwrap_or("It was cancelled."))?;
    }
    if let Some(run) = p["ended"].as_str().map(|r| tx.get::<Run>(&r.to_owned())).transpose()?.flatten()
        && let Some(part) = &run.deploys
    {
        let mut d = load(tx, &part.deployment)?;
        // One that was given up on ends too, and no longer matters.
        if d.doing.as_ref() == Some(&run.id) {
            let ok = run.state == RunState::Succeeded;
            let why = if ok { String::new() } else { what_failed(tx, &run)? };
            s.part_ended(tx, &mut d, ok, &why)?;
        }
    }
    s.go(tx)
}

/// What the step that failed said, which tells more than its name does.
fn what_failed(v: &View, run: &Run) -> Result<String, Fault> {
    let steps = v.list::<StepRun>(&(&run.id,), None, usize::MAX)?.items;
    let said = steps.into_iter().filter(|s| s.state == StepState::Failed).map(|s| s.note).find(|n| !n.is_empty());
    Ok(said.unwrap_or_else(|| run.note.clone()))
}

/// Whether this run may be given what belongs to a target (WF-17).
pub(crate) fn may_use(v: &View, run: &Run) -> Result<Option<Target>, Fault> {
    let Some(p) = &run.deploys else { return Ok(None) };
    let Some(d) = v.get::<Deployment>(&p.deployment)? else { return Ok(None) };
    if !Rule::from(d.state).is_under_way() || d.doing.as_ref() != Some(&run.id) {
        return Ok(None);
    }
    v.get::<Target>(&(d.place.0.clone(), d.target))
}
/// Whether something that runs now, or could be gone back to, came from this run, so that its files
/// are still needed.
pub(crate) fn needs_files_of(v: &View, run: &Run) -> Result<bool, Fault> {
    for s in v.list::<StepRun>(&(&run.id,), None, usize::MAX)?.items {
        let Some(d) = s.deployment.as_ref().map(|d| v.get::<Deployment>(d)).transpose()?.flatten() else { continue };
        if d.state == DeploymentState::Live
            || !matches!(d.state, DeploymentState::Replaced) && !Rule::from(d.state).is_final()
        {
            return Ok(true);
        }
        // The one before what is live now.
        let t = v.get::<Target>(&(d.place.0.clone(), d.target.clone()))?;
        for id in [t.as_ref().and_then(|t| t.live.clone()), t.and_then(|t| t.busy)].into_iter().flatten() {
            if v.get::<Deployment>(&id)?.is_some_and(|l| l.previous.as_ref() == Some(&d.id)) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn is_name(n: &str) -> bool {
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    n.starts_with(|c: char| c.is_ascii_lowercase()) && n.len() <= 40 && n.chars().all(fits)
}

operation!(SetTarget: SetIn => Target, "targets.set", "Save target", "Adds somewhere to deploy to, such as production, or changes who approves deployments to it and which branches they can come from.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TargetSetIn")]
pub struct SetIn {
    /// `org`, or the team or repository whose workflows deploy to it.
    pub place: Scope,
    /// In small letters, such as `production`.
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub policy: Policy,
}
impl Command for SetTarget {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Target, Fault> {
        tx.require(&i.place, Level::Manage)?;
        if !is_name(&i.name) {
            return Err(Fault::invalid("Name it with small letters, digits and -, such as production."));
        }
        if i.url.as_ref().is_some_and(|u| !u.starts_with("https://") && !u.starts_with("http://")) {
            return Err(Fault::invalid("Its address begins with https://."));
        }
        let p = &i.policy;
        if p.approvals > 10 || (!p.approvers.is_empty() && p.approvals > p.approvers.len() as u64) {
            return Err(Fault::invalid("There are fewer people who can approve than approvals needed."));
        }
        for m in &p.approvers {
            if !tx.get::<Member>(m)?.is_some_and(|m| m.active && m.kind == MemberKind::Person) {
                return Err(Fault::invalid("Only people of this organization can approve deployments."));
            }
        }
        let old = tx.get::<Target>(&(i.place.0.clone(), i.name.clone()))?;
        let (live, busy) = old.as_ref().map(|t| (t.live.clone(), t.busy.clone())).unwrap_or_default();
        let id = old.as_ref().map(|t| t.id.clone()).filter(|id| !id.is_empty()).unwrap_or_else(|| tx.new_id());
        let note = old.map(|t| t.note).unwrap_or_default();
        let t = Target { id, place: i.place, name: i.name, url: i.url, policy: i.policy, live, busy, note };
        tx.put(&t)?;
        tx.emit(&t.place, &target_subject(&t), &TargetSet { target: t.name.clone() })?;
        // Fewer approvals can be enough for one that waits for them.
        let place = t.place.clone();
        if let Some(id) = &t.busy {
            let mut d = load(tx, id)?;
            tx.as_system(WHY, |tx| Site { t: t.clone() }.shift(tx, &mut d, DeployMove::Approve, ""))?;
        }
        let now = tx.now();
        ring(tx, &place, json!({ "place": place, "target": t.name }), now)?;
        Ok(t)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichTarget {
    pub place: Scope,
    pub name: String,
}
operation!(RemoveTarget: WhichTarget => Target, "targets.remove", "Remove target", "Removes a target with its secrets. What runs there goes on, and its history is kept.", DESTRUCTIVE);
impl Command for RemoveTarget {
    fn run(tx: &mut Tx, i: WhichTarget) -> Result<Target, Fault> {
        tx.require(&i.place, Level::Manage)?;
        let t = tx.get::<Target>(&(i.place.0, i.name))?.ok_or_else(|| Fault::not_found("such target"))?;
        let waits = !tx.by::<Deployment>("line", &(&t.place.0, &t.name), None, 1)?.items.is_empty();
        if t.busy.is_some() || waits {
            return Err(Fault::conflict("A deployment to it has not ended. Withdraw it or wait for it first."));
        }
        crate::secrets::remove_of(tx, &t.place, &t.name)?;
        tx.remove(&t)?;
        tx.emit(&t.place, &target_subject(&t), &TargetRemoved { target: t.name.clone() })?;
        Ok(t)
    }
}

operation!(Targets: TargetsIn => TargetsOut, "targets.list", "Targets", "Where a place deploys to: what is live on each, what is on its way, and what waits. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TargetsIn {
    #[serde(default)]
    pub place: Option<Scope>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TargetsOut {
    pub targets: Vec<TargetNow>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TargetNow {
    pub target: Target,
    pub live: Option<Deployment>,
    pub busy: Option<Deployment>,
    pub waiting: Vec<Deployment>,
}
impl Query for Targets {
    fn run(v: &View, i: TargetsIn) -> Result<TargetsOut, Fault> {
        let mut targets = Vec::new();
        let of_places = match &i.place {
            Some(p) => {
                v.require(p, Level::Read)?;
                v.list::<Target>(&(&p.0,), None, usize::MAX)?
            }
            None => v.list::<Target>(&(), None, usize::MAX)?,
        };
        for t in of_places.items {
            let of = |id: &Option<String>| id.as_ref().map(|d| v.get::<Deployment>(d)).transpose().map(Option::flatten);
            targets.push(TargetNow {
                live: of(&t.live)?,
                busy: of(&t.busy)?,
                waiting: v.by("line", &(&t.place.0, &t.name), None, 50)?.items,
                target: t,
            });
        }
        Ok(TargetsOut { targets })
    }
}
operation!(List: ListIn => Page<Deployment>, "deployments.list", "Deployments", "The deployments to a target, newest first.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentsIn")]
pub struct ListIn {
    pub place: Scope,
    pub target: String,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Deployment>, Fault> {
        v.require(&i.place, Level::Read)?;
        v.by("target", &(&i.place.0, &i.target), i.after.as_deref(), 50)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDeployment {
    pub deployment: String,
}
operation!(Get: WhichDeployment => Detail, "deployments.get", "Deployment", "One deployment: what it changes, how far it is, who approved it, and what it would go back to.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentDetail")]
pub struct Detail {
    pub deployment: Deployment,
    /// What it would go back to.
    pub previous: Option<Deployment>,
    /// The commits that it brings, newest first, since the version that was live before. Empty for
    /// those who cannot read the code.
    pub commits: Vec<String>,
    /// The pull requests those commits came from, and the tickets that they closed (CI-13).
    pub brings: Vec<Brought>,
    /// Commits of the live version that it does not have, so that it would undo them.
    pub undoes: Vec<String>,
    pub approvals_needed: u64,
    pub can_approve: bool,
}
impl Query for Get {
    fn run(v: &View, i: WhichDeployment) -> Result<Detail, Fault> {
        detail(v, load(v, &i.deployment)?)
    }
}
pub fn detail(v: &View, d: Deployment) -> Result<Detail, Fault> {
    let t = v.get::<Target>(&(d.place.0.clone(), d.target.clone()))?;
    // Before it began, what it would replace is what is live now.
    let before = if d.began_at.is_some() { d.previous.clone() } else { t.as_ref().and_then(|t| t.live.clone()) };
    let previous = before.map(|p| v.get::<Deployment>(&p)).transpose()?.flatten();
    let (mut commits, mut brings, mut undoes) = (Vec::new(), Vec::new(), Vec::new());
    let c = &d.contents;
    if v.level(&Scope::repo(&c.repo))? >= Level::Read
        && let Ok(code) = v.service::<Repositories>()
    {
        let old = previous.as_ref().map(|p| &p.contents).filter(|p| p.repo == c.repo).map(|p| p.commit.as_str());
        commits = code.0.between(v, &c.repo, old, &c.commit)?;
        brings = code.0.brought(v, &c.repo, &commits)?;
        if let Some(old) = old {
            undoes = code.0.between(v, &c.repo, Some(&c.commit), old)?;
        }
    }
    let can_approve = t.as_ref().is_some_and(|t| offer(v, t, &d).is_ok());
    Ok(Detail {
        approvals_needed: t.map_or(0, |t| t.policy.approvals),
        deployment: d,
        previous,
        commits,
        brings,
        undoes,
        can_approve,
    })
}

fn may_approve(v: &View, t: &Target, d: &Deployment) -> Result<(), Fault> {
    if !v.actor().in_person {
        let why = "A person has to approve deployments, signed in themselves.";
        return Err(Fault::refuse(RefusalCode::NeedsPerson, why));
    }
    names(v, t, d)
}
/// Whether to offer it to them. They can still confirm that it is them when they approve it.
fn offer(v: &View, t: &Target, d: &Deployment) -> Result<(), Fault> {
    if !v.get::<Member>(&v.actor().member)?.is_some_and(|m| m.is_active_person()) {
        return Err(Fault::needs_person());
    }
    names(v, t, d)
}
/// Refuses unless its target lets this member approve it.
fn names(v: &View, t: &Target, d: &Deployment) -> Result<(), Fault> {
    let me = v.actor();
    if t.policy.approvers.is_empty() {
        v.require(&t.place, Level::Manage)?;
    } else if !t.policy.approvers.contains(&me.member) {
        return Err(Fault::refuse(RefusalCode::Forbidden, format!("Only the approvers of {} can do this.", t.name)));
    }
    if !t.policy.own && d.asked_by.member == me.member {
        let why = "You asked for this deployment, so someone else has to approve it.";
        return Err(Fault::refuse(RefusalCode::Forbidden, why));
    }
    Ok(())
}
/// The deployments that wait for them to approve, where they have not said anything yet.
pub fn to_approve(v: &View) -> Result<Vec<Deployment>, Fault> {
    let mut all = Vec::new();
    for t in v.list::<Target>(&(), None, usize::MAX)?.items {
        // The one that waits for approval has the target to itself.
        let Some(d) = t.busy.as_ref().map(|d| v.get::<Deployment>(d)).transpose()?.flatten() else { continue };
        let is_said = d.approvals.iter().any(|a| a.by.member == v.actor().member);
        if d.state == DeploymentState::Approval && !is_said && offer(v, &t, &d).is_ok() {
            all.push(d);
        }
    }
    Ok(all)
}
/// A deployment to production that failed and that nobody has settled.
pub struct Trouble {
    pub deployment: Deployment,
    pub since: u64,
    pub can_go_back: bool,
}
/// Those in the places that whoever asks manages: paused because something failed, or ended so that it
/// is not certain what runs. The second is over once another one is live there.
pub fn in_trouble(v: &View) -> Result<Vec<Trouble>, Fault> {
    let mut all = Vec::new();
    for t in v.list::<Target>(&(), None, usize::MAX)?.items {
        if !t.is_production() || v.level(&t.place)? < Level::Manage {
            continue;
        }
        let busy = t.busy.as_ref().map(|d| v.get::<Deployment>(d)).transpose()?.flatten();
        let (found, since) = match busy {
            Some(d) if d.failed_at.is_some() => {
                let at = d.failed_at.unwrap_or(d.created_at);
                (d, at)
            }
            // The next one is on its way, so someone is at it.
            Some(_) => continue,
            None if t.note.is_empty() => continue,
            None => {
                let latest = v.by::<Deployment>("target", &(&t.place.0, &t.name), None, LOOK_BACK)?.items;
                let Some(d) = latest.into_iter().find(|d| d.state == DeploymentState::Failed) else { continue };
                let at = d.ended_at.unwrap_or(d.created_at);
                (d, at)
            }
        };
        let can_go_back = found.state == DeploymentState::Paused && Site { t }.facts(v, &found)?.can_return;
        all.push(Trouble { deployment: found, since, can_go_back });
    }
    Ok(all)
}
/// Whether the reader can roll it back now: it is what people have or get, and there was one before it.
pub(crate) fn can_go_back(v: &View, t: &Target, d: &Deployment) -> Result<bool, Fault> {
    let is_out = match &t.busy {
        Some(b) => *b == d.id,
        None => t.live.as_ref() == Some(&d.id),
    };
    Ok(is_out && Site { t: t.clone() }.facts(v, d)?.can_return && v.level(&d.place)? >= Level::Manage)
}
/// The members that its target names to approve it, none if everyone who manages the place can, and
/// who cannot because they asked for it.
pub fn approvers(v: &View, d: &Deployment) -> Result<(Vec<String>, Option<String>), Fault> {
    let policy = v.get::<Target>(&(d.place.0.clone(), d.target.clone()))?.map(|t| t.policy).unwrap_or_default();
    Ok((policy.approvers, (!policy.own).then(|| d.asked_by.member.clone())))
}
/// For each target, the first deployment that brought this commit there, or the one that is to. The
/// commit has been on the branch since `since`.
pub fn bringing(v: &View, repo: &str, commit: &str, since: u64) -> Result<Vec<Deployment>, Fault> {
    let Ok(code) = v.service::<Repositories>() else { return Ok(Vec::new()) };
    if v.level(&Scope::repo(repo))? < Level::Read {
        return Ok(Vec::new());
    }
    let mut all = Vec::new();
    for t in v.list::<Target>(&(), None, usize::MAX)?.items {
        let mut first: Option<Deployment> = None;
        // From the newest back.
        for d in v.by::<Deployment>("target", &(&t.place.0, &t.name), None, LOOK_BACK)?.items {
            if d.created_at < since {
                break;
            }
            // An older one that went live counts before a newer one, and a newer one that may still
            // go live before an older one that did not.
            let is_nearer = d.live_at.is_some()
                || first
                    .as_ref()
                    .is_none_or(|f| f.live_at.is_none() && rules::deploy::Deployment::from(f.state).is_final());
            if d.contents.repo == repo
                && is_nearer
                && code.0.between(v, repo, Some(&d.contents.commit), commit)?.is_empty()
            {
                first = Some(d);
            }
        }
        all.extend(first);
    }
    Ok(all)
}
/// Changes one deployment as whoever asks, after `may` agreed.
fn change(
    tx: &mut Tx,
    id: &str,
    may: impl FnOnce(&View, &Target, &Deployment) -> Result<(), Fault>,
    how: impl FnOnce(&mut Tx, &mut Site, &mut Deployment) -> Result<(), Fault>,
) -> Result<Deployment, Fault> {
    let mut d = load(tx, id)?;
    let gone = || Fault::conflict("Its target was removed.");
    let mut s = Site::of(tx, &d.place, &d.target)?.ok_or_else(gone)?;
    may(tx, &s.t, &d)?;
    tx.as_system(WHY, |tx| {
        how(tx, &mut s, &mut d)?;
        turn(tx, &s.t, None, None)?;
        load(tx, id)
    })
}
fn manage(v: &View, t: &Target, _: &Deployment) -> Result<(), Fault> {
    v.require(&t.place, Level::Manage).map(|_| ())
}
fn cannot(what: &str, d: &Deployment) -> Fault {
    let state = json!(d.state).as_str().unwrap_or_default().replace('_', " ");
    Fault::conflict(format!("It cannot be {what} now, because it is {state}."))
}

operation!(Approve: ApproveIn => Deployment, "deployments.approve", "Approve deployment", "Approves or refuses exactly this deployment: its version, its target, and the parts it goes out in.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentApproveIn")]
pub struct ApproveIn {
    pub deployment: String,
    /// The commit you looked at. Refused if the deployment is of another one.
    pub commit: String,
    pub approve: bool,
    #[serde(default)]
    pub why: String,
}
impl Command for Approve {
    fn run(tx: &mut Tx, i: ApproveIn) -> Result<Deployment, Fault> {
        let me = tx.actor().author();
        change(tx, &i.deployment, may_approve, |tx, s, d| {
            if d.contents.commit != i.commit {
                return Err(Fault::conflict("This deployment is of another version. Look at it again."));
            }
            if d.state != DeploymentState::Approval {
                return Err(cannot("approved", d));
            }
            let why = i.why.trim().to_owned();
            d.approvals.retain(|a| a.by.member != me.member);
            d.approvals.push(Approval { by: me, at: tx.now(), approved: i.approve, why });
            if !i.approve {
                s.shift(tx, d, DeployMove::Refuse, "It was refused.")?;
                return Site::tell(tx, d, false);
            }
            if !s.shift(tx, d, DeployMove::Approve, "")? {
                let left = s.t.policy.approvals - d.approvals.iter().filter(|a| a.approved).count() as u64;
                d.note = if left == 1 {
                    "Waiting for 1 more approval.".into()
                } else {
                    format!("Waiting for {left} more approvals.")
                };
                went_on(tx, d)?;
            }
            Ok(())
        })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeploymentWhy {
    pub deployment: String,
    pub why: String,
}
operation!(First: DeploymentWhy => Deployment, "deployments.put_first", "Put deployment first", "Puts an urgent deployment ahead of the others that wait. One that waits for approval steps back in line.");
impl Command for First {
    fn run(tx: &mut Tx, i: DeploymentWhy) -> Result<Deployment, Fault> {
        if i.why.trim().is_empty() {
            return Err(Fault::invalid("Say why it is urgent."));
        }
        change(tx, &i.deployment, manage, |tx, s, d| {
            if d.state != DeploymentState::Waiting {
                return Err(cannot("put first", d));
            }
            d.urgent = true;
            d.note = format!("Urgent: {}", crate::expr::cut(i.why.trim(), 300));
            went_on(tx, d)?;
            if let Some(b) = s.t.busy.clone() {
                let mut b = load(tx, &b)?;
                s.shift(tx, &mut b, DeployMove::GiveWay, "An urgent deployment goes first.")?;
            }
            Ok(())
        })
    }
}
operation!(PauseIt: DeploymentWhy => Deployment, "deployments.pause", "Pause deployment", "Stops a deployment from going further. The part that has begun is finished.");
impl Command for PauseIt {
    fn run(tx: &mut Tx, i: DeploymentWhy) -> Result<Deployment, Fault> {
        change(tx, &i.deployment, manage, |tx, s, d| {
            let note =
                if i.why.trim().is_empty() { "Paused by hand.".into() } else { format!("Paused: {}", i.why.trim()) };
            if s.shift(tx, d, DeployMove::Pause, &note)? { Ok(()) } else { Err(cannot("paused", d)) }
        })
    }
}
operation!(ResumeIt: WhichDeployment => Deployment, "deployments.resume", "Resume deployment", "Lets a paused deployment go on. If it was paused because something failed, that is tried again.");
impl Command for ResumeIt {
    fn run(tx: &mut Tx, i: WhichDeployment) -> Result<Deployment, Fault> {
        change(tx, &i.deployment, manage, |tx, s, d| {
            if !s.shift(tx, d, DeployMove::Resume, "")? {
                return Err(cannot("resumed", d));
            }
            // Its last part may have ended while it was paused.
            if d.done >= d.parts.len() as u64 { s.finish(tx, d) } else { Ok(()) }
        })
    }
}
operation!(Promote: WhichDeployment => Deployment, "deployments.promote", "Promote deployment", "Goes on to everyone now, without the parts and the waiting between.");
impl Command for Promote {
    fn run(tx: &mut Tx, i: WhichDeployment) -> Result<Deployment, Fault> {
        change(tx, &i.deployment, manage, |tx, _, d| {
            let done = usize::try_from(d.done).unwrap_or(usize::MAX);
            let waits = d.doing.is_none() && d.not_before.is_some();
            if d.state != DeploymentState::InProgress || (done + 1 >= d.parts.len() && !waits) {
                return Err(cannot("promoted", d));
            }
            // The part that has begun is finished and checked. After it comes the last one.
            let begun = d.doing.is_some() || d.next == Phase::Health;
            d.parts.truncate(done + usize::from(begun));
            if d.parts.last() != Some(&100) {
                d.parts.push(100);
            }
            (d.not_before, d.hurried) = (None, true);
            went_on(tx, d)
        })
    }
}
operation!(RollBack: DeploymentWhy => Deployment, "deployments.roll_back", "Roll back deployment", "Restores the version that was live before this deployment.");
impl Command for RollBack {
    fn run(tx: &mut Tx, i: DeploymentWhy) -> Result<Deployment, Fault> {
        change(tx, &i.deployment, manage, |tx, s, d| {
            if s.t.busy.as_ref().is_some_and(|b| *b != d.id) {
                return Err(Fault::conflict(
                    "Another deployment to this target is on its way. Roll that one back, or wait for it.",
                ));
            }
            let can = s.facts(tx, d)?.can_return;
            let why = if i.why.trim().is_empty() {
                "Rolled back by hand.".into()
            } else {
                format!("Rolled back: {}", i.why.trim())
            };
            // Asking for it never turns into giving up on what runs.
            if !can {
                return Err(Fault::conflict(
                    "There is no earlier version to go back to. Deploy a repaired one instead.",
                ));
            }
            d.taken_back_by = Some(tx.actor().author());
            if s.back(tx, d, &why)? { Ok(()) } else { Err(cannot("rolled back", d)) }
        })
    }
}
operation!(Withdraw: WhichDeployment => Deployment, "deployments.withdraw", "Withdraw deployment", "Takes a deployment that has not begun out of the line.");
impl Command for Withdraw {
    fn run(tx: &mut Tx, i: WhichDeployment) -> Result<Deployment, Fault> {
        change(tx, &i.deployment, manage, |tx, s, d| {
            if !s.shift(tx, d, DeployMove::Withdraw, "It was withdrawn.")? {
                return Err(cannot("withdrawn", d));
            }
            Site::tell(tx, d, false)
        })
    }
}
operation!(Health: HealthIn => Deployment, "deployments.report", "Report health", "Tells a deployment that is on its way or live whether it is healthy, for services that watch it. If it is not, it is paused or rolled back, as its workflow says.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentHealthIn")]
pub struct HealthIn {
    pub deployment: String,
    pub healthy: bool,
    /// What is wrong.
    #[serde(default)]
    pub note: String,
}
impl Command for Health {
    fn run(tx: &mut Tx, i: HealthIn) -> Result<Deployment, Fault> {
        let may = |v: &View, t: &Target, _: &Deployment| v.require(&t.place, Level::Write).map(|_| ());
        change(tx, &i.deployment, may, |tx, s, d| {
            let watched =
                matches!(d.state, DeploymentState::InProgress | DeploymentState::Paused | DeploymentState::Live);
            if i.healthy || !watched {
                return Ok(());
            }
            let steps = engine::version(tx, &d.workflow, d.version)?.definition.steps;
            let deploy = usize::try_from(d.at).ok().and_then(|at| steps.into_iter().nth(at)).and_then(|s| s.deploy);
            let why =
                format!("Reported as not healthy: {}", if i.note.is_empty() { "no reason given" } else { &i.note });
            if d.state == DeploymentState::Live && !s.facts(tx, d)?.can_return {
                d.note = why;
                return went_on(tx, d);
            }
            s.unhealthy(tx, d, deploy.unwrap_or_default().if_unhealthy, &why)
        })
    }
}

/// The values that commands of a deployment read from the steps before it.
pub(crate) fn given(v: &View, p: &PartOf) -> Result<(String, Value), Fault> {
    let d = load(v, &p.from)?;
    Ok((d.run, d.given))
}
