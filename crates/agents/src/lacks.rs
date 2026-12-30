//! Access that an agent lacks and that only a person can give (FAC-8, ACC-7). An agent that was refused
//! something its task needs asks for it, and waits. Whoever answers for the agent and manages the place
//! gives it, or refuses it for good. Its work goes on as soon as it has the access, however it got it.

use crate::compare;
use crate::definition::Definition;
use crate::instead::{self, What};
use crate::ops::{self, Agent, AgentVersion, Save, SaveIn};
use crate::own::{self, Awaited};
use crate::talk::Use;
use crate::work::{self, Heard, Phase, Session};
use crate::{event, operation};
use ::access::teams::{GiveAccess, GiveAccessIn};
use kernel::access::names::LevelName;
use kernel::access::{Reason, Step};
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use workflows::engine::Doing;
use workflows::expr;
use workflows::model::{Run, RunState};

pub(crate) const TOOL: &str = "access";
/// What an agent is told with a refusal that this can help with.
pub(crate) const HINT: &str =
    "If your task needs it, ask for it with `access`, and you go on once someone gave it to you.";
const SETTLE: &str = "agents.access_settle";
const WHY: &str = "whether an agent has what it asked for is decided by its own access";
/// The most that is kept of a reason.
const REASON: usize = 500;
/// An agent from outside of Plumbline does not say that it stopped waiting.
const FORGOTTEN: u64 = 7 * 86_400_000;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<AskAccess>()
        .command::<GiveAsked>()
        .command::<RefuseAsked>()
        .query::<Asked>()
        .event::<AccessAsked>()
        .event::<AccessAnswered>()
        .reaction(on_event)
        .timer(SETTLE, |tx, _| settle(tx))
}
event!(AccessAsked "agent.access_asked" "An agent asked for access that its task needs." { ask: String, agent: String, run: Option<String> });
event!(AccessAnswered "agent.access_answered" "An agent has the access that it asked for, or a person refused it." { ask: String, agent: String, given: bool });

/// How it stands with access that an agent asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AccessState {
    Waiting,
    Given,
    /// A person refused it. It is not asked for again, unless someone gives it after all.
    Refused,
}
/// Access that an agent asked for and does not have.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AccessAsk {
    pub id: String,
    pub agent: String,
    pub place: Scope,
    pub level: LevelName,
    /// In its own words.
    pub why: String,
    /// The run in which it asked.
    pub run: Option<String>,
    /// That run had read something from outside that nobody accepted.
    pub untrusted: bool,
    pub at: u64,
    /// What waits for it, such as a step of an agent.
    pub waits: Vec<String>,
    pub refused: Option<AccessRefused>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AccessRefused {
    pub by: Author,
    pub at: u64,
    pub why: Option<String>,
}
impl Record for AccessAsk {
    const TABLE: &'static str = "agent_access_ask";
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        work::sealed()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![
            index("open", (u64::from(self.refused.is_some()), self.at)),
            index("same", (&self.agent, &self.place.0, json!(self.level).as_str().unwrap_or_default())),
        ]
    }
}
impl AccessAsk {
    pub fn subject(&self) -> String {
        format!("access_ask:{}", self.id)
    }
}
fn level(l: LevelName) -> Level {
    Level::from(l)
}

