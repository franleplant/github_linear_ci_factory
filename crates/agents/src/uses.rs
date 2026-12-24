//! What may send content to a model (QUAL-14). Every way to a provider goes through here or through
//! `providers.try`, which sends nothing of the organization's.

use crate::providers::Provider;
use crate::{event, operation};
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<Read>().command::<Choose>().event::<Chosen>()
}
event!(Chosen "provider.uses_changed" "What may send content to a model was changed." {});

/// A part of Plumbline that needs a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ModelUse")]
pub enum ModelUse {
    /// Agents that Plumbline runs.
    Agents,
    /// Writing workflows and agents from a description.
    Drafts,
    /// Answers to questions in plain language.
    Answers,
    /// Finding the action that someone's words mean.
    Suggestions,
    /// Retelling what agents wrote to each other.
    Retellings,
    /// Saying what the parts of a repository are for.
    Descriptions,
}
use ModelUse::*;
impl ModelUse {
    pub const ALL: [ModelUse; 6] = [Agents, Drafts, Answers, Suggestions, Retellings, Descriptions];
    fn title(self) -> &'static str {
        match self {
            Agents => "Agents",
            Drafts => "Drafts of workflows and agents",
            Answers => "Answers to questions",
            Suggestions => "Suggested actions",
            Retellings => "Retellings of what agents wrote",
            Descriptions => "Descriptions of code",
        }
    }
    fn sends(self) -> &'static str {
        match self {
            Agents => {
                "Their instructions and memory, the task they were given, and all that they read and write while they work."
            }
            Drafts => {
                "The description someone wrote, and the workflow or agent that is being changed. To improve one, also what came of its runs."
            }
            Answers => "The question, and parts of what was found for it that the person who asks can read.",
            Suggestions => {
                "What someone wants done, in their words, and parts of what was found for it that they can read."
            }
            Retellings => "The messages between agents that someone wants retold, as far as that person can read them.",
            Descriptions => {
                "What a part of a repository says about itself, the names of its files, and what they define."
            }
        }
    }
}

/// Which of them are on. Without one, only agents are.
#[derive(Clone, Serialize, Deserialize, JsonSchema)]
pub struct Uses {
    on: BTreeSet<ModelUse>,
}
impl Record for Uses {
    const TABLE: &'static str = "model_uses";
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
pub fn chosen(v: &View) -> Result<BTreeSet<ModelUse>, Fault> {
    let uses = v.as_system("what may use a model is the same for everyone", |v| v.get::<Uses>(&()))?;
    Ok(uses.map_or_else(|| BTreeSet::from([Agents]), |u| u.on))
}
pub fn is_on(v: &View, what: ModelUse) -> Result<bool, Fault> {
    Ok(chosen(v)?.contains(&what))
}
/// Why there is no model for it, for whoever wanted one.
pub fn why_none(v: &View, what: ModelUse) -> Result<String, Fault> {
    if v.by::<Provider>("since", &(), None, 1)?.items.is_empty() || is_on(v, what)? {
        return Ok("No model is connected yet, and this needs one. Someone who manages the organization can connect one under Agents, Models.".into());
    }
    Ok(format!(
        "{} may not use a model here. Someone who manages the organization can turn this on under Agents, Models.",
        what.title()
    ))
}
pub(crate) fn set(tx: &mut Tx, on: BTreeSet<ModelUse>) -> Result<(), Fault> {
    if chosen(tx)? != on {
        tx.put(&Uses { on })?;
        tx.emit(&Scope::org(), "organization", &Chosen {})?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UseOut {
    pub what: ModelUse,
    pub title: String,
    /// What a provider receives for it, in words.
    pub sends: String,
    pub on: bool,
    /// The providers that receive it while it is on: for agents all of them, because each agent names its model, and for the rest the first.
    pub to: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UsesOut {
    pub items: Vec<UseOut>,
}
fn out(v: &View) -> Result<UsesOut, Fault> {
    let on = chosen(v)?;
    let all: Vec<String> = v.by::<Provider>("since", &(), None, usize::MAX)?.items.into_iter().map(|p| p.id).collect();
    let item = |what: ModelUse| UseOut {
        what,
        title: what.title().into(),
        sends: what.sends().into(),
        on: on.contains(&what),
        to: all.iter().take(if what == Agents { usize::MAX } else { 1 }).cloned().collect(),
    };
    Ok(UsesOut { items: ModelUse::ALL.map(item).into() })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelUsesIn")]
pub struct ReadIn {}
operation!(Read: ReadIn => UsesOut, "providers.uses", "What uses models", "Which parts of Plumbline may send content to a model provider, what each sends, and to which provider. What is not on sends nothing. Plumbline itself trains no model with your content.");
impl Query for Read {
    fn run(v: &View, _: ReadIn) -> Result<UsesOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        out(v)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ModelUseIn")]
pub struct ChooseIn {
    #[serde(rename = "use")]
    pub what: ModelUse,
    pub on: bool,
}
operation!(Choose: ChooseIn => UsesOut, "providers.set_use", "Choose what uses models", "Lets one part of Plumbline send content to your model providers, or stops that. After it is turned off nothing more is sent for it, also not for work that has begun. See what each part sends with providers.uses.");
impl Command for Choose {
    fn run(tx: &mut Tx, i: ChooseIn) -> Result<UsesOut, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        if tx.actor().run.is_some() {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "A run cannot change what may use a model. Ask a person to do it.",
            ));
        }
        let mut on = chosen(tx)?;
        if i.on {
            on.insert(i.what)
        } else {
            on.remove(&i.what)
        };
        set(tx, on)?;
        out(tx)
    }
}
