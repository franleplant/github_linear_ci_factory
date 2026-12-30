//! How questions and suggestions reach a model (NAV-6, NAV-12): the one that agents use, from the budget of the
//! organization.

use ::find::think::{For, Held, Prompt, Ready, Thinker, Thought, Use};
use agents::providers::{self, Provider};
use agents::talk::{Answer, Ask, Block, Effort, Failure, Minds, Tool, Trouble, Turn};
use agents::uses::{self, ModelUse};
use kernel::*;
use rules::agents as rule;
use workflows::engine;
use workflows::spending::Spent;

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
    Ready(|v, what| {
        v.as_system("only whether there is one", |v| {
            let what = of(what);
            Ok(if providers::find(v, what, None)?.is_some() { None } else { Some(uses::why_none(v, what)?) })
        })
    })
}
fn of(what: For) -> ModelUse {
    match what {
        For::Answers => ModelUse::Answers,
        For::Suggestions => ModelUse::Suggestions,
        For::Retellings => ModelUse::Retellings,
        For::Descriptions => ModelUse::Descriptions,
    }
}

fn reserve(tx: &mut Tx, what: For, letters: usize) -> Result<Result<Held, String>, Fault> {
    let Some((provider, model)) = providers::find(tx, of(what), None)? else {
        return Ok(Err(uses::why_none(tx, of(what))?));
    };
    // Nearly every text needs fewer tokens than it has letters.
    let input = AROUND + letters as u64;
    let wanted = WANTED.min(model.output);
    if input + wanted > model.context {
        return Ok(Err(format!("{} cannot take in enough at once for this.", model.title())));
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
    let by = tx.actor().member.clone();
    Ok(Ok(Held { what, provider: provider.id, model: model.name, output, aside, draws, by }))
}

fn settle(tx: &mut Tx, h: &Held, cost: u64) -> Result<(), Fault> {
    engine::settle(tx, &h.draws, h.aside, cost, &Spent::asked(&Scope::org(), &h.by))
}

fn think(e: &Engine, realm: &str, h: &Held, p: &Prompt, now: u64) -> Result<Thought, Fault> {
    let nobody = || Actor::nobody("system");
    let ((to, model), _) = e.look(realm, nobody(), now, |v| {
        v.as_system("the server itself asks the model", |v| match v.get::<Provider>(&h.provider)? {
            Some(p) => {
                let model = p.models.iter().find(|m| m.name == h.model).cloned();
                Ok((Some(providers::way(v, of(h.what), &p.id)?), model))
            }
            None => Ok((None, None)),
        })
    })?;
    let (Some(to), Some(model)) = (to, model) else {
        return Ok(Thought { did: Err("The model was disconnected in the meantime. Ask again.".into()), cost: 0 });
    };
    let ask = Ask {
        to,
        model: h.model.clone(),
        effort: Effort::Low,
        system: p.system.clone(),
        tools: p.tools.iter().map(|t| Tool { name: t.name, about: t.about, input: t.input.clone() }).collect(),
        turns: vec![Turn::Told(p.text.clone())],
        most: h.output,
        sees: false,
    };
    let minds = e.look(realm, nobody(), now, |v| v.service::<Minds>().cloned())?.0;
    let with = |to: &agents::talk::Connection| minds.answer(&Ask { to: to.clone(), ..ask.clone() });
    Ok(match providers::reached(e, realm, &h.provider, &ask.to, now, with)?.0 {
        Ok(a) => {
            let used: rule::Used = a.used.into();
            Thought { cost: rule::cost(&model.price(used.all_input()), &used), did: Ok(uses(a)) }
        }
        Err(f) => Thought { cost: if f.may_cost { h.aside } else { 0 }, did: Err(why(&f)) },
    })
}
fn why(f: &Failure) -> String {
    match f.trouble {
        Trouble::Busy => "The model is too busy or cannot be reached now. Ask again in a few minutes.".into(),
        Trouble::Key | Trouble::Lacks => {
            "The service with the model does not accept its key. Whoever manages agents can change it.".into()
        }
        Trouble::Invalid => {
            "The service with the model refused the question. Whoever manages agents can check that it works.".into()
        }
    }
}

fn uses(a: Answer) -> Vec<Use> {
    let of = |b| if let Block::Use(u) = b { Some(Use { name: u.name, input: u.input }) } else { None };
    a.blocks.into_iter().filter_map(of).collect()
}