/// What became of asking.
enum Became {
    Has,
    Waits,
    Never(String),
}
/// Why nobody can give this to an agent just like that, if so. `me` is the agent with every limit but its
/// own description.
fn stands_in_the_way(
    v: &View,
    me: &Actor,
    agent: &Member,
    place: &Scope,
    needs: Level,
) -> Result<Option<String>, Fault> {
    let nobody =
        |why: &str| Some(format!("Nobody can give you this. {why} Go on without it, or say what is left undone."));
    v.as_system(WHY, |v| {
        let steps = v.explain(me, place)?.steps;
        let short = |s: &&Step| s.level < needs;
        // Whether a place exists is not told to those who cannot see it (ACC-7).
        let sponsor = match &agent.sponsor {
            Some(Subject::Member(m)) => v.level_for(&Actor::member(m, "web"), place)?,
            Some(Subject::Team(t)) => v.level_of_team(t, place)?,
            None => Level::None,
        };
        if sponsor < needs || v.get::<Place>(&place.0)?.is_none() {
            return Ok(nobody("There is no such place, or whoever answers for you does not have that access either."));
        }
        // The first is what it has itself, and that is what is asked for.
        Ok(steps.iter().skip(1).find(short).and_then(|s| {
            nobody(match s.reason {
                Reason::Policy => "It is more than policy lets any agent do there.",
                Reason::Limit => "What you work for limits you to less there, whatever you have yourself.",
                Reason::AskedBy | Reason::Audience => "Whoever you do this for does not have that access.",
                Reason::Helps => "You help someone who does not have that access.",
                Reason::AddedBy => "Whoever added or changed you does not have that access.",
                _ => "Something else limits you to less there.",
            })
        }))
    })
}
fn has(v: &View, a: &AccessAsk) -> Result<bool, Fault> {
    let needs = level(a.level);
    if let Some(agent) = v.get::<Agent>(&a.agent)?
        && agent.definition.caps().at(&a.place) < needs
    {
        return Ok(false);
    }
    Ok(v.level_for(&Actor::member(&a.agent, "run"), &a.place)? >= needs)
}

/// What an agent wants, and what for.
struct Want<'a> {
    /// The agent with every limit but its own description.
    me: Actor,
    place: Scope,
    level: LevelName,
    why: &'a str,
    /// What waits until this is answered.
    waits: Option<String>,
}
fn want(tx: &mut Tx, w: Want) -> Result<Became, Fault> {
    let agent = tx.get::<Member>(&w.me.member)?.filter(|m| m.is_agent() && m.active);
    let agent = agent.ok_or_else(|| Fault::invalid("Only an agent asks for access this way."))?;
    let why = w.why.split_whitespace().collect::<Vec<_>>().join(" ");
    if why.is_empty() {
        return Ok(Became::Never("Say why your task needs it.".into()));
    }
    let run = w.me.run.clone();
    let mut a = AccessAsk {
        id: String::new(),
        agent: agent.id.clone(),
        place: w.place,
        level: w.level,
        why: expr::cut(&why, REASON),
        untrusted: tx.in_untrusted_run() || run.as_ref().map_or(Ok(false), |r| tx.is_untrusted_run(r))?,
        run,
        at: tx.now(),
        waits: w.waits.iter().cloned().collect(),
        refused: None,
    };
    if level(a.level) == Level::None {
        return Ok(Became::Never("Say read, write or manage.".into()));
    }
    if has(tx, &a)? && tx.level_for(&w.me, &a.place)? >= level(a.level) {
        return Ok(Became::Has);
    }
    if let Some(why) = stands_in_the_way(tx, &w.me, &agent, &a.place, level(a.level))? {
        return Ok(Became::Never(why));
    }
    let name = json!(a.level);
    let same = tx.by::<AccessAsk>("same", &(&a.agent, &a.place.0, name.as_str().unwrap_or_default()), None, 1)?;
    if let Some(mut old) = same.items.into_iter().next() {
        if let Some(r) = &old.refused {
            return Ok(Became::Never(refused(r)));
        }
        let began = !is_open(tx, &old)?;
        old.waits.extend(a.waits);
        if began {
            (old.at, old.why, old.run, old.untrusted) = (a.at, a.why, a.run, a.untrusted);
        }
        // Giving it helps the later run too.
        old.untrusted |= a.untrusted;
        tx.put(&old)?;
        return Ok(Became::Waits);
    }
    a.id = tx.new_id();
    tx.put(&a)?;
    let e = AccessAsked { ask: a.id.clone(), agent: a.agent.clone(), run: a.run.clone() };
    tx.emit(&a.place, &a.subject(), &e)?;
    Ok(Became::Waits)
}
fn refused(r: &AccessRefused) -> String {
    let said = r.why.as_ref().map_or(String::new(), |w| format!(" They said: {w}"));
    format!("A person refused you this access.{said} Do not ask again. Find another way, or say what is left undone.")
}

