//! Workflows that come with the product, with the agents that work in them (FAC-20). Each is a file
//! in `ready/`, written in the same text as anyone's own. Adding one makes ordinary agents and an
//! ordinary workflow, which people then change like any other.

use crate::definition::{self, Definition, Hand};
use crate::ops::{Agent, Save, SaveIn};
use crate::{operation, work};
use kernel::access::Place;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use workflows::ops as flows;
use workflows::quick::{self, Tools};

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().command::<Add>()
}

macro_rules! files {
    ($($id:literal)*) => { [$(($id, include_str!(concat!("../ready/", $id, ".toml")))),*] };
}
/// In the order they are shown.
const FILES: [(&str, &str); 15] = files!(
    "ticket-to-pull" "fix-check" "merge-conflict" "chat-bug"
    "review-pull" "missing-evidence" "security-review"
    "triage" "goal-to-tickets" "weekly-summary"
    "dependencies" "unreliable-tests" "documentation" "release-notes"
    "incident"
);

/// What it has to be told before it can be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ReadyMadeAsks")]
pub enum Asks {
    Team,
    Repo,
    Channel,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ReadyMadeGroup")]
pub enum Group {
    Code,
    Review,
    Tickets,
    Upkeep,
    Operations,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    about: String,
    group: Group,
    asks: Vec<Asks>,
    /// Which of those it belongs to.
    at: Asks,
    agents: Vec<Made>,
    workflow: Text,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Made {
    /// What the workflow calls it.
    key: String,
    text: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Text {
    text: String,
}
fn read(text: &str) -> Result<File, Fault> {
    toml::from_str(text).map_err(|e| Fault::Broken(format!("agents: a ready-made workflow cannot be read: {e}")))
}

/// Puts values in place of `<<name>>`. Every value is an identifier or was checked to be as harmless.
fn fill(text: &str, values: &BTreeMap<String, String>) -> String {
    values.iter().fold(text.to_owned(), |text, (name, value)| text.replace(&format!("<<{name}>>"), value))
}

/// Puts what the code of a repository needs into these texts: an image with its programs for an agent
/// that runs commands, and for its workflow where they fetch from. Whoever adds it sees both, and
/// changes them like the rest.
fn equip(f: &mut File, tools: &Tools) {
    for a in &mut f.agents {
        let own = definition::read(&a.text).is_ok_and(|d| d.hands.contains(&Hand::Run) && d.machine.image.is_none());
        if own {
            a.text = format!("{}\n\n[machine]\nimage = {}\n", a.text.trim_end(), json!(tools.image));
        }
    }
    let has = workflows::definition::read(&f.workflow.text).is_ok_and(|d| !d.may.reach.is_empty());
    if !has && !tools.reach.is_empty() {
        let reach = format!("[may]\nreach = {}\n", json!(tools.reach));
        f.workflow.text = f.workflow.text.replacen("[may]\n", &reach, 1);
    }
}

/// Whether everything it uses is there: an organization can run without some areas.
fn is_whole(v: &View, f: &File) -> bool {
    let nothing = BTreeMap::new();
    f.agents.iter().all(|a| {
        definition::read(&fill(&a.text, &nothing)).is_ok_and(|d| d.tools.iter().all(|t| crate::ops::is_op(v, t)))
    }) && workflows::definition::read(&f.workflow.text).is_ok_and(|d| {
        d.on.iter().filter_map(|t| t.event.as_ref()).all(|e| v.registry().events.contains_key(e.as_str()))
    })
}

/// A few of these texts, workflows or agents, to show a model what a good one looks like.
pub(crate) fn examples(v: &View, workflows: bool) -> Result<Vec<String>, Fault> {
    let mut all = Vec::new();
    for (_, text) in FILES {
        let f = read(text)?;
        if all.len() == 3 || !is_whole(v, &f) {
            continue;
        }
        let known = ["team", "repo", "channel"].into_iter();
        let mut values: BTreeMap<String, String> = known
            .flat_map(|k| {
                let id = |part: &str| (format!("{k}.{part}"), "example".to_owned());
                [(k.to_owned(), format!("{k}:example")), id("id"), id("name")]
            })
            .chain([("zone".to_owned(), "UTC".to_owned())])
            .collect();
        for a in &f.agents {
            let name = definition::read(&a.text).map(|d| d.name).unwrap_or_default();
            values.insert(a.key.clone(), name);
        }
        let text = if workflows { Some(&f.workflow.text) } else { f.agents.first().map(|a| &a.text) };
        all.extend(text.map(|t| fill(t, &values)));
    }
    Ok(all)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReadyMadeIn")]
pub struct ListIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyMade {
    pub items: Vec<ReadyMadeWorkflow>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyMadeWorkflow {
    pub id: String,
    pub name: String,
    pub about: String,
    pub group: Group,
    /// What has to be given to add it.
    pub asks: Vec<Asks>,
    /// What starts it, in words.
    pub starts: Vec<String>,
    /// The agents that work in it.
    pub agents: Vec<ReadyMadeAgent>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyMadeAgent {
    pub name: String,
    pub about: String,
    /// The most one task may cost, in dollars.
    pub dollars: Option<f64>,
}
operation!(List: ListIn => ReadyMade, "agents.ready_made", "Ready-made workflows", "Workflows that you can add as they are, with the agents that work in them. Once added, they are yours to change.");
impl Query for List {
    fn run(v: &View, _: ListIn) -> Result<ReadyMade, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let mut items = Vec::new();
        for (id, text) in FILES {
            let f = read(text)?;
            if !is_whole(v, &f) {
                continue;
            }
            let agents: Vec<Definition> = f.agents.iter().filter_map(|a| definition::read(&a.text).ok()).collect();
            let d = workflows::definition::read(&f.workflow.text).unwrap_or_default();
            let starts = d.on.iter().map(|t| match (&t.event, &t.schedule) {
                (Some(e), _) => v.registry().events.get(e.as_str()).map_or(e.clone(), |known| known.about.to_owned()),
                (_, Some(_)) => "On a schedule.".into(),
                _ => "Someone starts it by hand.".into(),
            });
            items.push(ReadyMadeWorkflow {
                id: id.into(),
                starts: starts.collect(),
                name: f.name,
                about: f.about,
                group: f.group,
                asks: f.asks,
                agents: agents
                    .into_iter()
                    .map(|a| ReadyMadeAgent { name: a.name, about: a.about, dollars: a.limits.dollars })
                    .collect(),
            });
        }
        Ok(ReadyMade { items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ReadyMadeAddIn")]
pub struct AddIn {
    /// Which one, by its `id`.
    pub ready_made: String,
    /// Such as `team:core`.
    #[serde(default)]
    pub team: Option<Scope>,
    /// Such as `repo:site`.
    #[serde(default)]
    pub repo: Option<Scope>,
    #[serde(default)]
    pub channel: Option<Scope>,
    /// The time zone of its schedule, such as `America/Argentina/Buenos_Aires`. UTC if left out.
    #[serde(default)]
    pub zone: Option<String>,
    /// Turn it on at once. If not, you can look at it and change it first.
    #[serde(default)]
    pub turn_on: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReadyMadeAdded {
    pub workflow: workflows::model::Workflow,
    /// The agents that work in it. Those there already that could do the work are used again.
    pub agents: Vec<Agent>,
    /// Places its agents cannot reach yet, because you do not manage them. Someone who does can
    /// give them access.
    pub waits_for: Vec<Scope>,
}
operation!(Add: AddIn => ReadyMadeAdded, "agents.add_ready_made", "Add ready-made workflow", "Creates a workflow that comes with the product, and the agents that work in it. You answer for both. It starts nothing until it is turned on.");
impl Command for Add {
    fn run(tx: &mut Tx, i: AddIn) -> Result<ReadyMadeAdded, Fault> {
        let text = FILES.iter().find(|(id, _)| *id == i.ready_made).map(|(_, text)| *text);
        let mut f = read(text.ok_or_else(|| Fault::not_found("such ready-made workflow"))?)?;
        if !is_whole(tx, &f) {
            return Err(Fault::conflict("This one needs a part of the product that is not there."));
        }
        let mut values = BTreeMap::new();
        for ask in f.asks.clone() {
            let (name, kind, given) = match ask {
                Asks::Team => ("team", "team:", &i.team),
                Asks::Repo => ("repo", "repo:", &i.repo),
                Asks::Channel => ("channel", "channel:", &i.channel),
            };
            let what = if name == "repo" { "repository" } else { name };
            let place = given.as_ref().ok_or_else(|| Fault::invalid(format!("Say which {what} it is for.")))?;
            let known = tx.level(place)? >= Level::Read && tx.get::<Place>(&place.0)?.is_some();
            let id = place.0.strip_prefix(kind).filter(|_| known);
            let id = id.ok_or_else(|| Fault::not_found(&format!("such {what}")))?;
            if name == "repo" {
                if let Some(tools) = quick::tools(tx, id)? {
                    equip(&mut f, &tools);
                }
                // People read it, and agents clone by it. A name it had before still leads to it.
                let called = tx.get::<Place>(&place.0)?.map(|p| p.name);
                let plain = |n: &String| n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
                values.insert("repo.name".into(), called.filter(plain).unwrap_or_else(|| id.to_owned()));
            }
            values.insert(name.to_owned(), place.0.clone());
            values.insert(format!("{name}.id"), id.to_owned());
        }
        let zone = i.zone.unwrap_or_else(|| "UTC".into());
        if workflows::schedule::read("0 6 * * 1", Some(&zone)).is_err() {
            return Err(Fault::invalid("There is no such time zone. Give one such as Europe/Madrid."));
        }
        values.insert("zone".into(), zone);

        let (mut agents, mut waits_for) = (Vec::new(), Vec::new());
        for a in &f.agents {
            let (made, waits) = agent(tx, &fill(&a.text, &values))?;
            values.insert(a.key.clone(), made.id.clone());
            values.insert(format!("{}.name", a.key), made.definition.name.clone());
            agents.push(made);
            waits_for.extend(waits);
        }
        let place = match f.at {
            Asks::Team => i.team,
            Asks::Repo => i.repo,
            Asks::Channel => i.channel,
        };
        let text = fill(&f.workflow.text, &values).trim_start().to_owned();
        let mut workflow = flows::Save::run(tx, flows::SaveIn { workflow: None, place, text, on: false })?;
        if i.turn_on {
            workflow = flows::TurnOn::run(tx, flows::WhichWorkflow { workflow: workflow.id })?;
        }
        waits_for.dedup();
        Ok(ReadyMadeAdded { workflow, agents, waits_for })
    }
}

/// Whether an agent that is there can do everything that the ready-made one could. How people have
/// changed its instructions since does not matter: that is how they want it to work.
fn does_for(has: &Definition, wanted: &Definition) -> bool {
    let places = has.places();
    let covers = |t: &String| {
        let area = t.split_once('.').map_or(t.as_str(), |(area, _)| area);
        has.tools.iter().any(|h| h == t || *h == format!("{area}.*"))
    };
    wanted.tools.iter().all(covers)
        && wanted.hands.iter().all(|h| has.hands.contains(h))
        && wanted.places().iter().all(|(p, level)| places.get(p).is_some_and(|has| has >= level))
}
/// The agent to work with: one there is with this name, or a new one under a name that is free.
fn agent(tx: &mut Tx, text: &str) -> Result<(Agent, Vec<Scope>), Fault> {
    let wanted = definition::read(text)
        .map_err(|p| Fault::Broken(format!("agents: a ready-made agent cannot be read: {}", p.message)))?;
    let name = wanted.name.clone();
    for n in 1..100 {
        let name = if n == 1 { name.clone() } else { format!("{name} {n}") };
        match work::agent(tx, &name)? {
            Some((m, a)) => {
                let sponsored = crate::ops::answers_for(tx, &m)?;
                if sponsored && !tx.is_paused(&m)? && does_for(&a.definition, &wanted) {
                    return Ok((a, Vec::new()));
                }
            }
            None if is_free(tx, &name)? => {
                let first = format!("name = {}\n", json!(wanted.name));
                let text = text.trim_start().replacen(&first, &format!("name = {}\n", json!(name)), 1);
                let made = Save::run(tx, SaveIn { agent: None, text: Some(text), definition: None, sponsor: None })?;
                return Ok((made.agent, made.waits_for));
            }
            None => {}
        }
    }
    Err(Fault::refuse(RefusalCode::Conflict, format!("There are too many agents called {name}. Rename some of them.")))
}
/// Whether nobody goes by a name, so that mentioning it can only mean the new agent.
fn is_free(tx: &mut Tx, name: &str) -> Result<bool, Fault> {
    let handle = name.trim().to_lowercase().replace(' ', "-");
    tx.as_system("only whether the name is taken", |v| {
        Ok(v.by::<Member>("handle", &(handle,), None, 1)?.items.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every value that a text asks for is one it is given, and every text says what it is about.
    #[test]
    fn every_text_is_whole() {
        // As they are, and with what the code of a repository needs put into them.
        let tools = Tools { image: "docker.io/library/node:24".into(), reach: vec!["registry.npmjs.org".into()] };
        for ((id, text), equipped) in FILES.iter().flat_map(|f| [(f, false), (f, true)]) {
            let mut f = read(text).unwrap();
            if equipped {
                equip(&mut f, &tools);
            }
            let mut values = BTreeMap::from([("zone".to_owned(), "UTC".to_owned())]);
            for a in &f.asks {
                let name = match a {
                    Asks::Team => "team",
                    Asks::Repo => "repo",
                    Asks::Channel => "channel",
                };
                values.insert(name.into(), format!("{name}:x"));
                values.insert(format!("{name}.id"), "x".into());
                values.insert(format!("{name}.name"), "x".into());
            }
            assert!(f.asks.contains(&f.at), "{id}");
            for a in &f.agents {
                let text = fill(&a.text, &values);
                assert!(!text.contains("<<"), "{id}: {text}");
                let d = definition::read(&text).unwrap();
                assert!(text.trim_start().starts_with(&format!("name = \"{}\"\n", d.name)), "{id}");
                assert!(!d.about.is_empty() && d.limits.dollars.is_some(), "{id}");
                assert!(!equipped || d.machine.image.is_some() == d.hands.contains(&Hand::Run), "{id}");
                assert_eq!(definition::problems(&d, &|_| true, &|_| true), [], "{id}");
                values.insert(a.key.clone(), "agent".into());
                values.insert(format!("{}.name", a.key), d.name);
            }
            let text = fill(&f.workflow.text, &values);
            assert!(!text.contains("<<"), "{id}: {text}");
            let d = workflows::definition::read(&text).unwrap();
            assert!(d.name == f.name && !d.about.is_empty() && !d.on.is_empty(), "{id}");
            assert!(!equipped || !d.may.reach.is_empty(), "{id}");
        }
    }
}
