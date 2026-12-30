//! Asks a connected model one short question, so that whoever connects it knows at once whether its
//! key, address and name are right, and not only when an agent fails (FAC-2).
//!
//! The question can only be answered with a tool, because agents do everything with tools, and some
//! models cannot use any.

use crate::providers::{self, Model, Provider};
use crate::talk::{Answer, Ask, Block, Effort, Failure, Minds, PATIENCE, Tool, Trouble, Turn};
use crate::{event, operation};
use kernel::*;
use rules::agents as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use workflows::engine;
use workflows::spending::Spent;

const TRY: &str = "agents.try";
const HOLD: u64 = PATIENCE + 60_000;
const WHY: &str = "whoever manages the organization has it tried, and its money pays for that";
/// The most tokens it can write, reasoning included, and what goes in at the most.
const MOST: u64 = 2_000;
const INPUT: u64 = 2_000;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Try>().event::<ProviderTried>().effect(TRY, |_, _, _| Ok(())).worker("agents.try", work)
}
event!(ProviderTried "provider.tried" "Someone had a model provider tried, or it is known how that went." { provider: String });

/// How trying a model went.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProviderTry")]
pub struct Tried {
    pub state: State,
    /// The model that was asked.
    pub model: String,
    /// Whoever had it asked. The costs name them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    pub at: u64,
    /// In millionths of a dollar.
    pub cost: u64,
    /// What was set aside for it until it answers.
    #[serde(default, skip_serializing_if = "is_nothing")]
    pub aside: u64,
}
fn is_nothing(n: &u64) -> bool {
    *n == 0
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ProviderTryState")]
pub enum State {
    /// It was asked and has not answered yet.
    Asked,
    /// It answered the way agents need.
    Works,
    /// `trouble` of the provider says why.
    Failed,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ProviderTryIn")]
pub struct TryIn {
    pub provider: String,
    /// Which of its models to ask. The first if left out.
    #[serde(default)]
    pub model: Option<String>,
}
operation!(Try: TryIn => Provider, "providers.try", "Try model provider", "Asks a connected model one short question, to find out whether its key, address and name are right and whether it can use tools, as agents have to. It costs a small part of a cent at most providers. Read how it went with providers.list, in `tried` and `trouble`.");
impl Command for Try {
    fn run(tx: &mut Tx, i: TryIn) -> Result<Provider, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        let p = tx.get::<Provider>(&i.provider)?.ok_or_else(|| Fault::not_found("such provider"))?;
        let model = match &i.model {
            Some(name) => p.models.iter().find(|m| m.name == *name),
            None => p.models.first(),
        };
        let model = model.ok_or_else(|| Fault::not_found("such model of this provider"))?.clone();
        if p.tried.as_ref().is_some_and(|t| t.state == State::Asked) {
            return Err(Fault::conflict("It was asked already and has not answered yet. Wait a moment."));
        }
        let aside = rule::most(&model.price(INPUT), INPUT, most(&model));
        let paid = tx.as_system(WHY, |tx| engine::set_aside(tx, &draws(), aside))?;
        if paid.is_err() {
            return Err(Fault::conflict(
                "The organization's budget cannot cover it. Someone who manages the organization can raise it.",
            ));
        }
        let tried = Tried {
            state: State::Asked,
            model: model.name,
            by: Some(tx.actor().author()),
            at: tx.now(),
            cost: 0,
            aside,
        };
        let p = Provider { tried: Some(tried), ..p };
        tx.put(&p)?;
        said(tx, &p)?;
        tx.effect(TRY, &Scope::org(), json!({ "provider": p.id, "at": tx.now() }), tx.now())?;
        Ok(p)
    }
}
/// Settles what was set aside for an answer that nobody waits for any more. It may still have to be
/// paid for.
pub(crate) fn nobody_waits(tx: &mut Tx, p: &Provider) -> Result<(), Fault> {
    let Some(t) = &p.tried else { return Ok(()) };
    tx.as_system(WHY, |tx| engine::settle(tx, &draws(), t.aside, t.aside, &on(t)))
}
fn on(t: &Tried) -> Spent {
    Spent::asked(&Scope::org(), t.by.as_ref().map_or("", |b| &b.member))
}
fn draws() -> Vec<String> {
    vec![Scope::org().0]
}
fn most(m: &Model) -> u64 {
    MOST.min(m.output)
}
fn said(tx: &mut Tx, p: &Provider) -> Result<(), Fault> {
    tx.emit(&Scope::org(), &format!("provider:{}", p.id), &ProviderTried { provider: p.id.clone() })
}

/// The provider, if it is still the one that was asked, and which of its models.
fn waiting(v: &View, wish: &Value) -> Result<Option<(Provider, Tried)>, Fault> {
    let id = wish["provider"].as_str().unwrap_or_default().to_owned();
    let Some(p) = v.get::<Provider>(&id)? else { return Ok(None) };
    let tried = p.tried.clone().filter(|t| t.state == State::Asked && Some(t.at) == wish["at"].as_u64());
    Ok(tried.map(|t| (p, t)))
}
fn work(e: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = e.take_effect(realm, TRY, "server", HOLD, now)? else { return Ok(false) };
    let look = |v: &View| {
        v.as_system(WHY, |v| {
            let Some((p, t)) = waiting(v, &wish.payload)? else { return Ok(None) };
            Ok(Some((question(v, &p, &t)?, v.service::<Minds>()?.clone())))
        })
    };
    if let Some((ask, minds)) = e.look(realm, Actor::nobody("system"), now, look)?.0 {
        // Someone took this before and never said what came of it, so it may have to be paid for.
        let result = if wish.attempts > 1 {
            Err(Failure {
                trouble: Trouble::Busy,
                why: "The server that asked it stopped. Try it again.".into(),
                may_cost: true,
            })
        } else {
            let with = |to: &crate::talk::Connection| minds.answer(&Ask { to: to.clone(), ..ask.clone() });
            let provider = wish.payload["provider"].as_str().unwrap_or_default();
            match providers::reached(e, realm, provider, &ask.to, now, with)? {
                // That works, but it is not what was to be tried.
                (_, true) => Err(Failure { trouble: Trouble::Key, why: WENT_BACK.into(), may_cost: true }),
                (result, false) => result,
            }
        };
        let about = wish.payload.clone();
        e.system(realm, "agents.tried", now, move |tx| answered(tx, &about, result).map(|()| Value::Null))?;
    }
    e.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
const WENT_BACK: &str = "It does not accept the new key.";
fn question(v: &View, p: &Provider, t: &Tried) -> Result<Ask, Fault> {
    let model = p.models.iter().find(|m| m.name == t.model);
    Ok(Ask {
        to: providers::connection(v, p)?,
        model: t.model.clone(),
        effort: Effort::Low,
        system: "Someone connected you to Plumbline, where agents work for a team, and tries whether it works.".into(),
        sees: false,
        tools: vec![Tool {
            name: "ready",
            about: "Says that you got the message.",
            input: json!({ "type": "object", "additionalProperties": false, "properties": {} }),
        }],
        turns: vec![Turn::Told("Call the tool `ready` now. Do nothing else.".into())],
        most: model.map_or(MOST, most),
    })
}
fn answered(tx: &mut Tx, wish: &Value, result: Result<Answer, Failure>) -> Result<(), Fault> {
    let Some((p, t)) = waiting(tx, wish)? else { return Ok(()) };
    let price = p.models.iter().find(|m| m.name == t.model).map(|m| m.price(INPUT));
    let cost = match (&result, price) {
        (Ok(a), Some(price)) => rule::cost(&price, &a.used.into()).min(t.aside),
        (Err(f), _) if !f.may_cost => 0,
        // Nobody knows, so it counts as the most it can have been.
        _ => t.aside,
    };
    engine::settle(tx, &draws(), t.aside, cost, &on(&t))?;
    let trouble = match result {
        Ok(a) if a.blocks.iter().any(|b| matches!(b, Block::Use(u) if u.name == "ready")) => None,
        Ok(_) => Some("It answered, but did not use the tool that it was asked to use. Agents do everything with tools, so choose a model that can use them.".to_owned()),
        Err(f) => Some(f.why),
    };
    let went_back = trouble.as_deref() == Some(WENT_BACK);
    let state = if trouble.is_none() { State::Works } else { State::Failed };
    let model = t.model.clone();
    // It works as it is now.
    let trouble = trouble.filter(|_| !went_back);
    let p = Provider { trouble, tried: Some(Tried { state, cost, aside: 0, at: tx.now(), ..t }), ..p };
    tx.put(&p)?;
    if state == State::Works {
        crate::outage::ends(tx, &p.id, Some(&model))?;
    }
    said(tx, &p)
}