/// An agent of ours asks while it works. The answer is what it hears at once, or what it waits for.
pub(crate) fn ask(tx: &mut Tx, s: &Session, what: &Use) -> Result<Result<String, (String, bool)>, Fault> {
    if s.rehearses {
        return Ok(Err((compare::NOBODY.into(), true)));
    }
    let level = match serde_json::from_value::<LevelName>(what.input["level"].clone()) {
        Ok(l) => l,
        Err(_) => return Ok(Err(("Say read, write or manage as level.".into(), true))),
    };
    let place = Scope(what.input["place"].as_str().unwrap_or_default().to_owned());
    let doing = Doing::load(tx, &s.run)?;
    // Its own work is limited by its own description only, and that changes with this.
    let me = if is_own(&doing, &s.agent) { doing.whoever() } else { doing.actor() };
    let owner = Some(me.member).filter(|m| *m != s.agent);
    let me = Actor { owner, member: s.agent.clone(), ..me };
    let id = format!("access:{}/{}/{}/{}", s.run, s.at, s.item, what.id);
    let why = what.input["why"].as_str().unwrap_or_default();
    Ok(match want(tx, Want { me, place, level, why, waits: Some(id.clone()) })? {
        Became::Has => Err(("You have this access. Go on.".into(), false)),
        Became::Never(why) => Err((why, true)),
        Became::Waits => {
            tx.put(&Awaited { id: id.clone(), session: s.key(), aside: 0 })?;
            Ok(id)
        }
    })
}
fn is_own(doing: &Doing, agent: &str) -> bool {
    doing.workflow.of_agent.as_deref() == Some(agent)
}

