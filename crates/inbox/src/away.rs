//! What happened while someone was away (NAV-13). It is worked out from the record when they ask, and
//! kept to what fits on one screen. Each part says how much it leaves out.

use crate::home;
use crate::model::{Following, Visit, operation};
use crate::ops::me;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How many lines each part has. Six parts of these fit on a screen.
const LINES: usize = 4;
/// How many the one has that they want to see all of.
const WHOLE: usize = 200;
const DAY: u64 = 24 * 60 * 60_000;
const LONGEST: u64 = 366 * DAY;

/// One thing that happened, or how one thing stands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AwayLine {
    /// What it opens, such as `pull:12`.
    pub about: String,
    pub title: String,
    /// In one sentence of Plumbline's own.
    pub what: String,
    /// The answer that was given, in the words of whoever asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// Whoever did it. Absent if nobody did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// Milliseconds since 1970.
    pub at: u64,
    /// It turned out badly, and that still stands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wrong: bool,
    /// Nothing about it stands out, of what Plumbline can tell. Whoever has little time can leave it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ordinary: bool,
    /// What shows what became of it, such as the ticket of the fault that it brought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub see: Option<String>,
    /// You can still decide it differently, with `decisions.change`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub can_change: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AwayPart {
    pub lines: Vec<AwayLine>,
    /// How many more there are.
    pub more: usize,
    /// There can be even more, because not everything from so long ago was looked at.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_least: bool,
    /// How many of all of them turned out badly, and that still stands. They come first.
    #[serde(default)]
    pub wrong: usize,
    /// How many of all of them have nothing about them that stands out. They come last.
    #[serde(default)]
    pub ordinary: usize,
}
/// A ticket that was finished meanwhile.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FinishedTicket {
    /// Such as `ticket:k3f9`.
    pub about: String,
    pub title: String,
    /// Milliseconds since 1970.
    pub at: u64,
    /// Only the agent that did it says that it is done.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub only_said: bool,
    /// The agent that did it says that something is left.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub left: bool,
    /// What the agent that did it said at the end, cut short. Its word, and no proof.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// What that took, in millionths of a dollar, if it is far more than the others here did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub costly: Option<u64>,
}
/// How a goal moved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GoalMoved {
    /// Such as `project:x7k2`.
    pub about: String,
    pub title: String,
    /// Tickets that were finished meanwhile, those that were added, and those still open now.
    pub done: u64,
    pub added: u64,
    pub open: u64,
    /// Nothing happens on it any more, though work is left and nobody said that it rests.
    pub stuck: bool,
    /// Of how many that were finished something is left, as the agents say that did them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<u64>,
    /// Those that were finished, the latest first, up to 20.
    pub finished: Vec<FinishedTicket>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AwaySpent {
    /// In millionths of a dollar.
    pub cost: u64,
    pub runs: u64,
    /// Since the beginning of this day, in milliseconds since 1970, because it is added up by day.
    pub since: u64,
}
/// Everything of one kind, before it is cut to what fits. The most important first.
#[derive(Default)]
pub struct All {
    pub lines: Vec<AwayLine>,
    pub at_least: bool,
}
impl All {
    fn part(mut self, most: usize) -> AwayPart {
        let more = self.lines.len().saturating_sub(most);
        let count = |is: fn(&AwayLine) -> bool| self.lines.iter().filter(|l| is(l)).count();
        let (wrong, ordinary) = (count(|l| l.wrong), count(|l| l.ordinary));
        self.lines.truncate(most);
        AwayPart { lines: self.lines, more, at_least: self.at_least, wrong, ordinary }
    }
}
/// Whose view it is: what they answer for, and what they follow.
pub struct Reader<'a> {
    pub me: &'a str,
    pub teams: &'a [String],
    /// The agents that they or a team of theirs answer for.
    pub agents: &'a BTreeSet<String>,
}
impl Reader<'_> {
    pub fn is_theirs(&self, member: &str) -> bool {
        member == self.me || self.agents.contains(member)
    }
    pub fn follows(&self, v: &View, about: &str, place: &Scope) -> Result<bool, Fault> {
        Ok(crate::follow::chosen(v, self.me, about, place)?.is_some_and(|c| c.following == Following::On))
    }
}
/// What the areas know. `crates/app` fills it in. Each is asked what happened after a time, as far as
/// whoever asks can see it.
pub struct Away {
    /// What was decided without them, although it was asked of them, by an agent of theirs, or about
    /// something they follow.
    pub decided: fn(&View, &Reader, u64) -> Result<All, Fault>,
    pub goals: fn(&View, &Reader, u64) -> Result<Vec<GoalMoved>, Fault>,
    /// Fills in what was said at the end of the finished tickets of these goals, and which of them cost far
    /// more than the others.
    pub came: fn(&View, &mut [GoalMoved]) -> Result<(), Fault>,
    /// What merged or was deployed with no person involved, what most deserves a look first.
    pub alone: fn(&View, &Reader, u64) -> Result<All, Fault>,
    pub flags: fn(&View, &Reader, u64) -> Result<All, Fault>,
    pub spent: fn(&View, u64) -> Result<AwaySpent, Fault>,
}

