//! Making agents, and looking at them (FAC-1).

use crate::definition::{self, Definition, Problem, millionths};
use crate::uses::ModelUse;
use crate::{added, event, operation, providers, work};
use ::access::model::MemberAdded;
use kernel::access::names::LevelName;
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use workflows::model::Money;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Check>()
        .command::<Save>()
        .command::<Another>()
        .event::<BeginsLike>()
        .query::<List>()
        .query::<Get>()
        .query::<Versions>()
        .event::<Saved>()
}
event!(Saved "agent.saved" "An agent was described, or its description was changed." { agent: String, version: u64 });

/// What an agent that Plumbline runs is, beside its member record, which says who it is and who
/// answers for it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Agent {
    /// The same as its member.
    pub id: String,
    /// The version it works by. Versions count from 1.
    pub version: u64,
    pub definition: Definition,
}
impl Record for Agent {
    const TABLE: &'static str = "agent";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.id.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// One saved text of an agent. Never changed afterwards.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AgentVersion {
    pub agent: String,
    pub number: u64,
    /// As it was written, with its comments.
    pub text: String,
    pub by: kernel::Author,
    pub at: u64,
}
impl Record for AgentVersion {
    const TABLE: &'static str = "agent_version";
    const WRITE: Level = Level::Manage;
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.agent.clone(), self.number)
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("latest", (&self.agent, u64::MAX - self.number))]
    }
}

pub(crate) fn is_op(v: &View, name: &str) -> bool {
    if let Some(tool) = name.strip_prefix('@') {
        return crate::connections::is_tool(v, tool);
    }
    let ops = &v.registry().ops;
    match name.strip_suffix(".*") {
        Some(area) => ops.keys().any(|o| o.split_once('.').is_some_and(|(a, _)| a == area)),
        None => ops.contains_key(name),
    }
}
pub(crate) fn problems(v: &View, d: &Definition) -> Result<Vec<Problem>, Fault> {
    let mut known = Vec::new();
    for m in [&d.model, &d.fallback].into_iter().flatten() {
        // Without any provider, an agent can be described already.
        let none = providers::find(v, ModelUse::Agents, None)?.is_none();
        if none || providers::find(v, ModelUse::Agents, Some(m))?.is_some() {
            known.push(m.clone());
        }
    }
    let mut found = definition::problems(d, &|o| is_op(v, o), &|m| known.iter().any(|k| k == m));
    if let Some(name) = &d.program
        && let Some(message) = crate::program::problem(v, name, d)?
    {
        found.push(Problem { line: None, field: "program".into(), message });
    }
    Ok(found)
}

/// Either of the two. The other is worked out from it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentCheckIn")]
pub struct CheckIn {
    #[serde(default)]
    pub text: Option<String>,
    /// If `text` is given too, it is changed to say this, and its comments stay.
    #[serde(default)]
    pub definition: Option<Definition>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentChecked")]
pub struct Checked {
    pub text: String,
    /// Absent if the text cannot be read.
    pub definition: Option<Definition>,
    pub problems: Vec<Problem>,
}
operation!(Check: CheckIn => Checked, "agents.check", "Check an agent", "Finds the mistakes in the description of an agent without saving it, and turns its text into a form or a form into text.");
impl Query for Check {
    fn run(v: &View, i: CheckIn) -> Result<Checked, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let (text, read) = either(i.text, i.definition)?;
        Ok(match read {
            Err(p) => Checked { text, definition: None, problems: vec![p] },
            Ok(d) => Checked { text, problems: problems(v, &d)?, definition: Some(d) },
        })
    }
}

/// An agent is given as text or as a form. This is both. With both, the form says what the agent
/// becomes, and the text what it was written as, so that comments stay.
pub(crate) fn either(
    text: Option<String>,
    form: Option<Definition>,
) -> Result<(String, Result<Definition, Problem>), Fault> {
    match (text, form) {
        (Some(t), None) => Ok((t.clone(), definition::read(&t))),
        (None, Some(d)) => Ok((definition::write(&d).map_err(Fault::invalid)?, Ok(d))),
        (Some(t), Some(d)) => Ok((workflows::rewrite::rewrite(&t, &d).map_err(Fault::invalid)?, Ok(d))),
        (None, None) => Err(Fault::invalid("Give the text of the agent, or its definition.")),
    }
}

