//! What needs someone now (NAV-2). Unlike an inbox, nothing here is stored or can be cleared: it
//! is worked out from how things are, so it is there exactly as long as it needs them.

use crate::follow;
use crate::model::{Following, Item, Kind, Visit, operation};
use crate::ops::{Nothing, me};
use crate::sort::Sources;
use kernel::access::{Place, TeamMember};
use kernel::*;
use rules::home as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// How many are shown. Whoever has more to do than this does not need to see all of it.
const MOST: usize = 50;
/// How much of what merged is shown.
const LANDED: usize = 20;
/// Someone who has not looked for this long comes back to a new visit.
const AWAY: u64 = 30 * 60_000;
/// After more than a night, what happened meanwhile has a page of its own.
const LONG: u64 = 8 * 60 * 60_000;
/// Whoever has not read that page for so long is not shown all of it any more, only the last part.
const FORGOTTEN: u64 = 14 * 24 * 60 * 60_000;
/// What someone who never looked is shown.
const DAY: u64 = 24 * 60 * 60_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NeedKind {
    /// Only you, or a few, can decide it.
    Decision,
    /// Someone wants you to look at their change.
    Review,
    /// A pull request of yours that cannot go on without you.
    Change,
    /// A ticket assigned to you.
    Ticket,
    /// Someone wrote to you.
    Conversation,
    /// Something else you were asked to do.
    Request,
    /// Agents did something that a person should look at.
    Look,
    /// Something failed in production, or the checks of a main branch fail.
    Failure,
}
/// Something you can do about it right there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NeedAction")]
pub struct Action {
    /// What to call it, if not by the name of the operation, such as an option of a decision.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The operation that does it, and what to give it.
    pub op: String,
    pub input: Value,
    /// What happens then, where whoever asks said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub then: Option<String>,
    /// Whoever asks would take this one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recommended: bool,
    /// You, or someone else, gave this answer to the same question before, somewhere else or earlier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<GivenBefore>,
    /// It gives work again at which agents stopped, here for each reason. Say in the input what is different now, or they
    /// are likely to stop again: as `why` for one agent, and in `different_now` for several.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stopped: Vec<StoppedFor>,
}
/// Agents that stopped for the same reason, and at which tickets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StoppedFor {
    /// In their own words. Left out if they gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub agents: Vec<String>,
    pub tickets: Vec<String>,
}
/// When the same question was decided, by whom, and where it was asked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GivenBefore {
    /// Such as `decision:k3f9`.
    pub about: String,
    /// Who gave the answer, if it was not you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<kernel::Author>,
    /// What the team, repository or channel is called where it was asked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<String>,
    /// Milliseconds since 1970.
    pub at: u64,
}
/// What a question is for, as far as you may see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NeedFor {
    /// Such as `ticket:k3f9`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    /// The project or initiative that this is part of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub within: Option<String>,
    /// What that is meant to achieve, in the words someone wrote.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// What the run that asks is about, where that is no ticket, such as `pull:12`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub case: Option<String>,
    /// What cannot go on without an answer: tickets, and the run that asked.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits: Vec<String>,
}
/// One of several who ask the same question.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SameQuestion {
    /// Its own decision, such as `decision:x7k2`.
    pub about: String,
    /// Who asks.
    pub by: Author,
    /// What the answer affects there, such as `ticket:k3f9`.
    pub affects: Vec<String>,
    /// What this one will do, for each of the `actions`, in the same order.
    pub then: Vec<String>,
    /// Milliseconds since 1970.
    pub since: u64,
}
/// What several questions have in common that can be looked through together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AskedAlike {
    /// The same for questions of the same step of a workflow, or of the same agent, with the same options in the
    /// same place, and `done` for tickets that agents say are done, and `left_over` for changes that nobody may want,
    /// and `taken_back:` and a number for changes that are to be taken back together for one reason. What each is
    /// about differs, so each has an answer of its own.
    pub key: String,
    /// The workflow that asks, such as `workflow:x7k2`. Absent if an agent or a person asks by themselves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    /// Agents ask what the ticket that they were given means. The questions and their options differ.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub tickets: bool,
    /// Whose changes are to be taken back, where that is what they have in common.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maker: Option<String>,
    /// Which others of them have to go first, such as `pull:12`, because they are on the same lines. Without those
    /// this one cannot go either.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
}
/// How the key of changes begins that are to be taken back together.
pub const TAKEN_BACK: &str = "taken_back:";
/// What there is of work that an agent says is done. Of a pull request it has only what is left and what was
/// guessed, because the rest is on its page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HandedIn {
    /// Documents and tickets that it made for it, such as `document:x7k2`, as far as you can see them.
    pub made: Vec<String>,
    /// Its run recorded evidence.
    pub evidence: bool,
    /// What is left all the same, from the next step in its note and the open parts of its plan.
    pub left: Vec<String>,
    /// What its agent took for granted where nobody had said. If that is wrong, so is the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assumed: Vec<String>,
    /// Decisions whose answer was changed after its agent was done, such as `decision:x7k2`. It was done with the
    /// earlier one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<String>,
    /// What someone had said was missing when it came back before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<String>,
    /// The agent has finished no ticket yet, so nobody knows how it works.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first: bool,
}
/// Something that needs you.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Need {
    /// The object, such as `pull:12`.
    pub about: String,
    pub title: Option<String>,
    pub place: Scope,
    pub kind: NeedKind,
    /// What it needs from you, in one sentence.
    pub what: String,
    /// What it belongs to: its tickets, and the goals that those serve, such as `project:x7k2`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub part_of: Vec<String>,
    /// The beginning of what someone wrote to you, where that is what needs you.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said: Option<String>,
    /// Who wrote that to you, where it was said in a conversation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub said_by: Option<Author>,
    /// The members who cannot go on until you did it.
    pub holds_up: Vec<String>,
    /// How many tickets and other pieces of work wait for it.
    pub work: u64,
    /// For a question: the ticket and goal it is for, and what waits for an answer.
    #[serde(default, rename = "for", skip_serializing_if = "Option::is_none")]
    pub serves: Option<NeedFor>,
    /// It was marked as urgent, or its day has come.
    pub urgent: bool,
    /// `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// Since when, in milliseconds since 1970.
    pub since: u64,
    /// What settles it or takes it a step further, the likeliest first. Empty if you have to look
    /// at it before you can decide, as with a review.
    pub actions: Vec<Action>,
    /// The question can also be answered in your own words, if none of its options fits: give the input of any
    /// of the `actions` with `own_words`, and with how many options there are as its `option`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own_words: bool,
    /// Everyone who asks this, if several ask the same. The actions answer all of them. To answer one
    /// separately, leave its decision out of the input.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub same: Vec<SameQuestion>,
    /// Other objects that need just the same from you, for the same reason. They are not listed again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<String>,
    /// Look through this together with the others that have the same key here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alike: Option<AskedAlike>,
    /// An agent says that this ticket is done. `said` holds its words, and `said_by` its run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handed_in: Option<HandedIn>,
}
/// Something an agent is doing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentDoing")]
pub struct AgentWork {
    pub about: String,
    pub title: Option<String>,
    /// How it stands, in one sentence.
    pub what: String,
    /// It does not go on by itself at the moment.
    pub stuck: bool,
    /// The members whom it waits for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waits_for: Vec<String>,
    /// What it cannot go on without, in a few words. All that waits for the same says the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub needs: Option<String>,
    /// Whoever asks is one of those it waits for.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub for_you: bool,
    /// Where that is answered: the question it asked, such as `decision:x7k2`, or what it asked for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<String>,
    /// The step of its plan it is at, in its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// How much of its plan is done, if it made one and you may see that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<WorkPlan>,
    /// The question it asked, or else what it found, as its last note on the ticket says. These are
    /// its own words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub noted: Option<String>,
    /// When it last did something for this, in milliseconds since 1970. Only there if that is hours
    /// ago, so it may have stopped although it holds the ticket.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet_since: Option<u64>,
    /// The goal it serves, such as `project:x7k2`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<String>,
    /// Its part is done, and it only waits for someone to look at it, so the agent can do something else.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub rests: bool,
    /// Milliseconds since 1970.
    pub since: u64,
}
/// How many parts of an agent's plan are done, and how many it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkPlan {
    pub done: u64,
    pub parts: u64,
}
/// An agent, and what it is doing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AgentNow {
    pub agent: String,
    pub work: Vec<AgentWork>,
}
/// Why something that merged is shown to you.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LandedWhy {
    Yours,
    /// An agent did it that you, or a team of yours, answer for.
    YourAgent,
    Followed,
}
/// Something that was finished.
pub struct Finished {
    pub about: String,
    pub title: String,
    pub place: Scope,
    /// Whose work it is.
    pub by: String,
    pub at: u64,
}
pub struct AllFinished {
    pub items: Vec<Finished>,
    /// There was more than was looked at.
    pub more: bool,
}
/// Something that merged since you last looked.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LandedThing {
    /// The object, such as `pull:12`.
    pub about: String,
    pub title: String,
    /// The member whose work it is.
    pub by: String,
    pub why: LandedWhy,
    /// Milliseconds since 1970.
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Home {
    /// What needs you: open flags and failures in production, then what people wait for, then what
    /// agents wait for, then the rest, each by how long. At most 50, of which those with the same `alike.key`
    /// count once. Of each such key there are at most 50 too.
    pub needs: Vec<Need>,
    /// How many more there are.
    pub more: usize,
    /// What your agents are doing, those that are stuck first.
    pub agents: Vec<AgentNow>,
    /// How many more agents you answer for. Those shown are the ones that do something, as far as
    /// there are any.
    pub more_agents: usize,
    /// What merged since your last visit and concerns you, the latest first: your work, your
    /// agents' work, and what you follow.
    pub landed: Vec<LandedThing>,
    /// There may be more than is shown.
    pub more_landed: bool,
    /// When your last visit was, in milliseconds since 1970. `home.look` begins a new one.
    pub last_visit: u64,
    /// You have never been here before this visit. Then `last_visit` is a day before it.
    pub first_visit: bool,
    /// You were away for more than eight hours since then, in milliseconds since 1970, and have not said
    /// with `home.caught_up` that you read what happened. `home.away` tells it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_since: Option<u64>,
    /// The handles of the teams you are in, by name.
    pub teams: Vec<String>,
}