/// A part of what happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AwayWhole {
    Waits,
    Decided,
    Alone,
    Flags,
}
#[derive(Default, Serialize, Deserialize, JsonSchema)]
pub struct AwayIn {
    /// Milliseconds since 1970. If left out, when you were last here before you were away for long, or
    /// before this visit.
    #[serde(default)]
    pub since: Option<u64>,
    /// Show up to 200 lines of this part, and not only its first few.
    #[serde(default)]
    pub whole: Option<AwayWhole>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AwayOut {
    pub since: u64,
    /// What waits for you now, whenever it began.
    pub waits: AwayPart,
    /// What was decided without you, and by whom or by which default.
    pub decided: AwayPart,
    /// The goals you lead or follow that moved or are stuck: first those that are stuck, then those that
    /// moved most.
    pub goals: Vec<GoalMoved>,
    pub more_goals: usize,
    /// How many tickets of all these goals were finished, also of those left out.
    pub done: u64,
    /// How many of all these goals are stuck, also of those left out.
    pub stuck: usize,
    /// What merged or was deployed with no person involved. First what turned out badly, then what nobody
    /// asked for, what claims nothing, what changes a lot, and what was taken back since. Last what has
    /// nothing about it that stands out.
    pub alone: AwayPart,
    /// Flags on work of agents that you may see, those still open first.
    pub flags: AwayPart,
    /// What the runs that you can see took.
    pub spent: AwaySpent,
}
impl AwayOut {
    /// Whether there is nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.goals.is_empty()
            && self.spent.runs == 0
            && [&self.waits, &self.decided, &self.alone, &self.flags].iter().all(|p| p.lines.is_empty())
    }
    /// Whoever did any of it.
    pub fn authors(&self) -> impl Iterator<Item = &Author> {
        [&self.waits, &self.decided, &self.alone, &self.flags]
            .into_iter()
            .flat_map(|p| &p.lines)
            .filter_map(|l| l.by.as_ref())
    }
}
operation!(Since: AwayIn => AwayOut, "home.away", "Since you were away", "What happened in what you follow or answer for, on one screen: what waits for you now, what was decided without you, how goals moved, what merged or was deployed with no person involved, flags, and what was spent. All of it is from the record, and each part says how much it leaves out.");
impl Query for Since {
    fn run(v: &View, i: AwayIn) -> Result<AwayOut, Fault> {
        let me = me(v)?;
        let last =
            || Ok::<_, Fault>(v.get::<Visit>(&me)?.map_or(v.now().saturating_sub(DAY), |s| s.away.unwrap_or(s.since)));
        let since = i.since.map_or_else(last, Ok)?;
        if since > v.now() || v.now() - since > LONGEST {
            return Err(Fault::invalid("Choose a time in the past year."));
        }
        let away = v.service::<Away>()?;
        let most = |part| if i.whole == Some(part) { WHOLE } else { LINES };
        let teams = home::teams(v, &me)?;
        let agents = home::theirs(v, &me, &teams)?.into_iter().collect();
        let reader = Reader { me: &me, teams: &teams, agents: &agents };
        let alone = (away.alone)(v, &reader, since)?.part(most(AwayWhole::Alone));
        // What merged with no person involved can also wait for a word from them. It is there once.
        let shown = |about: &str| alone.lines.iter().any(|l| l.about == about);
        let needs = home::once(home::in_order(v, &me, &teams)?).into_iter().filter(|n| !shown(&n.about));
        let waits = needs.map(|n| AwayLine {
            title: n.title.unwrap_or_else(|| n.about.clone()),
            about: n.about,
            what: n.what,
            answer: None,
            by: None,
            at: n.since,
            wrong: false,
            ordinary: false,
            see: None,
            can_change: false,
        });
        let waits = All { lines: waits.collect(), at_least: false }.part(most(AwayWhole::Waits));
        let mut goals = (away.goals)(v, &reader, since)?;
        goals.sort_by_key(|g| (!g.stuck, std::cmp::Reverse(g.done + g.added), g.about.clone()));
        let done = goals.iter().map(|g| g.done).sum();
        let stuck = goals.iter().filter(|g| g.stuck).count();
        let more_goals = goals.len().saturating_sub(LINES);
        goals.truncate(LINES);
        (away.came)(v, &mut goals)?;
        Ok(AwayOut {
            since,
            waits,
            decided: (away.decided)(v, &reader, since)?.part(most(AwayWhole::Decided)),
            goals,
            more_goals,
            done,
            stuck,
            alone,
            flags: (away.flags)(v, &reader, since)?.part(most(AwayWhole::Flags)),
            spent: (away.spent)(v, since)?,
        })
    }
}
