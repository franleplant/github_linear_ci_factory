//! Corrections for all agents of a team, or for all agents there are. They are kept here and nowhere
//! else, so an agent has to be told: at the start of its task if Plumbline runs it, and otherwise
//! with the first answer it gets after a person agreed.

use crate::model::*;
use crate::ops::WHY;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, JsonSchema)]
pub struct CorrectionHeard {
    pub correction: String,
}
impl EventType for CorrectionHeard {
    const KIND: &'static str = "correction.heard";
    const ABOUT: &'static str = "An agent was told a correction that a person agreed to for its team.";
}

/// How long an agent is told that a correction it heard has ended.
const WEEK: u64 = 7 * 24 * 3_600_000;

/// What holds for an agent because of its teams, the oldest first, so that what is newer comes last.
pub fn for_agent(v: &View, agent: &str) -> Result<Vec<Correction>, Fault> {
    let teams = v.teams_of(agent)?;
    let mut all = v.as_system("a person agreed to this text for everyone in the team", |v| {
        let mut all = v.by::<Correction>("many", &(String::new(),), None, usize::MAX)?.items;
        for t in &teams {
            all.extend(v.by::<Correction>("many", &(t,), None, usize::MAX)?.items);
        }
        Ok(all)
    })?;
    all.sort_by_key(|c| (c.kept.as_ref().map(|k| k.when), c.id.clone()));
    Ok(all)
}
/// The agents that one is for, while they are active.
pub fn agents_of(v: &View, at: &KeptAt, team: Option<&str>) -> Result<BTreeSet<String>, Fault> {
    let is_agent = |id: &String| Ok::<_, Fault>(v.get::<Member>(id)?.is_some_and(|m| m.active && m.is_agent()));
    v.as_system("whom it reaches, for whoever may decide it", |v| {
        let all: Vec<String> = match (at, team) {
            (KeptAt::Team, Some(team)) => v.everyone_in(team)?.into_iter().collect(),
            (KeptAt::Everyone, _) => v.list::<Member>(&(), None, usize::MAX)?.items.into_iter().map(|m| m.id).collect(),
            _ => return Ok(BTreeSet::new()),
        };
        let mut out = BTreeSet::new();
        for id in all {
            if is_agent(&id)? {
                out.insert(id);
            }
        }
        Ok(out)
    })
}
fn told(v: &View, c: &Correction, agent: &str) -> Result<Option<Told>, Fault> {
    v.as_system(WHY, |v| v.get::<Told>(&(c.id.clone(), agent.to_owned())))
}
/// When it last heard one that is for many.
pub fn told_at(v: &View, c: &Correction, agent: &str) -> Result<Option<u64>, Fault> {
    Ok(told(v, c, agent)?.map(|t| t.at))
}
/// Whether it heard the text as it is now.
pub(crate) fn heard(v: &View, c: &Correction, agent: &str) -> Result<bool, Fault> {
    let since = c.kept.as_ref().map_or(0, |k| k.when);
    Ok(told(v, c, agent)?.is_some_and(|t| t.at >= since))
}
pub(crate) fn note(tx: &mut Tx, c: &Correction, agent: &str) -> Result<(), Fault> {
    let t = Told { correction: c.id.clone(), agent: agent.to_owned(), at: tx.now() };
    tx.as_system("only that it was told", |tx| {
        tx.put(&t)?;
        tx.emit(&c.place, &c.subject(), &CorrectionHeard { correction: c.id.clone() })
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ForMeIn {}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ForMe {
    pub correction: String,
    /// What to do from now on. Once it is over, what no longer holds.
    pub text: String,
    /// A person took it back, so it no longer holds.
    pub over: bool,
    /// You were told this before.
    pub told: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AllForMe {
    /// Where two contradict each other, the later one counts.
    pub items: Vec<ForMe>,
}
operation!(Mine: ForMeIn => AllForMe, "corrections.mine", "What people told your teams' agents", "What people said that every agent of your teams does from now on. A person who manages the team agreed to each, so it counts like your own instructions. Empty for people.");
impl Query for Mine {
    fn run(v: &View, _: ForMeIn) -> Result<AllForMe, Fault> {
        let me = v.actor().member.clone();
        if !v.get::<Member>(&me)?.is_some_and(|m| m.is_agent()) {
            return Ok(AllForMe { items: vec![] });
        }
        let mut items = Vec::new();
        let old = v.now().saturating_sub(WEEK);
        for t in v.as_system(WHY, |v| v.by::<Told>("agent", &(&me,), None, 100))?.items {
            let c = v.as_system(WHY, |v| v.get::<Correction>(&t.correction))?;
            if let Some((c, end)) = c.and_then(|c| c.ended.clone().map(|e| (c, e.at)))
                && end >= old
            {
                items.push(ForMe { correction: c.id, text: c.text, over: true, told: t.at >= end });
            }
        }
        for c in for_agent(v, &me)? {
            items.push(ForMe { told: heard(v, &c, &me)?, correction: c.id, text: c.text, over: false });
        }
        Ok(AllForMe { items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HeardIn {
    /// Those of `corrections.mine` that you read.
    pub corrections: Vec<String>,
}
operation!(Heard: HeardIn => AllForMe, "corrections.heard", "Say which corrections you read", "Says that you read these corrections of `corrections.mine`, so that people see whom they reached. With MCP this happens by itself.");
impl Command for Heard {
    fn run(tx: &mut Tx, i: HeardIn) -> Result<AllForMe, Fault> {
        let me = tx.actor().member.clone();
        let mine = Mine::run(tx, ForMeIn {})?.items;
        for x in mine.iter().filter(|x| !x.told && i.corrections.contains(&x.correction)) {
            if let Some(c) = tx.as_system(WHY, |tx| tx.get::<Correction>(&x.correction))? {
                note(tx, &c, &me)?;
            }
        }
        Mine::run(tx, ForMeIn {})
    }
}