/// What the areas say about someone. `crates/app` fills it in.
pub struct Desk {
    /// What needs whoever asks, who is in these teams.
    pub needs: fn(&View, &[String]) -> Result<Vec<Need>, Fault>,
    /// The kinds of objects that `needs` says everything about.
    pub kinds: &'static [&'static str],
    /// The agents here that whoever asks may know of.
    pub agents: fn(&View) -> Result<Vec<String>, Fault>,
    /// What each of these agents is doing, as far as whoever asks can see it.
    pub doing: fn(&View, Vec<String>) -> Result<Vec<AgentNow>, Fault>,
    /// What was finished after a time, as far as whoever asks can see it, the latest first.
    pub finished: fn(&View, u64) -> Result<AllFinished, Fault>,
}

operation!(Show: Nothing => Home, "home.show", "Now", "What needs you now: decisions, reviews, your tickets and changes, and what was said to you, each with what settles it. Open flags and failures in production come first, then what people wait for, then what agents wait for, each by how long. Also what the agents you answer for are doing, and what merged since your last visit.");
impl Query for Show {
    fn run(v: &View, _: Nothing) -> Result<Home, Fault> {
        let me = me(v)?;
        let desk = v.service::<Desk>()?;
        let teams = teams(v, &me)?;
        let all = in_order(v, &me, &teams)?;
        let known = all.len();
        let needs = first(all);
        let more = known - needs.len();

        let mut agents = now(v, theirs(v, &me, &teams)?)?;
        let visit = v.get::<Visit>(&me)?;
        let last_visit = visit.as_ref().map_or(v.now().saturating_sub(DAY), |s| s.since);
        let theirs: BTreeSet<&str> = agents.iter().map(|a| a.agent.as_str()).collect();
        let finished = (desk.finished)(v, last_visit)?;
        let mut more_landed = finished.more;
        let mut landed = Vec::new();
        for f in finished.items {
            let why = if f.by == me {
                LandedWhy::Yours
            } else if theirs.contains(f.by.as_str()) {
                LandedWhy::YourAgent
            } else if follow::chosen(v, &me, &f.about, &f.place)?.is_some_and(|c| c.following == Following::On) {
                LandedWhy::Followed
            } else {
                continue;
            };
            if landed.len() == LANDED {
                more_landed = true;
                break;
            }
            landed.push(LandedThing { about: f.about, title: f.title, by: f.by, why, at: f.at });
        }
        // Only now, because what landed can be the work of an agent that is not shown.
        let more_agents = agents.len().saturating_sub(MOST);
        agents.truncate(MOST);
        Ok(Home {
            needs,
            more,
            agents,
            more_agents,
            landed,
            more_landed,
            last_visit,
            away_since: visit.as_ref().filter(|s| !s.caught_up).and_then(|s| s.away),
            first_visit: visit.is_none_or(|s| s.first),
            teams: own_teams(v, &me)?,
        })
    }
}

