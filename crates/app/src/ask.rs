//! How questions reach a model (NAV-6): the one that agents use, from the budget of the
//! organization.

use ::find::ask::{Held, Prompt, Ready, Reply, Thinker, Thought};
use agents::providers::{self, Provider};
use agents::talk::{Answer, Ask, Block, Effort, Failure, Minds, Tool, Trouble, Turn};
use kernel::*;
use rules::agents as rule;
use serde_json::{Value, json};
use workflows::engine;

const BUDGET: &str = "org";
/// The most tokens an answer may take, reasoning included, and too few to be of use.
const WANTED: u64 = 8_000;
const LEAST: u64 = 1_000;
/// For the instructions and the tools.
const AROUND: u64 = 2_000;

pub fn thinker() -> Thinker {
    Thinker { reserve, think, settle }
}
pub fn ready() -> Ready {
    Ready(|v| v.as_system("only whether there is one", |v| Ok(providers::find(v, None)?.is_some())))
}

fn reserve(tx: &mut Tx, letters: usize) -> Result<Result<Held, String>, Fault> {
    let Some((provider, model)) = providers::find(tx, None)? else {
        return Ok(Err("Nobody has connected a model yet, and answers need one. Whoever manages agents can connect it. Search works without.".into()));
    };
    // Nearly every text needs fewer tokens than it has letters.
    let input = AROUND + letters as u64;
    let wanted = WANTED.min(model.output);
    if input + wanted > model.context {
        return Ok(Err(format!("{} cannot take in enough at once to answer questions.", model.title())));
    }
    let price = model.price(input);
    let most = rule::most(&price, input, wanted);
    let draws = vec![BUDGET.to_owned()];
    let left = engine::left_in(tx, &draws)?;
    let Some(output) = rule::room(&price, input, left, wanted, LEAST) else {
        return Ok(Err("What the organization may spend is used up, so nothing can be asked now.".into()));
    };
    let aside = most.min(rule::most(&price, input, output));
    if engine::set_aside(tx, &draws, aside)?.is_err() {
        return Ok(Err("What the organization may spend is used up, so nothing can be asked now.".into()));
    }
    Ok(Ok(Held { provider: provider.id, model: model.name, output, aside, draws }))
}

fn settle(tx: &mut Tx, h: &Held, cost: u64) -> Result<(), Fault> {
    engine::settle(tx, &h.draws, h.aside, cost)
}

fn tools(may_search: bool) -> Vec<Tool> {
    let answer = Tool {
        name: "answer",
        about: "Answers the question. Give no statements if the sources do not answer it.",
        input: json!({
            "type": "object", "additionalProperties": false, "required": ["statements"],
            "properties": { "statements": { "type": "array", "items": {
                "type": "object", "additionalProperties": false, "required": ["text", "sources"],
                "properties": {
                    "text": { "type": "string", "description": "One statement in plain words." },
                    "sources": { "type": "array", "items": { "type": "integer" }, "description": "The numbers of the sources it rests on." },
                },
            } } },
        }),
    };
    let search = Tool {
        name: "search",
        about: "Searches everything this person can read. What it finds is added to the sources.",
        input: json!({
            "type": "object", "additionalProperties": false, "required": ["searches"],
            "properties": { "searches": {
                "type": "array", "items": { "type": "string" },
                "description": "Up to six searches, each one or two telling words.",
            } },
        }),
    };
    if may_search { vec![search, answer] } else { vec![answer] }
}

fn think(e: &Engine, realm: &str, h: &Held, p: &Prompt, now: u64) -> Result<Thought, Fault> {
    let nobody = || Actor::nobody("system");
    let ((to, model), _) = e.look(realm, nobody(), now, |v| {
        v.as_system("the server itself asks the model", |v| match v.get::<Provider>(&h.provider)? {
            Some(p) => {
                let model = p.models.iter().find(|m| m.name == h.model).cloned();
                Ok((Some(providers::connection(v, &p)?), model))
            }
            None => Ok((None, None)),
        })
    })?;
    let (Some(to), Some(model)) = (to, model) else {
        return Ok(Thought { reply: Err("The model was disconnected in the meantime. Ask again.".into()), cost: 0 });
    };
    let ask = Ask {
        to,
        model: h.model.clone(),
        effort: Effort::Low,
        system: p.system.clone(),
        tools: tools(p.may_search),
        turns: vec![Turn::Told(p.text.clone())],
        most: h.output,
        sees: false,
    };
    let minds = e.look(realm, nobody(), now, |v| v.service::<Minds>().cloned())?.0;
    Ok(match minds.0.answer(&ask) {
        Ok(a) => {
            let used: rule::Used = a.used.into();
            Thought { cost: rule::cost(&model.price(used.all_input()), &used), reply: Ok(read(&a)) }
        }
        Err(f) => Thought { cost: if f.may_cost { h.aside } else { 0 }, reply: Err(why(&f)) },
    })
}
fn why(f: &Failure) -> String {
    match f.trouble {
        Trouble::Busy => "The model is too busy or cannot be reached now. Ask again in a few minutes.".into(),
        Trouble::Key => {
            "The service with the model does not accept its key. Whoever manages agents can change it.".into()
        }
        Trouble::Invalid => {
            "The service with the model refused the question. Whoever manages agents can check that it works.".into()
        }
    }
}

/// What it wants. An answer counts before a search, because then it has seen enough.
fn read(a: &Answer) -> Reply {
    let uses: Vec<_> = a.blocks.iter().filter_map(|b| if let Block::Use(u) = b { Some(u) } else { None }).collect();
    let list = |v: &Value, field: &str| v[field].as_array().cloned();
    if let Some(all) = uses.iter().find(|u| u.name == "answer").and_then(|u| list(&u.input, "statements")) {
        let one = |s: &Value| {
            let cited = s["sources"].as_array()?.iter().map(Value::as_u64).collect::<Option<Vec<u64>>>()?;
            Some((s["text"].as_str()?.to_owned(), cited))
        };
        return Reply::Answer(all.iter().filter_map(one).collect());
    }
    let searches = uses.iter().filter(|u| u.name == "search").filter_map(|u| list(&u.input, "searches")).flatten();
    let searches: Vec<String> = searches.filter_map(|s| s.as_str().map(Into::into)).collect();
    if searches.is_empty() { Reply::Nothing } else { Reply::Search(searches) }
}
