//! All agents of an organization at once, wherever they run (FAC-36), including what Plumbline
//! knows of those that work elsewhere (FAC-4, FAC-21).
//!
//! Nothing here is stored. It is worked out from the tickets, pull requests, runs, questions and
//! messages that there are, as whoever asks, so it never says more than they could look up. What
//! is not recorded is said to be unknown, and never to be nothing. `crates/app` knows the areas
//! that agents work in ([`Areas`]).

use kernel::access::TeamMember;
use kernel::*;
use rules::fleet as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}
pub mod retire;
pub mod steer;
pub mod take_back;

pub fn register(r: Registry) -> Registry {
    r.query::<Roster>()
        .query::<retire::OpenWork>()
        .command::<retire::Retire>()
        .query::<take_back::Made>()
        .command::<take_back::TakeBack>()
        .query::<steer::Cover>()
        .query::<steer::Get>()
        .query::<steer::List>()
        .command::<steer::Steer>()
        .command::<steer::Resume>()
        .command::<steer::Answer>()
        .event::<steer::Begun>()
        .event::<steer::Asked>()
        .event::<steer::Answered>()
        .event::<steer::Ended>()
        .event::<steer::ToldOf>()
        .timer(steer::OVER, steer::over)
}

const MINUTE: u64 = 60_000;
const DAY: u64 = 24 * 60 * MINUTE;
/// Whoever did something this recently is at work, even if no ticket or run says so.
const JUST_NOW: u64 = 10 * MINUTE;
/// An agent that did nothing for this long is pointed out.
const IDLE: u64 = 14 * DAY;
/// Results and cost are counted over this long.
pub const PERIOD: u64 = 28 * DAY;
/// Something that waits for a person this long was left waiting.
const LEFT: u64 = DAY;
/// How much of what an agent is doing is listed.
const SHOWN: usize = 3;
/// How much of what one agent did lately is listed.
const LATELY: usize = 12;
/// How many entries of the log are looked through for what agents did last.
const LOOK: u64 = 1000;
const STEP: usize = 200;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RosterState {
    /// It has work that goes on now, or did something in the last ten minutes.
    Working,
    /// All it has waits for someone or something else.
    Waiting,
    /// It holds a ticket, and nothing was heard from it for hours.
    Silent,
    /// It has nothing to do that is recorded here.
    Idle,
    /// It can do nothing in Plumbline.
    Paused,
    /// It works elsewhere, and nothing it did is recorded here.
    Unknown,
}
/// Something an agent has to do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RosterWork")]
pub struct Work {
    /// The object, such as `ticket:k3f9`.
    pub about: String,
    pub title: Option<String>,
    /// How it stands, in one sentence.
    pub what: String,
    /// It goes on now. Otherwise it waits.
    pub goes_on: bool,
    /// Nothing was heard from the agent for hours, although it holds this.
    #[serde(default)]
    pub silent: bool,
    /// It cannot go on until something outside it is settled, such as money that is used up.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held: bool,
    /// Milliseconds since 1970.
    pub since: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RosterLast")]
pub struct Last {
    /// Milliseconds since 1970.
    pub at: u64,
    /// What it did something to.
    pub about: String,
}
/// What came of an agent's work in the last 28 days, as far as you can read it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RosterRecord")]
pub struct Record {
    /// Pull requests that merged and were not taken back.
    pub merged: u64,
    pub reverted: u64,
    /// Pull requests that were closed without merging.
    pub abandoned: u64,
    /// Tickets assigned to it that were finished.
    pub tickets: u64,
}
impl Record {
    fn results(&self) -> u64 {
        self.merged + self.tickets
    }
}
/// What became of a piece of work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "RosterBecame")]
pub enum Became {
    /// It is not over: a task goes on, or a pull request is open.
    Open,
    Merged,
    /// It was merged, and taken back later.
    Reverted,
    /// A pull request that was closed without merging, or a ticket that was called off.
    Dropped,
    /// A ticket is finished, or the agent says that it did its task. That is no proof.
    Done,
    /// The agent says that it did a part of its task.
    Partly,
    /// The agent says that it could not do its task, or the task broke off.
    Failed,
    /// Someone stopped the task.
    Stopped,
    /// It had a ticket and left it unfinished.
    Left,
}
/// A piece of work of an agent, and what came of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RosterDid")]
pub struct Did {
    /// The pull request, the ticket or the run, such as `pull:12`.
    pub about: String,
    pub title: String,
    pub became: Became,
    /// What the agent said came of its task, in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// What the task cost, in millionths of a dollar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<u64>,
    /// When it ended, or began if it goes on. Milliseconds since 1970.
    pub at: u64,
    /// Someone says that this change brought a fault.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub brought: bool,
    /// The pull request that is to take this merged change back, such as `pull:12`. It is not merged yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub undone_in: Option<String>,
}
/// Something worth a look.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RosterNote {
    /// These have nearly the same instructions, for the same places.
    Same(Vec<String>),
    /// It did nothing for two weeks or more.
    Idle,
    /// Its results cost more than three times what is usual here, or it cost that much without any.
    Costly,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Rostered {
    pub member: Member,
    /// What it is for. Absent if nobody said so.
    pub purpose: Option<String>,
    /// The teams it is in.
    pub teams: Vec<String>,
    /// Plumbline does not run it.
    pub outside: bool,
    pub state: RosterState,
    /// What it is doing or waiting for, what goes on first. At most three.
    pub work: Vec<Work>,
    /// How much more there is.
    pub more: usize,
    /// The last thing it did that you can see. Absent if that is not known.
    pub last: Option<Last>,
    /// When its program last connected to Plumbline, to within five minutes, if it works elsewhere. Whether it
    /// still runs cannot be known here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connected: Option<u64>,
    /// In the last 28 days, in millionths of a dollar. Absent if it is not known, as with agents
    /// that work elsewhere.
    pub cost: Option<u64>,
    pub record: Record,
    pub notes: Vec<RosterNote>,
    /// Its latest work in the last 28 days and what came of it, the newest first. Only if you ask for one
    /// `agent`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lately: Vec<Did>,
}
/// Someone with more agents than they keep up with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct BehindSponsor {
    pub sponsor: Subject,
    pub agents: usize,
    /// Questions and flags of these agents that have waited for more than a day.
    pub waiting: Vec<String>,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct RosterIn {
    /// Only agents in this team, or that it answers for.
    #[serde(default)]
    pub team: Option<String>,
    /// Only agents that this member answers for.
    #[serde(default)]
    pub sponsor: Option<String>,
    #[serde(default)]
    pub state: Option<RosterState>,
    /// Only this agent, also if it is retired, with its latest work and what came of it.
    #[serde(default)]
    pub agent: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RosterOut {
    /// By name.
    pub agents: Vec<Rostered>,
    /// People and teams who answer for more agents than they keep up with.
    pub behind: Vec<BehindSponsor>,
}

/// What the areas know of one agent, as far as whoever asks can read it.
pub struct Known {
    pub purpose: Option<String>,
    /// What it is told, where Plumbline runs it.
    pub instructions: Option<String>,
    /// The places it is for.
    pub places: BTreeSet<String>,
    pub work: Vec<Work>,
    pub last: Option<Last>,
    pub cost: Option<u64>,
    pub record: Record,
}
/// Something of an agent's that waits for a person.
pub struct Waits {
    pub about: String,
    pub agents: BTreeSet<String>,
    pub since: u64,
}
/// The areas that agents work in. `crates/app` fills it in.
pub struct Areas {
    /// What is known of an agent, with results and cost from a time on.
    pub known: fn(&View, &Member, u64) -> Result<Known, Fault>,
    /// The latest work of an agent since a time and what came of it, the newest first.
    pub lately: fn(&View, &Member, u64) -> Result<Vec<Did>, Fault>,
    /// Questions and flags that wait for a person.
    pub waits: fn(&View) -> Result<Vec<Waits>, Fault>,
    /// Everything that an agent has open.
    pub open: fn(&View, &Member) -> Result<Vec<retire::Left>, Fault>,
    /// A place where something it does is under an emergency stop.
    pub stopped: fn(&View, &Member) -> Result<Option<Scope>, Fault>,
    /// Ends what an agent does, and leaves its work to someone else, or to nobody.
    pub hand_over: fn(&mut Tx, &Member, Option<&Member>) -> Result<(), Fault>,
}

pub struct Roster;
impl Operation for Roster {
    const NAME: &'static str = "fleet.roster";
    const TITLE: &'static str = "All agents";
    const ABOUT: &'static str = "Every agent there is, wherever it runs: what it is for, who answers for it, what it is doing now, what it did last, what it cost, and what came of its work. It points out agents that do the same, that do nothing, or that cost much, and who answers for more agents than they keep up with.";
    type In = RosterIn;
    type Out = RosterOut;
}
impl Query for Roster {
    fn run(v: &View, i: RosterIn) -> Result<RosterOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let areas = v.service::<Areas>()?;
        let now = v.now();
        let mut recent = recent(v)?;
        let mut all = Vec::new();
        for member in v.list::<Member>(&(), None, usize::MAX)?.items {
            let is_meant = i.agent.as_ref() == Some(&member.id);
            if !member.is_agent() || !(member.active || is_meant) {
                continue;
            }
            let mut known = (areas.known)(v, &member, now.saturating_sub(PERIOD))?;
            let last = [known.last.take(), recent.remove(&member.id)].into_iter().flatten().max_by_key(|l| l.at);
            known.work.sort_by_key(|w| (!w.goes_on, w.since));
            let outside = known.instructions.is_none();
            let here = v.as_system("when an agent connected is for all who can see it", |v| {
                v.get::<kernel::access::Here>(&member.id)
            })?;
            let teams = v.by::<TeamMember>("member", &(&member.id,), None, usize::MAX)?.items;
            let mut lately = if is_meant { (areas.lately)(v, &member, now.saturating_sub(PERIOD))? } else { vec![] };
            lately.truncate(LATELY);
            let one = Rostered {
                state: state(v.is_paused(&member)?, outside, &known.work, last.as_ref(), now),
                teams: teams.into_iter().map(|t| t.team).collect(),
                purpose: known.purpose.take(),
                outside,
                more: known.work.len().saturating_sub(SHOWN),
                work: known.work.drain(..).take(SHOWN).collect(),
                last,
                connected: here.filter(|_| outside).map(|h| h.at),
                cost: known.cost,
                record: known.record.clone(),
                notes: Vec::new(),
                lately,
                member,
            };
            all.push((one, known));
        }
        point_out(&mut all, now);
        let behind = behind(&all, &(areas.waits)(v)?, now);
        let mut agents: Vec<Rostered> = all.into_iter().map(|(a, _)| a).collect();
        let answers = |a: &Rostered, kind: &str, id: &String| {
            a.member.sponsor.as_ref().is_some_and(|s| s.parts() == (kind, id.as_str()))
        };
        agents.retain(|a| {
            i.team.as_ref().is_none_or(|t| a.teams.contains(t) || answers(a, "team", t))
                && i.sponsor.as_ref().is_none_or(|s| answers(a, "member", s))
                && i.state.is_none_or(|s| a.state == s)
                && i.agent.as_ref().is_none_or(|id| a.member.id == *id)
        });
        agents.sort_by(|a, b| (&a.member.name, &a.member.id).cmp(&(&b.member.name, &b.member.id)));
        Ok(RosterOut { agents, behind })
    }
}

fn state(paused: bool, outside: bool, work: &[Work], last: Option<&Last>, now: u64) -> RosterState {
    match last {
        _ if paused => RosterState::Paused,
        _ if work.iter().any(|w| w.goes_on) => RosterState::Working,
        _ if work.iter().any(|w| w.held) => RosterState::Waiting,
        // Unless that was to ask or hand in what it now waits for.
        Some(l) if l.at.saturating_add(JUST_NOW) > now && !work.iter().any(|w| w.about == l.about) => {
            RosterState::Working
        }
        _ if work.iter().any(|w| !w.silent) => RosterState::Waiting,
        _ if !work.is_empty() => RosterState::Silent,
        None if outside => RosterState::Unknown,
        _ => RosterState::Idle,
    }
}

/// The last thing each member did, as far as the end of the log tells.
fn recent(v: &View) -> Result<BTreeMap<String, Last>, Fault> {
    let end = v.position()?;
    let mut at = end.saturating_sub(LOOK);
    let mut last = BTreeMap::new();
    while at < end {
        let (seen, reached) = v.events(at, STEP)?;
        for h in seen.into_iter().filter(|h| h.actor.route != "system") {
            last.insert(h.actor.member, Last { at: h.at, about: h.event.subject });
        }
        if reached == at {
            break;
        }
        at = reached;
    }
    Ok(last)
}

fn words(text: &str) -> Vec<String> {
    let all: BTreeSet<String> =
        text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    all.into_iter().collect()
}

fn point_out(all: &mut [(Rostered, Known)], now: u64) {
    let told: Vec<Vec<String>> =
        all.iter().map(|(_, k)| words(k.instructions.as_deref().unwrap_or_default())).collect();
    let told: Vec<Vec<&str>> = told.iter().map(|w| w.iter().map(String::as_str).collect()).collect();
    let mut each: Vec<u64> = all
        .iter()
        .filter_map(|(a, _)| a.cost.filter(|c| *c > 0).and_then(|c| c.checked_div(a.record.results())))
        .collect();
    each.sort_unstable();
    let usual = if each.len() < rule::ENOUGH { 0 } else { each[each.len() / 2] };
    let same: Vec<Vec<String>> = (0..all.len())
        .map(|i| {
            let others = (0..all.len()).filter(|&j| {
                let is_there =
                    |s: &BTreeSet<String>, t: &BTreeSet<String>| s == t || s.intersection(t).next().is_some();
                i != j && is_there(&all[i].1.places, &all[j].1.places) && rule::alike(&told[i], &told[j])
            });
            others.map(|j| all[j].0.member.id.clone()).collect()
        })
        .collect();
    for ((a, _), same) in all.iter_mut().zip(same) {
        if !same.is_empty() {
            a.notes.push(RosterNote::Same(same));
        }
        if a.work.is_empty() && a.last.as_ref().is_some_and(|l| l.at.saturating_add(IDLE) <= now) {
            a.notes.push(RosterNote::Idle);
        }
        if a.cost.is_some_and(|c| rule::costs_much(c, a.record.results(), usual)) {
            a.notes.push(RosterNote::Costly);
        }
    }
}

fn behind(all: &[(Rostered, Known)], waits: &[Waits], now: u64) -> Vec<BehindSponsor> {
    let mut found = BTreeMap::<(&str, &str), (Subject, usize, BTreeSet<String>)>::new();
    for (a, _) in all {
        let Some(s) = &a.member.sponsor else { continue };
        let entry = found.entry(s.parts()).or_insert_with(|| (s.clone(), 0, BTreeSet::new()));
        entry.1 += 1;
        let left = waits.iter().filter(|w| w.agents.contains(&a.member.id) && w.since.saturating_add(LEFT) <= now);
        entry.2.extend(left.map(|w| w.about.clone()));
    }
    let mut behind: Vec<BehindSponsor> = found
        .into_values()
        .filter(|(_, _, waiting)| waiting.len() as u64 >= rule::BEHIND)
        .map(|(sponsor, agents, waiting)| BehindSponsor { sponsor, agents, waiting: waiting.into_iter().collect() })
        .collect();
    behind.sort_by_key(|b| std::cmp::Reverse(b.waiting.len()));
    behind
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOLLAR: u64 = 1_000_000;

    fn agent(cost: u64, tickets: u64) -> (Rostered, Known) {
        let member = Member::new("a".into(), "A".into(), MemberKind::Agent, Role::Member);
        let record = Record { tickets, ..Record::default() };
        let known = Known {
            purpose: None,
            instructions: None,
            places: BTreeSet::new(),
            work: vec![],
            last: None,
            cost: Some(cost),
            record: record.clone(),
        };
        let shown = Rostered {
            member,
            purpose: None,
            teams: vec![],
            outside: false,
            state: RosterState::Idle,
            work: vec![],
            more: 0,
            last: None,
            connected: None,
            cost: Some(cost),
            record,
            notes: vec![],
            lately: vec![],
        };
        (shown, known)
    }
    fn costly(all: &[(u64, u64)]) -> Vec<usize> {
        let mut all: Vec<_> = all.iter().map(|(cost, tickets)| agent(*cost, *tickets)).collect();
        point_out(&mut all, 0);
        (0..all.len()).filter(|i| all[*i].0.notes.contains(&RosterNote::Costly)).collect()
    }

    #[test]
    fn an_agent_that_costs_much_for_what_comes_of_it_is_pointed_out() {
        // A ticket usually costs one dollar here. The one before last had many for its money, the last none.
        let usual = [(4 * DOLLAR, 4), (2 * DOLLAR, 2), (DOLLAR, 1)];
        assert_eq!(costly(&[&usual[..], &[(8 * DOLLAR, 2), (40 * DOLLAR, 40), (5 * DOLLAR, 0)]].concat()), [3, 5]);
        assert_eq!(costly(&[&usual[..], &[(3 * DOLLAR, 1), (DOLLAR, 0)]].concat()), [0; 0]);
        // With too few to compare, nobody stands out.
        assert_eq!(costly(&[(DOLLAR, 1), (90 * DOLLAR, 1)]), [0; 0]);
    }
}