/// The teams someone was put into, as far as they can be seen.
fn own_teams(v: &View, me: &str) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for t in v.by::<TeamMember>("member", &(me,), None, usize::MAX)?.items {
        if let Some(p) = v.get::<Place>(&Scope::team(&t.team).0)? {
            all.push((p.name.to_lowercase(), t.team));
        }
    }
    all.sort();
    Ok(all.into_iter().map(|(_, t)| t).collect())
}
/// What these agents are doing, those that are stuck first and those that do nothing last.
fn now(v: &View, agents: Vec<String>) -> Result<Vec<AgentNow>, Fault> {
    let mut all = (v.service::<Desk>()?.doing)(v, agents)?;
    all.sort_by_key(|a| (!a.work.iter().any(|w| w.stuck), a.work.is_empty(), a.agent.clone()));
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentsIn {
    /// Only this one.
    #[serde(default)]
    pub agent: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentsAtWork {
    /// Those that do something, those that are stuck first.
    pub agents: Vec<AgentNow>,
    /// How many other agents there are. Nothing that you can see says what they do.
    pub others: usize,
}
operation!(AtWork: AgentsIn => AgentsAtWork, "home.agents", "Who works on what", "What every agent is doing now, and what it waits for: its tickets, its pull requests, the questions it asked, and the runs it works in. Also of agents that Plumbline does not run itself.");
impl Query for AtWork {
    fn run(v: &View, i: AgentsIn) -> Result<AgentsAtWork, Fault> {
        // A guest sees the agents that work where the guest was invited, and of those what is there.
        let mut ids = (v.service::<Desk>()?.agents)(v)?;
        ids.retain(|id| i.agent.as_ref().is_none_or(|one| one == id));
        let mut agents = now(v, ids)?;
        let known = agents.len();
        agents.retain(|a| !a.work.is_empty());
        Ok(AgentsAtWork { others: known - agents.len(), agents })
    }
}

/// As many as are shown. Those that go together count once, so that many of a kind do not push out the rest,
/// and have a limit of their own.
fn first(all: Vec<Need>) -> Vec<Need> {
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut lines = 0;
    let mut fits = |n: &Need| {
        let of_kind = n.alike.as_ref().map(|a| kinds.entry(a.key.clone()).or_default());
        if let Some(n) = of_kind.as_deref().filter(|n| **n > 0) {
            if *n == MOST {
                return false;
            }
        } else if lines == MOST {
            return false;
        } else {
            lines += 1;
        }
        if let Some(n) = of_kind {
            *n += 1;
        }
        true
    };
    all.into_iter().filter(|n| fits(n)).collect()
}
/// Everything that needs them, the first to look at first.
pub(crate) fn in_order(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let needs = all_needs(v, me, teams)?;

    let mut all = Vec::with_capacity(needs.len());
    for n in needs {
        let agents = n.holds_up.iter().map(|m| Ok(v.get::<Member>(m)?.is_some_and(|m| m.is_agent())));
        let agents = agents.collect::<Result<Vec<bool>, Fault>>()?.into_iter().filter(|a| *a).count() as u64;
        let people = (n.holds_up.len() as u64).saturating_sub(agents);
        let need = rule::Need {
            alarm: matches!(n.kind, NeedKind::Look | NeedKind::Failure),
            people: people > 0,
            agents: agents > 0,
            work: n.work > 0,
            urgent: n.urgent,
            since: n.since,
        };
        all.push((need, n));
    }
    all.sort_by(|(a, x), (b, y)| rule::order(a, b).then_with(|| x.about.cmp(&y.about)));
    Ok(all.into_iter().map(|(_, n)| n).collect())
}
/// The agents that they, or a team of theirs, answer for.
pub(crate) fn theirs(v: &View, me: &str, teams: &[String]) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for (kind, id) in [("member", me)].into_iter().chain(teams.iter().map(|t| ("team", t.as_str()))) {
        let agents = v.by::<Member>("sponsor", &(kind, id), None, usize::MAX)?.items;
        all.extend(agents.into_iter().filter(|a| a.active && a.is_agent()).map(|a| a.id));
    }
    Ok(all)
}
pub(crate) fn teams(v: &View, me: &str) -> Result<Vec<String>, Fault> {
    v.teams_of(me)
}
fn all_needs(v: &View, me: &str, teams: &[String]) -> Result<Vec<Need>, Fault> {
    let desk = v.service::<Desk>()?;
    let mut needs = (desk.needs)(v, teams)?;
    asked(v, me, desk.kinds, &mut needs)?;
    Ok(needs)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NeedCount")]
pub struct Counted {
    /// How many things need you.
    pub needs: usize,
}
/// What is taken back together is one decision, so it is there once.
pub(crate) fn once(mut all: Vec<Need>) -> Vec<Need> {
    let mut seen = BTreeSet::new();
    all.retain(|n| match &n.alike {
        Some(a) if a.key.starts_with(TAKEN_BACK) => seen.insert(a.key.clone()),
        _ => true,
    });
    all
}
operation!(Count: Nothing => Counted, "home.count", "How much needs you", "How many things need you now. Quicker than reading them all.");
impl Query for Count {
    fn run(v: &View, _: Nothing) -> Result<Counted, Fault> {
        let me = me(v)?;
        Ok(Counted { needs: once(all_needs(v, &me, &teams(v, &me)?)?).len() })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "VisitOut")]
pub struct Looked {
    /// When your last visit was, in milliseconds since 1970.
    pub last_visit: u64,
}
operation!(Look: Nothing => Looked, "home.look", "Look at what needs you", "Says that you are looking at what needs you. After half an hour without this, the next look begins a new visit, and what merged since the last one is shown.");
impl Command for Look {
    fn run(tx: &mut Tx, _: Nothing) -> Result<Looked, Fault> {
        let (me, now) = (me(tx)?, tx.now());
        let visit = match tx.get::<Visit>(&me)? {
            Some(old) if now.saturating_sub(old.last) < AWAY => Visit { last: now, ..old },
            Some(old) => {
                let unread = old.away.filter(|at| !old.caught_up && now.saturating_sub(*at) < FORGOTTEN);
                let away = unread.or((now.saturating_sub(old.last) > LONG).then_some(old.last));
                Visit { member: me, since: old.last, last: now, first: false, away, caught_up: false }
            }
            None => {
                let since = now.saturating_sub(DAY);
                Visit { member: me, since, last: now, first: true, away: None, caught_up: false }
            }
        };
        tx.put(&visit)?;
        Ok(Looked { last_visit: visit.since })
    }
}
operation!(CaughtUp: Nothing => Looked, "home.caught_up", "Say that you caught up", "Says that you read what happened while you were away, so that `home.show` does not point to it any more. Until your next visit, `home.away` still begins where it did.");
impl Command for CaughtUp {
    fn run(tx: &mut Tx, _: Nothing) -> Result<Looked, Fault> {
        let me = me(tx)?;
        let Some(old) = tx.get::<Visit>(&me)? else {
            return Ok(Looked { last_visit: tx.now().saturating_sub(DAY) });
        };
        let last_visit = old.since;
        if old.away.is_some() && !old.caught_up {
            tx.put(&Visit { caught_up: true, ..old })?;
        }
        Ok(Looked { last_visit })
    }
}

/// What waits for them in their inbox, and no area says by itself.
fn asked(v: &View, me: &str, said: &[&str], needs: &mut Vec<Need>) -> Result<(), Fault> {
    for index in ["open", "later"] {
        for item in v.by::<Item>(index, &(me,), None, 200)?.items {
            if !item.is_shown(v.now()) {
                continue;
            }
            let is_said = item.about.split_once(':').is_some_and(|(kind, _)| said.contains(&kind));
            if is_said {
                continue;
            }
            for l in item.lines.into_iter().rev().filter(|l| l.open) {
                let kind = match l.kind {
                    Kind::Decision => NeedKind::Decision,
                    Kind::Request if l.waits_for.is_some() => NeedKind::Request,
                    _ => continue,
                };
                if v.level(&l.place)? < Level::Read {
                    continue;
                }
                needs.push(Need {
                    serves: None,
                    title: (v.service::<Sources>()?.title)(v, &item.about)?,
                    about: item.about.clone(),
                    place: l.place,
                    kind,
                    what: l.what,
                    part_of: vec![],
                    said: None,
                    said_by: None,
                    holds_up: l.by.map(|b| b.member).into_iter().filter(|m| m != me).collect(),
                    work: 0,
                    urgent: false,
                    due: None,
                    since: l.at,
                    actions: vec![],
                    own_words: false,
                    same: vec![],
                    others: vec![],
                    alike: None,
                    handed_in: None,
                });
                break;
            }
        }
    }
    Ok(())
}
