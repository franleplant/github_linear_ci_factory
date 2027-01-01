//! Looking again whether a goal is reached, once the day has come on which that can be told (PLAN-6). Work is
//! often done long before its result shows, so "too early to say" is an answer, and it has a day.
//!
//! On that day whoever leads the goal is asked again, by `crates/app`, which also has an agent look it up if one
//! was named. What it found is read from its run, by those who may know it.

use crate::dates;
use crate::operation;
use crate::projects::{Project, place};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The longest text that says what to look at.
const LONGEST: usize = 2000;

/// The day on which someone looks again whether a goal is reached. There is one for each project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LookAgain {
    pub project: String,
    /// `YYYY-MM-DD`.
    pub on: String,
    /// When that day begins.
    pub at: u64,
    /// What should be true then.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub what: String,
    /// The agent that looks it up on that day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    pub by: Author,
    pub set_at: u64,
    /// The day has come.
    pub due: bool,
    /// The run in which the agent looks it up.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// Why the agent could not begin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_started: Option<String>,
    pub origin: Origin,
}
impl Record for LookAgain {
    const TABLE: &'static str = "project_look_again";
    type Key = String;
    fn key(&self) -> String {
        self.project.clone()
    }
    fn scope(&self) -> Scope {
        place(&self.project)
    }
    fn origins(&self) -> Vec<&Origin> {
        vec![&self.origin]
    }
}
crate::events! {
    LooksAgain "project.looks_again" "Someone chose a day on which to look again whether the goal of a project is reached." { project: String, on: String }
    LookDue "project.look_due" "The day has come to look again whether the goal of a project is reached." { project: String }
}

operation!(Set: LookAgainIn => LookAgain, "projects.look_again", "Look again later", "Says that it is too early to tell whether the goal of a project is reached, and on which day to look again. Until then nobody is asked. On that day whoever leads the project is asked, and an agent that you name looks it up and says what it found. Only a person can do it.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LookAgainIn {
    pub project: String,
    /// `YYYY-MM-DD`, a day after today.
    pub on: String,
    /// What should be true then, such as "Twenty orders came this way". The goal itself, if left out.
    #[serde(default)]
    pub what: String,
    /// An agent that looks it up on that day.
    #[serde(default)]
    pub agent: Option<String>,
}
impl Command for Set {
    fn run(tx: &mut Tx, i: LookAgainIn) -> Result<LookAgain, Fault> {
        let p = tx.get::<Project>(&i.project)?.ok_or_else(|| Fault::not_found("such project"))?;
        tx.require(&p.scope(), Level::Write)?;
        let me = tx.actor().member.clone();
        if !tx.get::<Member>(&me)?.is_some_and(|m| m.is_active_person()) {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "Only a person can say that it is too early to tell. Ask whoever leads the project.",
            ));
        }
        let at = dates::start(dates::parse(&i.on)?);
        if at <= tx.now() {
            return Err(Fault::invalid("Choose a day after today."));
        }
        let what = i.what.trim().to_owned();
        if what.chars().count() > LONGEST {
            return Err(Fault::invalid(format!("Say what should be true then in at most {LONGEST} characters.")));
        }
        if let Some(agent) = &i.agent {
            let there = tx.get::<Member>(agent)?.is_some_and(|m| m.active && m.is_agent());
            if !there {
                return Err(Fault::not_found("such agent"));
            }
        }
        let look = LookAgain {
            project: p.id.clone(),
            at,
            origin: tx.origin(&p.scope(), &[&what], None)?,
            what,
            agent: i.agent,
            by: tx.actor().author(),
            set_at: tx.now(),
            due: false,
            run: None,
            not_started: None,
            on: i.on,
        };
        tx.put(&look)?;
        // Whoever says this was asked with all of it in view, so nobody needs to be asked ticket by ticket.
        if crate::outcome::all_closed(tx, &p)? {
            crate::outcome::settled(tx, &p)?;
        }
        tx.at("tickets.look_again", &p.scope(), json!({ "project": p.id, "at": at }), at)?;
        tx.emit(&p.scope(), &p.subject(), &LooksAgain { project: p.id.clone(), on: look.on.clone() })?;
        Ok(look)
    }
}
pub fn of(v: &View, project: &str) -> Result<Option<LookAgain>, Fault> {
    v.get::<LookAgain>(&project.to_owned())
}
/// The same with what the agent found, for whoever opens the project.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct LookStanding {
    #[serde(flatten)]
    pub look: LookAgain,
    /// How it goes with the agent that looks it up. Absent if there is none, or the day has not come.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub went: Option<Went>,
    /// What the agent says that it found, if you can see all that it read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<String>,
}
/// How it goes with an agent that looks up whether a goal is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "LookWent")]
pub enum Went {
    /// It is still looking.
    Looking,
    /// It said what it found.
    Found,
    /// It is done, and read something that you cannot see, so you are not told what it found.
    Hidden,
    /// It ended without saying what it found.
    Nothing,
    /// It could not start. `not_started` says why.
    NotStarted,
}
/// Finds how it went in the run in which an agent looked, and what it said. Connected in `crates/app`, because tickets
/// do not know what an agent is.
pub struct Found(pub fn(&View, &str, Option<&String>) -> HowItWent);
pub type HowItWent = Result<(Went, Option<String>), Fault>;
pub fn show(v: &View, project: &str) -> Result<Option<LookStanding>, Fault> {
    let Some(look) = of(v, project)? else { return Ok(None) };
    let (went, found) = match &look {
        l if !l.due || l.agent.is_none() => (None, None),
        LookAgain { not_started: Some(_), .. } => (Some(Went::NotStarted), None),
        LookAgain { run: Some(run), agent, .. } => {
            let (went, found) = v.service::<Found>()?.0(v, run, agent.as_ref())?;
            (Some(went), found)
        }
        _ => (Some(Went::Looking), None),
    };
    Ok(Some(LookStanding { look, went, found }))
}
/// Rings when the day begins. One for another day has nothing to do.
pub fn ring(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["project"].as_str().unwrap_or_default().to_owned();
    let look = tx.get::<LookAgain>(&id)?.filter(|l| !l.due && Some(l.at) == payload["at"].as_u64());
    let (Some(mut look), Some(p)) = (look, tx.get::<Project>(&id)?) else { return Ok(()) };
    look.due = true;
    tx.put(&look)?;
    tx.emit(&p.scope(), &p.subject(), &LookDue { project: id })
}
/// The agent began to look it up, or could not.
pub fn began(tx: &mut Tx, mut look: LookAgain, run: Result<String, String>) -> Result<(), Fault> {
    match run {
        Ok(run) => look.run = Some(run),
        Err(why) => look.not_started = Some(why),
    }
    tx.as_system("what came of having an agent look it up", |tx| tx.put(&look))
}
/// A person said whether the goal is reached, so nobody has to look again.
pub(crate) fn answered(tx: &mut Tx, project: &str) -> Result<(), Fault> {
    match of(tx, project)? {
        Some(look) => tx.remove(&look),
        None => Ok(()),
    }
}