/// The agent as it was in one of its versions. Absent if there is no such version.
pub(crate) fn at_version(v: &View, agent: &str, number: u64) -> Result<Option<Agent>, Fault> {
    let saved = v.get::<AgentVersion>(&(agent.to_owned(), number))?;
    let read = saved.map(|s| definition::read(&s.text)).transpose();
    let read = read.map_err(|p| Fault::Broken(format!("agents: a saved version cannot be read: {}", p.message)))?;
    Ok(read.map(|definition| Agent { id: agent.to_owned(), version: number, definition }))
}
pub(crate) fn member(v: &View, id: &str) -> Result<Member, Fault> {
    let found = v.get::<Member>(&id.to_owned())?;
    found.filter(|m| m.is_agent()).ok_or_else(|| Fault::not_found("such agent"))
}
/// Whether the actor answers for an agent: they are its sponsor, or in the team that is.
pub(crate) fn answers_for(v: &View, agent: &Member) -> Result<bool, Fault> {
    does_answer_for(v, &v.actor().member, agent)
}
pub(crate) fn does_answer_for(v: &View, who: &str, agent: &Member) -> Result<bool, Fault> {
    Ok(match &agent.sponsor {
        Some(Subject::Member(s)) => s == who,
        Some(Subject::Team(t)) => v.is_in_team(who, t)?,
        None => false,
    })
}
/// Versions in a row with the same model, instructions and tools.
pub struct Era {
    pub first: u64,
    pub last: u64,
    pub at: u64,
}
/// What an agent was over time, the latest first. A change of its name, limits or what it may reach starts
/// no new one: its record is about how it works. Not more than the last 200 versions.
pub fn eras(v: &View, agent: &str) -> Result<Vec<Era>, Fault> {
    let mut out: Vec<Era> = Vec::new();
    let mut last = None;
    for a in v.by::<AgentVersion>("latest", &(agent,), None, 200)?.items {
        let is = definition::read(&a.text)
            .ok()
            .map(|d| (d.model, d.fallback, d.effort, d.tools, d.helpers, d.hands, d.machine, d.memory, d.instructions));
        match out.last_mut() {
            Some(e) if is == last => (e.first, e.at) = (a.number, a.at),
            _ => out.push(Era { first: a.number, last: a.number, at: a.at }),
        }
        last = is;
    }
    Ok(out)
}
/// What an agent is limited to by what it is now, for the workflows that it had a part in (CODE-18).
pub fn limits(v: &View, agent: &str) -> Result<Option<Caps>, Fault> {
    Ok(v.get::<Agent>(&agent.to_owned())?.map(|a| a.definition.caps()))
}
/// Whether the actor may change what an agent is. Never an agent for itself or one it made (ACC-12),
/// nor one that may do what it may not (CODE-18), and never a run that read something from outside.
pub fn may_change(v: &View, agent: &Member) -> Result<bool, Fault> {
    let actor = v.actor();
    let Some(me) = v.get::<Member>(&actor.member)?.filter(|m| m.active) else { return Ok(false) };
    let its_own = me.is_agent() && (me.id == agent.id || agent.created_by.as_ref() == Some(&me.id));
    // The level narrows with the token or run, so a limited one does not carry its owner's right.
    let level = v.level(&Scope::org())?;
    // What it does counts against the budget of whoever added it, so that is not its to change either.
    let above = || Ok::<_, Fault>(v.added_by(&me.id)?.contains(&agent.id));
    if its_own || (me.is_agent() && (above()? || !v.beyond(&agent.id)?.is_empty())) {
        return Ok(false);
    }
    Ok(!v.in_untrusted_run()
        && (level >= Level::Manage || (level >= Level::Read && !me.is_agent() && answers_for(v, agent)?)))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentSaveIn")]
pub struct SaveIn {
    /// To change an agent there is. A new one if left out.
    #[serde(default)]
    pub agent: Option<String>,
    /// The agent as text.
    #[serde(default)]
    pub text: Option<String>,
    /// The agent as data. If `text` is given too, that is changed to say this, and what else is
    /// written there stays.
    #[serde(default)]
    pub definition: Option<Definition>,
    /// Who answers for a new agent. You, if left out.
    #[serde(default)]
    pub sponsor: Option<Subject>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentSaved")]
pub struct SaveOut {
    pub agent: Agent,
    /// Places the agent asks for and cannot reach yet, because you do not manage them. Someone who
    /// does can give it access.
    pub waits_for: Vec<Scope>,
}
operation!(Save: SaveIn => SaveOut, "agents.save", "Save agent", "Creates an agent from its text or its form, or saves a new version of one. You answer for an agent you create, and it can never do more than you can. Where you manage a place it asks for, it is given access there.");
impl Command for Save {
    fn run(tx: &mut Tx, i: SaveIn) -> Result<SaveOut, Fault> {
        let refuse = |why: &str| Fault::refuse(RefusalCode::Forbidden, why);
        let (text, read) = either(i.text, i.definition)?;
        let d = match read {
            Err(p) => Err(vec![p]),
            Ok(d) => match problems(tx, &d)? {
                all if all.is_empty() => Ok(d),
                all => Err(all),
            },
        };
        let d = d.map_err(|all| {
            let first = all.first().map(|p| p.message.clone()).unwrap_or_default();
            Fault::invalid(format!("This agent has mistakes. {first}")).with(json!({ "problems": all }))
        })?;
        let me = tx.get::<Member>(&tx.actor().member.clone())?.filter(|m| m.active);
        let me = me.ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "Sign in to do this."))?;
        may_have(tx, &d)?;
        let (m, old) = match &i.agent {
            Some(id) => {
                let m = member(tx, id)?;
                if !m.active {
                    return Err(Fault::conflict("This agent was removed."));
                }
                if !may_change(tx, &m)? {
                    return Err(refuse(
                        "Only the person who answers for this agent, or someone who manages the organization, can change it.",
                    ));
                }
                (m, tx.get::<Agent>(id)?)
            }
            None => (create(tx, &me, &d, i.sponsor)?, None),
        };
        let mut now = Member { name: d.name.trim().to_owned(), ..m.clone() };
        if now.name != m.name || i.agent.is_none() {
            ::access::members::is_new_name(tx, &now.name)?;
        }
        if me.is_agent() && i.agent.is_some() {
            now.changed_by.insert(me.id.clone());
        }
        if now != m || i.agent.is_none() {
            tx.as_system("whether they may was decided above", |tx| tx.put(&now))?;
        }
        added::changed(tx, &m.id, i.agent.is_none())?;
        let waits_for = give(tx, &m, old.as_ref().map(|a| &a.definition), &d)?;
        budget(tx, &m.id, old.as_ref().map(|a| &a.definition), &d)?;
        let a = Agent { id: m.id.clone(), version: old.map_or(1, |a| a.version + 1), definition: d };
        let v = AgentVersion { agent: a.id.clone(), number: a.version, text, by: tx.actor().author(), at: tx.now() };
        tx.as_system("whether they may was decided above", |tx| {
            tx.put(&v)?;
            tx.put(&a)
        })?;
        tx.emit(&Scope::org(), &::access::model::subject(&a.id), &Saved { agent: a.id.clone(), version: a.version })?;
        Ok(SaveOut { agent: a, waits_for })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnotherIn {
    /// The agent that the new one is like.
    pub agent: String,
    /// What the new one is called.
    pub name: String,
}
event!(BeginsLike "agent.begins_like" "An agent was added that is like another one, and has the same skills." { agent: String, like: String });
operation!(Another: AnotherIn => SaveOut, "agents.another", "Add another like it", "Adds an agent with the instructions, tools, places, limits and skills of one that is there. What people kept in its instructions goes along. What it remembers from its own tasks does not. You answer for the new one, and it can never do more than you can.");
impl Command for Another {
    fn run(tx: &mut Tx, i: AnotherIn) -> Result<SaveOut, Fault> {
        let page = Get::run(tx, WhichAgent { agent: i.agent, version: None })?;
        let Some((agent, text)) = page.agent.zip(page.text).filter(|_| page.member.active) else {
            return Err(Fault::conflict(
                "There is no whole description of this agent for you: it was retired, works outside of Plumbline, or has access to a place that you cannot see. Describe a new one instead.",
            ));
        };
        let definition = Definition { name: i.name.trim().to_owned(), ..agent.definition };
        let new = SaveIn { agent: None, text: Some(text), definition: Some(definition), sponsor: None };
        let out = Save::run(tx, new)?;
        let said = BeginsLike { agent: out.agent.id.clone(), like: page.member.id };
        tx.emit(&Scope::org(), &::access::model::subject(&said.agent), &said)?;
        Ok(out)
    }
}
/// Nobody describes an agent that asks for more than they have.
pub(crate) fn may_have(v: &View, d: &Definition) -> Result<(), Fault> {
    for (place, level) in d.places() {
        if v.level(&place)? < level {
            let level = json!(LevelName::from(level));
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!(
                    "This agent asks for {} access to {}, which you do not have yourself. Remove it, or ask someone who has it to save the agent.",
                    level.as_str().unwrap_or_default(),
                    place.0
                ),
            ));
        }
    }
    Ok(())
}
/// A new agent. Any member can make one that they answer for themselves, because it can never do
/// more than they can. Others need to manage the organization.
fn create(tx: &mut Tx, me: &Member, d: &Definition, sponsor: Option<Subject>) -> Result<Member, Fault> {
    let own = match (&me.sponsor, me.is_agent()) {
        (Some(s), true) => s.clone(),
        _ => Subject::Member(me.id.clone()),
    };
    let sponsor = sponsor.unwrap_or_else(|| own.clone());
    let level = tx.level(&Scope::org())?;
    let member = matches!(me.role, Role::Owner | Role::Admin | Role::Member) && level >= Level::Read;
    if level < Level::Manage && (me.is_agent() || !member || sponsor != own) {
        tx.require(&Scope::org(), Level::Manage)?;
    }
    if level < Level::Manage && tx.policy(&Scope::org())?.from.iter().any(|p| p.allows.agents.added_by_managers) {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "In this organization, only people who manage it can add agents. Ask one of them to add this one for you.",
        ));
    }
    if tx.in_untrusted_run() {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            "This run has read something from outside that nobody accepted, so it cannot create an agent. Ask a person to accept it, or to create the agent.",
        ));
    }
    let mut m = Member::new(tx.new_id(), d.name.trim().to_owned(), MemberKind::Agent, Role::Member);
    m.created_by = Some(me.id.clone());
    m.sponsor = Some(sponsor);
    if tx.is_paused(&m)? {
        return Err(Fault::invalid(
            "Whoever answers for an agent has to be a person in the organization, or a team with a person in it.",
        ));
    }
    tx.emit(&Scope::org(), &::access::model::subject(&m.id), &MemberAdded { member: m.id.clone() })?;
    Ok(m)
}
/// Gives the agent access to the places it asks for where the actor manages them, and takes it
/// back from places it no longer asks for. An agent never gives more to one that it created, so that
/// waits for a person (ACC-12).
fn give(tx: &mut Tx, m: &Member, old: Option<&Definition>, new: &Definition) -> Result<Vec<Scope>, Fault> {
    let mut wanted = new.places();
    let before = old.map(Definition::places).unwrap_or_default();
    for p in before.keys() {
        wanted.entry(p.clone()).or_insert(Level::None);
    }
    let by = tx.actor().member.clone();
    let own = m.created_by.as_ref() == Some(&by) && tx.get::<Member>(&by)?.is_some_and(|b| b.is_agent());
    let mut waits_for = Vec::new();
    for (place, level) in wanted {
        if place == Scope::org() {
            continue;
        }
        let grant = Subject::Member(m.id.clone());
        let (kind, id) = grant.parts();
        let given =
            tx.as_system("only to compare", |tx| tx.get::<Grant>(&(place.0.clone(), kind.to_owned(), id.to_owned())))?;
        let given = given.map_or(Level::None, |g| g.level);
        // More than it asks for was given by someone else, for a reason of theirs.
        if given == level || (given > level && before.get(&place) != Some(&given)) {
            continue;
        }
        if tx.level(&place)? >= Level::Manage && !(own && level > given) {
            let why = Some("Its definition asks for less now.".to_owned());
            let i = ::access::teams::GiveAccessIn { place, to: grant, level: level.into(), why };
            ::access::teams::GiveAccess::run(tx, i)?;
        } else if level > Level::None && tx.level_for(&Actor::member(&m.id, "run"), &place)? < level {
            waits_for.push(place);
        }
    }
    Ok(waits_for)
}
fn budget(tx: &mut Tx, agent: &str, old: Option<&Definition>, new: &Definition) -> Result<(), Fault> {
    const MONTH: u64 = 30 * 86_400_000;
    let id = work::budget_of(agent);
    let limit = new.limits.dollars_a_month;
    if old.is_some_and(|o| o.limits.dollars_a_month == limit) {
        return Ok(());
    }
    let has = tx.get::<Money>(&id)?;
    tx.as_system("whoever may change an agent may change what it spends", |tx| match (limit, has) {
        (Some(d), has) => {
            let fresh = Money {
                id,
                place: Scope::org(),
                limit: 0,
                spent: 0,
                aside: 0,
                period: Some(MONTH),
                since: tx.now(),
                told: workflows::model::Told::Little,
                extra: 0,
                first: vec![],
            };
            let mut m = has.map_or(fresh, |m| m.at(tx.now()));
            // Someone may have set it for each day or week.
            m.period = Some(MONTH);
            (m.extra, m.first) = (0, vec![]);
            m.set(m.budget().with_limit(millionths(d)));
            m.told = rules::budget::used(m.budget(), false).into();
            tx.put(&m)
        }
        (None, Some(m)) => tx.remove(&m),
        (None, None) => Ok(()),
    })?;
    let was = old.map(|o| o.limits.dollars_a_month);
    let is_more = matches!((was, limit), (Some(Some(was)), is) if is.is_none_or(|is| is > was));
    if is_more { workflows::engine::has_more(tx, &work::budget_of(agent)) } else { Ok(()) }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentsIn")]
pub struct ListIn {
    /// Only agents that Plumbline runs and that may use this operation, such as `tickets.claim`.
    #[serde(default)]
    pub able: Option<String>,
    /// Where they have to be able to change things.
    #[serde(default)]
    pub place: Option<Scope>,
}
/// Whether an agent that Plumbline runs can do what is asked for.
fn is_able(v: &View, a: Option<&Agent>, i: &ListIn) -> Result<bool, Fault> {
    if i.able.is_none() && i.place.is_none() {
        return Ok(true);
    }
    let Some(a) = a else { return Ok(false) };
    let caps = a.definition.caps();
    let there = i.place.as_ref().map(|p| {
        let level = v.level_for(&Actor::member(&a.id, "run"), p)?;
        Ok::<_, Fault>(level.min(caps.at(p)) >= Level::Write)
    });
    Ok(i.able.as_ref().is_none_or(|o| caps.allows(o)) && there.unwrap_or(Ok(true))?)
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AgentListed")]
pub struct Listed {
    pub member: Member,
    pub about: String,
    pub model: Option<String>,
    /// Plumbline does not run it. It works elsewhere, and joins with an access token.
    pub outside: bool,
    /// Nobody answers for it now, so it can do nothing.
    pub paused: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "Agents")]
pub struct ListOut {
    pub items: Vec<Listed>,
    /// Whether any model provider is connected. Without one, agents that Plumbline runs cannot work.
    pub can_think: bool,
}
operation!(List: ListIn => ListOut, "agents.list", "Agents", "The agents of the organization: what each is for, the model it thinks with, and who answers for it.");
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<ListOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let mut items = Vec::new();
        for m in v.list::<Member>(&(), None, usize::MAX)?.items {
            if !m.is_agent() || !m.active {
                continue;
            }
            let a = v.get::<Agent>(&m.id)?;
            if !is_able(v, a.as_ref(), &i)? {
                continue;
            }
            let d = a.as_ref().map(|a| &a.definition);
            items.push(Listed {
                about: d.map(|d| d.about.clone()).unwrap_or_default(),
                model: d.and_then(|d| d.model.clone()),
                outside: a.is_none(),
                paused: v.is_paused(&m)? || used_up(v, &m.id)?.is_some(),
                member: m,
            });
        }
        items.sort_by(|a, b| a.member.name.cmp(&b.member.name));
        Ok(ListOut { items, can_think: providers::find(v, ModelUse::Agents, None)?.is_some() })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichAgent {
    pub agent: String,
    /// An earlier version. The one it works by now if left out.
    #[serde(default)]
    pub version: Option<u64>,
}
/// An agent may cost no more for now.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsedUp {
    /// Its budget starts again then, and its work goes on. Absent if only someone who raises it can help.
    pub until: Option<u64>,
}
fn used_up(v: &View, agent: &str) -> Result<Option<UsedUp>, Fault> {
    let budget = v.as_system("whoever sees an agent is told that it may cost no more, and not how much", |v| {
        Ok(v.get::<Money>(&work::budget_of(agent))?.map(|b| b.at(v.now())))
    })?;
    let budget = budget.filter(|b| b.told == workflows::model::Told::Up);
    Ok(budget.map(|b| UsedUp { until: b.period.map(|p| b.since.saturating_add(p)) }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentPage {
    pub member: Member,
    /// Absent for an agent that works outside Plumbline.
    pub agent: Option<Agent>,
    /// Its text. Absent if it names places you cannot see.
    pub text: Option<String>,
    pub paused: bool,
    /// Everything that holds it itself. It goes on when all of it is over.
    pub holds: Vec<AgentHold>,
    /// Something it had to do did not fit in what it may cost, so its work waits.
    #[serde(default)]
    pub used_up: Option<UsedUp>,
    /// Why it cannot think now, such as that no connected provider has its model. Absent if it can.
    #[serde(default)]
    pub no_model: Option<String>,
    /// You can pause it and let it go on.
    pub can_pause: bool,
    /// Which agents added or changed it, and what it added or changed itself.
    pub tree: added::Tree,
    pub can_change: bool,
    /// Pass as `expect` for `member:` and its identifier when changing it.
    pub at: u64,
}
operation!(Get: WhichAgent => AgentPage, "agents.get", "Agent", "One agent: how it should work, its model, what it may use and where, its limits, and who answers for it.");
impl Query for Get {
    fn run(v: &View, i: WhichAgent) -> Result<AgentPage, Fault> {
        let m = member(v, &i.agent)?;
        let mut agent = v.get::<Agent>(&m.id)?;
        let mut text = None;
        if let Some(a) = &mut agent {
            let number = i.version.unwrap_or(a.version);
            let saved = v.get::<AgentVersion>(&(a.id.clone(), number))?;
            let saved = saved.ok_or_else(|| Fault::not_found("such version"))?;
            let d = definition::read(&saved.text);
            let mut d = d.map_err(|p| Fault::Broken(format!("an agent cannot be read: {}", p.message)))?;
            let mut hidden = false;
            for list in [&mut d.may.read, &mut d.may.write, &mut d.may.manage] {
                for p in std::mem::take(list) {
                    if v.level(&p)? >= Level::Read { list.push(p) } else { hidden = true }
                }
            }
            text = (!hidden).then_some(saved.text);
            (a.version, a.definition) = (number, d);
        }
        let at = v.version(&::access::model::subject(&m.id))?;
        Ok(AgentPage {
            at,
            used_up: used_up(v, &m.id)?,
            no_model: match &agent {
                Some(a) => work::choose(v, &a.definition)?.err(),
                None => None,
            },
            paused: v.is_paused(&m)?,
            holds: v.holds(&m.id)?,
            can_pause: crate::pause::may_pause(v, &m)?,
            can_change: m.active && may_change(v, &m)?,
            tree: added::tree(v, &m)?,
            member: m,
            agent,
            text,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentVersionLine {
    pub number: u64,
    pub by: kernel::Author,
    pub at: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AgentVersions {
    pub items: Vec<AgentVersionLine>,
}
operation!(Versions: WhichAgent => AgentVersions, "agents.versions", "Versions of an agent", "Every version of an agent, newest first, with who saved it and when.");
impl Query for Versions {
    fn run(v: &View, i: WhichAgent) -> Result<AgentVersions, Fault> {
        let m = member(v, &i.agent)?;
        let all = v.by::<AgentVersion>("latest", &(&m.id,), None, 1000)?.items;
        let line = |a: AgentVersion| AgentVersionLine { number: a.number, by: a.by, at: a.at };
        Ok(AgentVersions { items: all.into_iter().map(line).collect() })
    }
}
