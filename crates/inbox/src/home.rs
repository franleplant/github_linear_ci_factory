//! What needs someone now (NAV-2). Unlike an inbox, nothing here is stored or can be cleared: it
//! is worked out from how things are, so it is there exactly as long as it needs them.

use crate::model::{Item, Kind, operation};
use crate::ops::{Nothing, me};
use crate::sort::Sources;
use kernel::*;
use rules::home as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How many are shown. Whoever has more to do than this does not need to see all of it.
const MOST: usize = 50;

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
    /// The members who cannot go on until you did it.
    pub holds_up: Vec<String>,
    /// How many tickets and other pieces of work wait for it.
    pub work: u64,
    /// It was marked as urgent, or its day has come.
    pub urgent: bool,
    /// `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub due: Option<String>,
    /// Since when, in milliseconds since 1970.
    pub since: u64,
}
/// Something an agent of yours is doing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentDoing")]
pub struct AgentWork {
    pub about: String,
    pub title: Option<String>,
    /// How it stands, in one sentence.
    pub what: String,
    /// It does not go on by itself at the moment.
    pub stuck: bool,
    /// Milliseconds since 1970.
    pub since: u64,
}
/// An agent that you, or a team of yours, answer for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AgentNow {
    pub agent: String,
    pub work: Vec<AgentWork>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Home {
    /// What needs you, whoever is held up first.
    pub needs: Vec<Need>,
    /// How many more there are.
    pub more: usize,
    /// What your agents are doing, those that are stuck first.
    pub agents: Vec<AgentNow>,
}

/// What the areas say about someone. `crates/app` fills it in.
pub struct Desk {
    /// What needs whoever asks, who is in these teams.
    pub needs: fn(&View, &[String]) -> Result<Vec<Need>, Fault>,
    /// The kinds of objects that `needs` says everything about, apart from decisions.
    pub kinds: &'static [&'static str],
    /// What an agent is doing, as far as whoever asks can see it.
    pub doing: fn(&View, &str) -> Result<Vec<AgentWork>, Fault>,
}

operation!(Show: Nothing => Home, "home.show", "Home", "What needs you now: decisions, reviews, your tickets and changes, in the order of who or what is held up. Also what the agents you answer for are doing.");
impl Query for Show {
    fn run(v: &View, _: Nothing) -> Result<Home, Fault> {
        let me = me(v)?;
        let desk = v.service::<Desk>()?;
        let mine = v.by::<kernel::access::TeamMember>("member", &(&me,), None, usize::MAX)?.items;
        let teams: Vec<String> = mine.into_iter().map(|t| t.team).collect();
        let mut needs = (desk.needs)(v, &teams)?;
        asked(v, &me, desk.kinds, &mut needs)?;

        let mut all = Vec::with_capacity(needs.len());
        for n in needs {
            let agents = n.holds_up.iter().map(|m| Ok(v.get::<Member>(m)?.is_some_and(|m| m.is_agent())));
            let agents = agents.collect::<Result<Vec<bool>, Fault>>()?.into_iter().filter(|a| *a).count() as u64;
            let people = (n.holds_up.len() as u64).saturating_sub(agents);
            all.push((rule::Need { people, agents, work: n.work, urgent: n.urgent, since: n.since }, n));
        }
        all.sort_by(|(a, x), (b, y)| rule::order(a, b).then_with(|| x.about.cmp(&y.about)));
        let more = all.len().saturating_sub(MOST);
        let needs = all.into_iter().take(MOST).map(|(_, n)| n).collect();

        let mut agents = Vec::new();
        for (kind, id) in [("member", &me)].into_iter().chain(teams.iter().map(|t| ("team", t))) {
            for a in v.by::<Member>("sponsor", &(kind, id), None, MOST)?.items {
                if a.active && a.is_agent() {
                    agents.push(AgentNow { work: (desk.doing)(v, &a.id)?, agent: a.id });
                }
            }
        }
        agents.sort_by_key(|a| (!a.work.iter().any(|w| w.stuck), a.work.is_empty(), a.agent.clone()));
        Ok(Home { needs, more, agents })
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
            for l in item.lines.into_iter().rev().filter(|l| l.open) {
                let kind = match l.kind {
                    Kind::Decision => NeedKind::Decision,
                    Kind::Request if l.waits_for.is_some() && !is_said => NeedKind::Request,
                    _ => continue,
                };
                if v.level(&l.place)? < Level::Read {
                    continue;
                }
                needs.push(Need {
                    title: (v.service::<Sources>()?.title)(v, &item.about)?,
                    about: item.about.clone(),
                    place: l.place,
                    kind,
                    what: l.what,
                    holds_up: l.by.map(|b| b.member).into_iter().filter(|m| m != me).collect(),
                    work: 0,
                    urgent: false,
                    due: None,
                    since: l.at,
                });
                break;
            }
        }
    }
    Ok(())
}
