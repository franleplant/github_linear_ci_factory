//! Handing something about a pull request to an agent (PR-14). The request is kept here and told as
//! an event, which the agent's side starts a run for. A new version by that agent answers it.

use crate::model::*;
use crate::ops::Which;
use crate::others::others;
use kernel::record::index;
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub fn register(r: Registry) -> Registry {
    r.command::<HandOver>().command::<TakeBack>().query::<Requests>()
}

/// What the agent should settle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "HandedOver")]
pub enum About {
    /// A comment and the replies to it, by the identifier of the message.
    Comment(String),
    /// What a reviewer asked for.
    Review(u64),
    /// A check that did not pass.
    Check(String),
    /// Evidence that is missing, by the branch rule that asks for it.
    Evidence(String),
    /// It does not go together with its target branch.
    Conflicts,
    /// What a person wants evidence for, and what they said holds instead of what was assumed (PR-19).
    Corrected,
    /// Whatever still waits on the author.
    Everything,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "HandedOverState")]
pub enum Progress {
    Asked,
    /// The agent pushed something since.
    Answered,
    TakenBack,
    /// The pull request was merged or closed first.
    Over,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Handoff {
    pub pull: u64,
    pub repo: String,
    /// The log position it was asked at.
    pub id: u64,
    pub about: About,
    /// The agent that was asked.
    pub to: String,
    pub by: Author,
    /// In the words of whoever asked.
    pub note: String,
    pub origin: Origin,
    /// The last commit at that time.
    pub head: Oid,
    /// Milliseconds since 1970.
    pub at: u64,
    pub state: Progress,
    /// The version that answered it.
    pub version: Option<u64>,
    /// The run in which an agent of Plumbline works on it. Absent for one that works elsewhere, and until it begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// An agent of Plumbline is about to begin on it, and has not read it yet.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub begins: bool,
    /// The run in which that agent had worked on the pull request last before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Why the agent could not begin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_started: Option<String>,
    /// When that run ended without a new version, in milliseconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stopped: Option<u64>,
}
/// After this time without a new version, nobody should count on an agent that works elsewhere.
pub const SILENT: u64 = 24 * 3_600_000;
impl Handoff {
    /// Nobody works on it any more, although it was not answered.
    pub fn is_stuck(&self, now: u64) -> bool {
        let silent = self.run.is_none() && now.saturating_sub(self.at) >= SILENT;
        self.state == Progress::Asked && (self.stopped.is_some() || self.not_started.is_some() || silent)
    }
}
/// What agents were asked about a pull request, oldest first.
pub fn of(v: &View, pull: u64) -> Result<Vec<Handoff>, Fault> {
    Ok(v.list::<Handoff>(&(pull,), None, usize::MAX)?.items)
}
/// An agent began on it in this run, or could not (as the system).
pub fn began(tx: &mut Tx, mut h: Handoff, run: Result<String, String>) -> Result<(), Fault> {
    h.begins = false;
    match run {
        Ok(run) => h.run = Some(run),
        Err(why) => h.not_started = Some(why),
    }
    tx.put(&h)
}
/// A run ended. What it was for and did not answer waits for whoever asked (as the system).
pub fn run_ended(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    for h in tx.by::<Handoff>("run", &(run,), None, usize::MAX)?.items {
        let now = tx.now();
        tx.put(&Handoff { stopped: Some(now), ..h })?;
    }
    Ok(())
}
impl Record for Handoff {
    const TABLE: &'static str = "pull_handoff";
    type Key = (u64, u64);
    fn key(&self) -> Self::Key {
        (self.pull, self.id)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        if self.state != Progress::Asked {
            return vec![];
        }
        let mut all = vec![index("to", (&self.to, self.id)), index("by", (&self.by.member, self.id))];
        all.extend(self.run.iter().filter(|_| self.stopped.is_none()).map(|r| index("run", (r,))));
        all
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HandOverIn {
    pub pull: u64,
    /// The agent to ask.
    pub to: String,
    pub about: About,
    /// Anything it should know.
    #[serde(default)]
    pub note: String,
}
operation!(HandOver: HandOverIn => Handoff, "pulls.hand_over", "Ask an agent", "Asks an agent to settle a comment, what a reviewer asked for, a failed check, missing evidence, or conflicts. An agent of Plumbline begins by itself. What it does comes back as new commits.");
impl Command for HandOver {
    fn run(tx: &mut Tx, i: HandOverIn) -> Result<Handoff, Fault> {
        let p = get(tx, i.pull)?;
        ask(tx, &p, i)
    }
}
/// Asks an agent, for whoever acts, who has to be able to change things here.
pub fn ask(tx: &mut Tx, p: &Pull, i: HandOverIn) -> Result<Handoff, Fault> {
    tx.require(&p.scope(), Level::Write)?;
    if p.state.is_finished() {
        return Err(Fault::conflict("This pull request is finished. Open a new one for further work."));
    }
    let agent = tx.get::<Member>(&i.to)?.ok_or_else(|| Fault::not_found("such member"))?;
    if !agent.is_agent() {
        return Err(Fault::invalid("This is a person. Mention them in a comment instead."));
    }
    if tx.level_for(&Actor::member(&agent.id, "system"), &Scope::repo(&p.from.repo))? < Level::Write {
        return Err(Fault::conflict(format!(
            "{} cannot push to this branch. Give it write access to the repository, or ask another agent.",
            agent.name
        )));
    }
    let same = |h: &Handoff| h.state == Progress::Asked && h.to == i.to && h.about == i.about;
    for mut h in of(tx, p.id)?.into_iter().filter(same) {
        if !h.is_stuck(tx.now()) {
            // It is at work on what was said before, and there is more now.
            if h.about == About::Corrected && h.run.is_some() {
                continue;
            }
            return Err(Fault::conflict(format!("{} has been asked for this and has not answered yet.", agent.name)));
        }
        // Asked once more, that one is over.
        end(tx, &mut h, Progress::TakenBack, None)?;
    }
    keep(tx, p, i, None)
}
/// Keeps what was asked although the agent cannot begin on it, and why, so that whoever asked hears that.
pub fn refused(tx: &mut Tx, p: &Pull, i: HandOverIn, why: String) -> Result<Handoff, Fault> {
    keep(tx, p, i, Some(why))
}
fn keep(tx: &mut Tx, p: &Pull, i: HandOverIn, not_started: Option<String>) -> Result<Handoff, Fault> {
    let h = Handoff {
        pull: p.id,
        repo: p.repo.clone(),
        id: tx.seq(),
        about: i.about,
        to: i.to,
        by: tx.actor().author(),
        origin: tx.origin(&p.scope(), &[&i.note], None)?,
        note: i.note,
        head: p.head,
        at: tx.now(),
        state: Progress::Asked,
        version: None,
        run: None,
        begins: false,
        before: None,
        not_started,
        stopped: None,
    };
    tx.put(&h)?;
    let e = HandedOver { pull: p.id, repo: p.repo.clone(), request: h.id, to: h.to.clone() };
    tx.emit(&p.scope(), &p.subject(), &e)?;
    Ok(h)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TakeBackIn {
    pub pull: u64,
    pub request: u64,
}
operation!(TakeBack: TakeBackIn => Handoff, "pulls.take_back", "Take request back", "Tells an agent that it does not have to settle this any more.");
impl Command for TakeBack {
    fn run(tx: &mut Tx, i: TakeBackIn) -> Result<Handoff, Fault> {
        let p = get(tx, i.pull)?;
        tx.require(&p.scope(), Level::Write)?;
        let mut h = tx.get::<Handoff>(&(p.id, i.request))?.ok_or_else(|| Fault::not_found("such request"))?;
        if h.state != Progress::Asked {
            return Err(Fault::conflict("This request is over already."));
        }
        end(tx, &mut h, Progress::TakenBack, None)?;
        Ok(h)
    }
}
fn end(tx: &mut Tx, h: &mut Handoff, state: Progress, version: Option<u64>) -> Result<(), Fault> {
    (h.state, h.version) = (state, version);
    tx.put(h)?;
    let e = HandoffEnded { pull: h.pull, repo: h.repo.clone(), request: h.id, to: h.to.clone(), state };
    tx.emit(&h.scope(), &subject(h.pull), &e)
}
/// Whether the agent knows what was asked. What it pushes before that is no answer.
fn has_read(v: &View, h: &Handoff) -> Result<bool, Fault> {
    let unread = h.run.as_ref().map_or(Ok(false), |run| (others(v)?.has_unread)(v, run))?;
    Ok(!h.begins && !unread)
}
/// What these reviews asked for is not wanted any more, because whoever wrote them approved, or they were set aside.
pub(crate) fn not_wanted(tx: &mut Tx, pull: u64, reviews: &[u64]) -> Result<(), Fault> {
    for mut h in of(tx, pull)? {
        if h.state == Progress::Asked && matches!(h.about, About::Review(id) if reviews.contains(&id)) {
            end(tx, &mut h, Progress::TakenBack, None)?;
        }
    }
    Ok(())
}
/// Whoever corrected something or wanted evidence took all of it back (as the system).
pub(crate) fn nothing_corrected(tx: &mut Tx, pull: u64) -> Result<(), Fault> {
    for mut h in of(tx, pull)? {
        if h.state == Progress::Asked && h.about == About::Corrected {
            end(tx, &mut h, Progress::TakenBack, None)?;
        }
    }
    Ok(())
}
/// Someone pushed a version, or the pull request is finished (as the system).
pub(crate) fn follow(tx: &mut Tx, p: &Pull, by: &str) -> Result<(), Fault> {
    for mut h in tx.list::<Handoff>(&(p.id,), None, usize::MAX)?.items {
        if h.state == Progress::Asked && p.state.is_finished() {
            end(tx, &mut h, Progress::Over, None)?;
        } else if h.state == Progress::Asked && h.to == by && has_read(tx, &h)? {
            end(tx, &mut h, Progress::Answered, Some(p.versions))?;
        }
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RequestsOut {
    /// Oldest first.
    pub requests: Vec<Handoff>,
}
operation!(Requests: Which => RequestsOut, "pulls.requests", "Requests to agents", "What agents were asked to settle on a pull request, and what came of it.");
impl Query for Requests {
    fn run(v: &View, i: Which) -> Result<RequestsOut, Fault> {
        let p = get(v, i.pull)?;
        Ok(RequestsOut { requests: v.list::<Handoff>(&(p.id,), None, usize::MAX)?.items })
    }
}