/// What an agent asked for in this run, and waits for.
pub(crate) fn waited_for(v: &View, agent: &str, run: &str) -> Result<Option<AccessAsk>, Fault> {
    let here = format!("access:{run}/");
    let all = v.as_system("whether they may see what the agent does is decided by the caller", |v| {
        v.by::<AccessAsk>("same", &(agent,), None, usize::MAX)
    })?;
    Ok(all.items.into_iter().find(|a| a.refused.is_none() && a.waits.iter().any(|w| w.starts_with(&here))))
}
/// Whether someone still waits for it.
fn is_open(v: &View, a: &AccessAsk) -> Result<bool, Fault> {
    if a.refused.is_some() {
        return Ok(false);
    }
    if a.waits.is_empty() {
        return Ok(v.now() < a.at.saturating_add(FORGOTTEN));
    }
    for id in &a.waits {
        if let Some(w) = v.get::<Awaited>(id)?
            && v.get::<Session>(&w.session)?.is_some_and(|s| s.phase != Phase::Ended)
            && v.get::<Run>(&w.session.0)?.is_some_and(|r| !r.state.is_final() && r.state != RunState::Cancelling)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let changes = matches!(e.kind.as_str(), "access.given" | "agent.saved" | "team.joined" | "agent.access_answered");
    if changes && !tx.by::<AccessAsk>("open", &(0u64,), None, 1)?.items.is_empty() {
        tx.at(SETTLE, &e.scope, Value::Null, tx.now())?;
    }
    Ok(())
}
/// What waits for access that an agent has now goes on.
fn settle(tx: &mut Tx) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        for a in tx.by::<AccessAsk>("open", &(0u64,), None, usize::MAX)?.items {
            if !is_open(tx, &a)? {
                tx.remove(&a)?;
            } else if has(tx, &a)? {
                tx.remove(&a)?;
                let e = AccessAnswered { ask: a.id.clone(), agent: a.agent.clone(), given: true };
                tx.emit(&a.place, &a.subject(), &e)?;
                tell(tx, &a, "You have this access now. Do what you wanted to do.", false)?;
            }
        }
        Ok(())
    })
}
fn tell(tx: &mut Tx, a: &AccessAsk, text: &str, failed: bool) -> Result<(), Fault> {
    for id in &a.waits {
        let Some(w) = tx.get::<Awaited>(id)? else { continue };
        tx.remove(&w)?;
        if !failed {
            own::as_it_is_now(tx, &w.session.0, &a.agent)?;
        }
        let h = Heard { id: id.clone(), text: text.into(), failed, aside: 0, spent: 0, stop: false };
        work::heard(tx, &w.session, h)?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskAccessIn {
    /// Such as `team:core` or `repo:web`.
    pub place: Scope,
    pub level: LevelName,
    /// What your task needs it for, in a sentence for someone who did not watch.
    pub why: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskedAccess {
    pub state: AccessState,
    /// What to do now.
    pub said: String,
}
operation!(AskAccess: AskAccessIn => AskedAccess, "agents.ask_access", "Ask for access", "For an agent that was refused something its task needs. Those who can give the access see it in their inbox, with your reason. Ask the same again later to learn what they said.");
impl Command for AskAccess {
    fn run(tx: &mut Tx, i: AskAccessIn) -> Result<AskedAccess, Fault> {
        let me = tx.actor().clone();
        if me.member.is_empty() {
            return Err(Fault::refuse(RefusalCode::SignIn, "Sign in to do this."));
        }
        let became =
            tx.as_system(WHY, |tx| want(tx, Want { me, place: i.place, level: i.level, why: &i.why, waits: None }))?;
        Ok(match became {
            Became::Has => AskedAccess { state: AccessState::Given, said: "You have this access.".into() },
            Became::Waits => AskedAccess {
                state: AccessState::Waiting,
                said: "Those who can give it were asked. Go on with something else, and ask the same again later."
                    .into(),
            },
            Became::Never(said) => AskedAccess { state: AccessState::Refused, said },
        })
    }
}

/// Whether the run that asks has read something from outside that nobody accepted, before or since.
fn is_from_outside(v: &View, a: &AccessAsk) -> Result<bool, Fault> {
    Ok(a.untrusted || a.run.as_ref().map_or(Ok(false), |r| v.is_untrusted_run(r))?)
}
/// Whether the actor can give it, and whether they can refuse it.
fn can(v: &View, a: &AccessAsk) -> Result<(bool, bool), Fault> {
    let Some(m) = v.get::<Member>(&a.agent)?.filter(|m| m.active) else { return Ok((false, false)) };
    let refuses = ops::may_change(v, &m)? || is_instead(v, a)?;
    let gives = refuses && v.level(&a.place)? >= Level::Manage;
    Ok((gives && (!is_from_outside(v, a)? || is_a_person(v)?), refuses))
}
/// Whether whoever asks answers for the person who would have to give it, and can give it themselves.
fn is_instead(v: &View, a: &AccessAsk) -> Result<bool, Fault> {
    let direct = v.as_system("only who answers for it", |v| direct(v, a))?;
    Ok(is_a_person(v)? && instead::is_mine(v, &direct, &a.place, Level::Manage)?)
}
pub(crate) fn is_a_person(v: &View) -> Result<bool, Fault> {
    let me = v.get::<Member>(&v.actor().member)?;
    Ok(v.actor().run.is_none() && me.is_some_and(|m| m.is_active_person()))
}
/// Access that an agent asked for, as whoever asks may see it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AccessAskOut {
    pub id: String,
    pub agent: String,
    pub agent_name: String,
    pub place: Scope,
    pub place_name: String,
    pub level: LevelName,
    /// Why, in the words of the agent. Absent if you may not see what it reads and does.
    pub why: Option<String>,
    /// It had read something from outside that nobody accepted, so its reason may come from there.
    pub untrusted: bool,
    /// It works outside of Plumbline, which does not know what it read before it asked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_outside: bool,
    pub at: u64,
    pub refused: Option<AccessRefused>,
    /// You can give it. You can refuse it if you answer for the agent.
    pub can_give: bool,
    /// Some of those who can give it, if you cannot.
    pub who_can: Vec<String>,
    /// It is for you to answer. If not, whoever answers for the agent can do it.
    pub for_you: bool,
    /// Why it is for you although you do not answer for the agent, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AskedIn {
    /// Only what this agent asked for.
    #[serde(default)]
    pub agent: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AccessAsks {
    pub items: Vec<AccessAskOut>,
}
operation!(Asked: AskedIn => AccessAsks, "agents.access_asked", "What agents asked for", "Access that agents you answer for asked for: what waits for an answer, and what was refused and can still be given.");
impl Query for Asked {
    fn run(v: &View, i: AskedIn) -> Result<AccessAsks, Fault> {
        let mut items = known(v)?;
        items.retain(|a| i.agent.as_ref().is_none_or(|only| *only == a.agent));
        Ok(AccessAsks { items })
    }
}
/// What the actor can do something about, what waits first, then the latest that was refused.
pub fn known(v: &View) -> Result<Vec<AccessAskOut>, Fault> {
    let all = v.as_system("only what they can answer is kept", |v| {
        let mut open = Vec::new();
        for a in v.by::<AccessAsk>("open", &(0u64,), None, usize::MAX)?.items {
            if is_open(v, &a)? && !has(v, &a)? {
                open.push(a);
            }
        }
        let mut refused = v.by::<AccessAsk>("open", &(1u64,), None, usize::MAX)?.items;
        refused.sort_by_key(|a| std::cmp::Reverse(a.refused.as_ref().map(|r| r.at)));
        open.extend(refused);
        Ok(open)
    })?;
    let mut out = Vec::new();
    let mut words_from_outside = false;
    for a in all {
        // A place that they cannot see is not named.
        let (can_give, can_refuse) = can(v, &a)?;
        if !can_refuse || v.level(&a.place)? < Level::Read {
            continue;
        }
        let told = match &a.run {
            Some(r) => v.may_know_run(r)?,
            None => true,
        };
        let untrusted = is_from_outside(v, &a)?;
        if told {
            // The reason can come from all that the run read, also for a run that is shown it (FAC-27).
            for place in a.run.as_ref().map_or(Ok(BTreeSet::new()), |r| v.read_by_run(r))? {
                v.note_read(&place)?;
            }
            words_from_outside |= untrusted;
        }
        let for_you = v.as_system("only whether it is for them", |v| is_for(v, &a, &v.actor().member.clone()))?;
        let because = v.as_system("only who answers for it", |v| {
            instead::because(v, &direct(v, &a)?, &a.place, Level::Manage, Some(a.at))
        })?;
        let mut who_can = if can_give { vec![] } else { v.who_manages(&a.place)? };
        who_can.retain(|m| !untrusted || m.is_active_person());
        out.push(AccessAskOut {
            agent_name: v.get::<Member>(&a.agent)?.map_or_else(String::new, |m| m.name),
            place_name: v.get::<Place>(&a.place.0)?.map_or_else(|| a.place.0.clone(), |p| p.name),
            id: a.id,
            agent: a.agent,
            place: a.place,
            level: a.level,
            why: told.then_some(a.why),
            untrusted,
            from_outside: a.run.is_none(),
            at: a.at,
            refused: a.refused,
            can_give,
            who_can: who_can.into_iter().map(|m| m.name).collect(),
            for_you,
            because,
        });
    }
    // Only now, because a run that has read such words answers nothing any more.
    if words_from_outside {
        v.note_untrusted();
    }
    Ok(out)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct GiveAskedIn {
    /// The identifiers, as `agents.access_asked` shows them.
    pub asks: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnsweredAccess {
    /// The agents that this was about.
    pub agents: Vec<String>,
}
operation!(GiveAsked: GiveAskedIn => AnsweredAccess, "agents.give_access", "Give the access", "Gives agents exactly the access that they asked for, until you take it back. Work that waits for it goes on by itself. You need to answer for the agent, or manage the organization, and manage the place.");
impl Command for GiveAsked {
    fn run(tx: &mut Tx, i: GiveAskedIn) -> Result<AnsweredAccess, Fault> {
        let mut agents = BTreeSet::new();
        for a in named(tx, &i.asks)? {
            give(tx, &a)?;
            settled(tx, &a, What::GaveAccess { place: a.place.clone() })?;
            agents.insert(a.agent);
        }
        Ok(AnsweredAccess { agents: agents.into_iter().collect() })
    }
}
/// What was asked for with these identifiers, for whoever may answer.
fn named(tx: &mut Tx, ids: &[String]) -> Result<Vec<AccessAsk>, Fault> {
    if ids.is_empty() || ids.len() > 100 {
        return Err(Fault::invalid("Name between 1 and 100 of them."));
    }
    let ids: BTreeSet<&String> = ids.iter().collect();
    let mut all = Vec::new();
    for id in ids {
        let found = tx.as_system("whether they may is decided next", |v| v.get::<AccessAsk>(id))?;
        let a =
            found.ok_or_else(|| Fault::not_found("such request. It may have been answered already, so look again"))?;
        if !can(tx, &a)?.1 || tx.level(&a.place)? < Level::Read {
            return Err(Fault::not_found("such request"));
        }
        all.push(a);
    }
    Ok(all)
}
fn give(tx: &mut Tx, a: &AccessAsk) -> Result<(), Fault> {
    tx.require(&a.place, Level::Manage)?;
    // Otherwise words from outside could talk one agent into asking, and another into giving.
    if is_from_outside(tx, a)? && !tx.actor().in_person {
        return Err(if is_a_person(tx)? {
            Fault::needs_person()
        } else {
            Fault::refuse(
                RefusalCode::Forbidden,
                "This agent had read something from outside that nobody accepted, so only a person can give it access. Leave it to the people who are asked.",
            )
        });
    }
    let agent = tx.get::<Agent>(&a.agent)?;
    if let Some(agent) = agent {
        let latest = tx.get::<AgentVersion>(&(agent.id.clone(), agent.version))?;
        let definition = with(agent.definition, &a.place, level(a.level));
        let text = latest.map(|l| l.text);
        let save = SaveIn { agent: Some(agent.id), text, definition: Some(definition), sponsor: None };
        // Whoever answers for someone else changes nothing of the agent but this, which they could give anyway.
        if is_instead(tx, a)? {
            tx.as_system("they manage the place, which was checked above", |tx| Save::run(tx, save))?;
        } else {
            Save::run(tx, save)?;
        }
    }
    if !has(tx, a)? {
        let to = Subject::Member(a.agent.clone());
        GiveAccess::run(tx, GiveAccessIn { place: a.place.clone(), to, level: a.level, why: None })?;
    }
    if !tx.as_system(WHY, |v| has(v, a))? {
        return Err(Fault::conflict(
            "Something else limits this agent to less there, so giving it would change nothing. Its page says what, under what it may do.",
        ));
    }
    if a.refused.is_some() {
        tx.as_system("whether they may was decided above", |tx| tx.remove(a))?;
        let e = AccessAnswered { ask: a.id.clone(), agent: a.agent.clone(), given: true };
        tx.emit(&a.place, &a.subject(), &e)?;
    }
    Ok(())
}
/// The same with this much at a place.
fn with(mut d: Definition, place: &Scope, needs: Level) -> Definition {
    if d.places().get(place).is_some_and(|l| *l >= needs) {
        return d;
    }
    for list in [&mut d.may.read, &mut d.may.write, &mut d.may.manage] {
        list.retain(|p| p != place);
    }
    match needs {
        Level::Manage => d.may.manage.push(place.clone()),
        Level::Write => d.may.write.push(place.clone()),
        _ => d.may.read.push(place.clone()),
    }
    d
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RefuseAskedIn {
    /// The identifiers, as `agents.access_asked` shows them.
    pub asks: Vec<String>,
    /// Why, or what to do instead. The agents are told.
    #[serde(default)]
    pub why: Option<String>,
}
operation!(RefuseAsked: RefuseAskedIn => AnsweredAccess, "agents.refuse_access", "Refuse the access", "Refuses agents the access that they asked for. They are told, go on without it, and cannot ask for the same again. You can still give it later.");
impl Command for RefuseAsked {
    fn run(tx: &mut Tx, i: RefuseAskedIn) -> Result<AnsweredAccess, Fault> {
        let why = i.why.map(|w| w.trim().to_owned()).filter(|w| !w.is_empty());
        if why.as_ref().is_some_and(|w| w.chars().count() > REASON) {
            return Err(Fault::invalid("Give the reason in 500 characters or fewer."));
        }
        let (by, at) = (tx.actor().author(), tx.now());
        let mut agents = BTreeSet::new();
        for mut a in named(tx, &i.asks)? {
            let waited = a.clone();
            let r = AccessRefused { by: by.clone(), at, why: why.clone() };
            let text = refused(&r);
            (a.refused, a.waits) = (Some(r), Vec::new());
            let e = AccessAnswered { ask: a.id.clone(), agent: a.agent.clone(), given: false };
            tx.as_system("whether they may was decided above", |tx| {
                tx.put(&a)?;
                tell(tx, &waited, &text, true)
            })?;
            tx.emit(&a.place, &a.subject(), &e)?;
            settled(tx, &a, What::RefusedAccess { place: a.place.clone() })?;
            agents.insert(a.agent);
        }
        Ok(AnsweredAccess { agents: agents.into_iter().collect() })
    }
}
/// Keeps for whoever answers for the agent what someone else decided.
fn settled(tx: &mut Tx, a: &AccessAsk, what: What) -> Result<(), Fault> {
    let whose = tx.as_system("only who answers for it", |v| direct(v, a))?;
    instead::settled(tx, &whose, &a.agent, a.run.as_deref(), what)
}
/// The name of the place that a request is about, for whoever can see that.
pub fn called(v: &View, id: &str) -> Result<Option<String>, Fault> {
    let found = v.as_system("only the name of the place is taken from it", |v| v.get::<AccessAsk>(&id.to_owned()))?;
    let Some(a) = found else { return Ok(None) };
    if v.level(&a.place)? < Level::Read {
        return Ok(None);
    }
    Ok(v.get::<Place>(&a.place.0)?.map(|p| format!("Access to {}", p.name)))
}
/// Who can end the waiting for it, for whoever may see the request.
pub fn who_answers(v: &View, a: &AccessAsk) -> Result<Vec<String>, Fault> {
    v.as_system("only who can give it, which a refusal says too", |v| {
        let mut able = sponsors(v, a)?.1;
        if !able.is_empty() {
            if instead::is_late(v, a.at) {
                instead::others(v, &mut able, &a.place, Level::Manage)?;
            }
            return Ok(able);
        }
        let managers = v.who_manages(&Scope::org())?.into_iter().filter(|m| m.is_active_person()).map(|m| m.id);
        let mut all = Vec::new();
        for m in managers {
            if v.level_for(&Actor::member(&m, "web"), &a.place)? >= Level::Manage {
                all.push(m);
            }
        }
        Ok(all)
    })
}
/// Who hears of a request: those who can answer it, or those who answer for the agent if nobody can.
pub fn asks_whom(v: &View, id: &str) -> Result<Vec<String>, Fault> {
    let Some(a) = v.get::<AccessAsk>(&id.to_owned())? else { return Ok(Vec::new()) };
    // One line tells of all who lack the same, so one message is enough: about whoever asked first. Several can
    // ask at once, and each is heard of only after that.
    let level = json!(a.level);
    for o in v.by::<AccessAsk>("open", &(0u64,), None, usize::MAX)?.items {
        if (o.at, &o.id) < (a.at, &a.id) && o.place == a.place && json!(o.level) == level && is_open(v, &o)? {
            return Ok(Vec::new());
        }
    }
    let (sponsors, able) = sponsors(v, &a)?;
    if !able.is_empty() {
        return Ok(able);
    }
    // Nobody who answers for it can give it, so those who manage the organization are asked too.
    let mut all = sponsors;
    for m in v.who_manages(&Scope::org())? {
        if !all.contains(&m.id) && v.level_for(&Actor::member(&m.id, "web"), &a.place)? >= Level::Manage {
            all.push(m.id);
        }
    }
    Ok(all)
}
/// Those who answer for the agent.
fn direct(v: &View, a: &AccessAsk) -> Result<Vec<String>, Fault> {
    Ok(match v.get::<Member>(&a.agent)?.and_then(|m| m.sponsor) {
        Some(Subject::Member(m)) => vec![m],
        Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
        None => Vec::new(),
    })
}
/// Those who answer for the agent, or whom they chose for that, and those of them who can give it.
fn sponsors(v: &View, a: &AccessAsk) -> Result<(Vec<String>, Vec<String>), Fault> {
    let all = instead::asked(v, &direct(v, a)?, &a.place, Level::Manage)?;
    let mut able = Vec::new();
    for m in &all {
        if v.level_for(&Actor::member(m, "web"), &a.place)? >= Level::Manage {
            able.push(m.clone());
        }
    }
    Ok((all, able))
}
/// Those who manage the organization are asked only where nobody who answers for the agent can give it, or did so
/// for a day.
fn is_for(v: &View, a: &AccessAsk, who: &str) -> Result<bool, Fault> {
    let (all, able) = sponsors(v, a)?;
    Ok(able.is_empty() || instead::is_late(v, a.at) || all.iter().any(|m| m == who))
}
