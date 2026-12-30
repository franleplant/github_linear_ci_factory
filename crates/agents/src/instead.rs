//! Who decides what an agent needs while the person who answers for it is away (FAC-8, FAC-16, FAC-37). They can
//! let someone else answer for them. If nobody who was asked does anything for a day, those who manage the
//! organization are asked too. Whoever was away can see afterwards what was decided without them (NAV-13).

use crate::at_limit;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use workflows::model::{Run, run_subject};

/// How long only those are asked who answer for the agent.
const PATIENCE: u64 = 24 * 60 * 60_000;
const WHY: &str = "who answers for whom, which those hear whom it concerns";

/// Who someone chose to answer for them at the moment. `crates/app` fills it in.
pub struct Instead(pub fn(&View, &str) -> Result<Option<String>, Fault>);

/// What was decided about work that someone else answers for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "SettledWhat")]
pub enum What {
    GaveMore,
    Ended,
    Told,
    GaveAccess { place: Scope },
    RefusedAccess { place: Scope },
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SettledInstead")]
pub struct Settled {
    pub id: String,
    /// Whoever answers for the agent.
    pub whose: String,
    pub agent: String,
    pub run: Option<String>,
    pub what: What,
    pub by: Author,
    pub at: u64,
}
impl Record for Settled {
    const TABLE: &'static str = "settled_instead";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.whose)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        // The latest first.
        vec![index("whose", (&self.whose, u64::MAX - self.at))]
    }
}

/// Those who are asked, given whoever answers for it. One person who is away is replaced by the one they chose, if
/// that one has the access that it takes. Where a team answers, the others in it are there already.
pub(crate) fn asked(v: &View, direct: &[String], place: &Scope, takes: Level) -> Result<Vec<String>, Fault> {
    let [one] = direct else { return Ok(direct.to_vec()) };
    Ok(vec![chosen(v, one, place, takes)?.unwrap_or_else(|| one.clone())])
}
fn chosen(v: &View, one: &str, place: &Scope, takes: Level) -> Result<Option<String>, Fault> {
    let Some(to) = v.as_system(WHY, |v| (v.service::<Instead>()?.0)(v, one))? else { return Ok(None) };
    Ok((v.level_for(&Actor::member(&to, "web"), place)? >= takes).then_some(to))
}
/// Nobody who was asked decided for so long that others are asked too.
pub(crate) fn is_late(v: &View, since: u64) -> bool {
    v.now().saturating_sub(since) >= PATIENCE
}
/// Those are asked too who manage the organization, if they have the access that it takes.
pub(crate) fn others(v: &View, all: &mut Vec<String>, place: &Scope, takes: Level) -> Result<(), Fault> {
    for m in v.who_manages(&Scope::org())?.into_iter().filter(Member::is_active_person) {
        if !all.contains(&m.id) && v.level_for(&Actor::member(&m.id, "web"), place)? >= takes {
            all.push(m.id);
        }
    }
    Ok(())
}
/// Whether whoever asks answers for the one person who would have to.
pub(crate) fn is_mine(v: &View, direct: &[String], place: &Scope, takes: Level) -> Result<bool, Fault> {
    let me = &v.actor().member;
    let [one] = direct else { return Ok(false) };
    Ok(v.actor().run.is_none() && one != me && chosen(v, one, place, takes)?.as_ref() == Some(me))
}
/// Why it is for whoever asks, if they do not answer for it themselves and it is so because someone is away. In
/// words. `since` is when it was asked.
pub(crate) fn because(
    v: &View,
    direct: &[String],
    place: &Scope,
    takes: Level,
    since: Option<u64>,
) -> Result<Option<String>, Fault> {
    let is_mine = is_mine(v, direct, place, takes)?;
    let late = since.is_some_and(|at| is_late(v, at));
    if direct.is_empty() || direct.contains(&v.actor().member) || !(is_mine || late) {
        return Ok(None);
    }
    let name = match direct {
        [one] => v.as_system(WHY, |v| v.get::<Member>(one))?.map(|m| m.name),
        _ => None,
    };
    let name = name.unwrap_or_else(|| "Whoever answers for it".into());
    Ok(Some(match is_mine {
        true => format!("You decide this for {name}."),
        false => format!("{name} was asked more than a day ago."),
    }))
}
/// Keeps what someone else decided, for the person who would have had to.
pub(crate) fn settled(tx: &mut Tx, direct: &[String], agent: &str, run: Option<&str>, what: What) -> Result<(), Fault> {
    let [one] = direct else { return Ok(()) };
    if *one == tx.actor().member {
        return Ok(());
    }
    let s = Settled {
        id: tx.new_id(),
        whose: one.clone(),
        agent: agent.to_owned(),
        run: run.map(Into::into),
        what,
        by: tx.actor().author(),
        at: tx.now(),
    };
    tx.as_system("they hear what was decided without them", |tx| tx.put(&s))
}
/// What others decided for whoever asks since then, the latest first.
pub fn since(v: &View, since: u64, most: usize) -> Result<(Vec<Settled>, bool), Fault> {
    let all = v.by::<Settled>("whose", &(&v.actor().member,), None, most)?;
    let cut = all.next.is_some() && all.items.last().is_some_and(|s| s.at > since);
    Ok((all.items.into_iter().filter(|s| s.at > since).collect(), cut))
}
/// What it was about, as an object to open and what that is called, for whoever may see it.
pub fn about(v: &View, s: &Settled) -> Result<(String, String), Fault> {
    let agent = v.get::<Member>(&s.agent)?.map_or_else(|| "An agent".into(), |m| m.name);
    Ok(match (&s.what, &s.run) {
        (What::GaveAccess { place } | What::RefusedAccess { place }, _) => {
            let name = v.get::<kernel::access::Place>(&place.0)?.map_or_else(|| "a place".into(), |p| p.name);
            (format!("member:{}", s.agent), format!("{agent}: access to {name}"))
        }
        (_, Some(run)) => {
            let name = v.get::<Run>(run)?.map(|r| at_limit::name_of(&r, &agent));
            (run_subject(run), name.map_or_else(|| agent.clone(), |n| format!("{agent}: {n}")))
        }
        (_, None) => (format!("member:{}", s.agent), agent),
    })
}
