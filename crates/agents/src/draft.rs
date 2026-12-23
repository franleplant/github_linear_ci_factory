//! Writes a workflow or an agent from what someone wants, in their words (FAC-1, WF-4).
//!
//! A model writes the same text that people write. Every version is checked like one that is being
//! saved, and goes back to the model with its mistakes, a few times at most. Nothing is saved: the
//! person gets the text, looks at it, and saves it like any other. So a draft can do nothing that
//! the person could not do by typing.

use crate::improve::Improves;
use crate::ops::{self, Agent};
use crate::providers::{self, Provider};
use crate::talk::{Answer, Ask, Block, Done, Effort, Failure, Minds, PATIENCE, Raw, Stop, Tool, Trouble, Turn, Use};
use crate::{event, operation};
use kernel::*;
use rules::agents as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write as _;
use workflows::engine;

const WRITE: &str = "agents.write";
const HOLD: u64 = PATIENCE + 60_000;
const WHY: &str = "a draft is for whoever asked for it, and its money is the organization's";
/// How often the model is asked for one draft.
const ROUNDS: usize = 8;
/// How often its provider may fail in a row.
const TRIES: u64 = 3;
/// The most one draft may cost, in millionths of a dollar.
const COST: u64 = 2_000_000;
/// The most and the least that one answer may be, in tokens.
const WANTED: u64 = 16_000;
const LEAST: u64 = 2_000;
/// The longest texts that are taken, in bytes.
const LONGEST: usize = 64 * 1024;
pub(crate) const WISH: usize = 8 * 1024;
/// Drafts that are over are kept this long.
const KEPT: u64 = 7 * 24 * 3_600_000;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Begin>()
        .query::<Get>()
        .event::<DraftMoved>()
        .effect(WRITE, |_, _, _| Ok(()))
        .worker("agents.write.1", write)
        .worker("agents.write.2", write)
}
event!(DraftMoved "agent.draft_moved" "A workflow or an agent that is being written from a description got further." { draft: String });

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DraftOf")]
pub enum What {
    Workflow,
    Agent,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "DraftState")]
pub enum State {
    Writing,
    /// There is a text. It may still have mistakes, which `workflows.check` or `agents.check` finds.
    Ready,
    /// It wrote nothing, and `said` tells what it has to know first.
    Unclear,
    /// `said` tells why.
    Failed,
}
/// One thing the model was asked, after the first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
enum Round {
    /// What it answered, and what came of what it asked for.
    Answer { blocks: Vec<Block>, raw: Raw, results: Vec<Done> },
    /// Its answer was of no use, and this is why.
    Told(String),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Draft {
    id: String,
    by: String,
    what: What,
    place: Scope,
    /// What it was before. Empty for something new.
    before: String,
    wish: String,
    /// It changes an agent because of what went wrong in its work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    improves: Option<Improves>,
    /// What the model has to know. The same in every request, which providers check.
    system: String,
    state: State,
    text: String,
    said: String,
    provider: String,
    model: providers::Model,
    rounds: Vec<Round>,
    failures: u64,
    /// The request it waits for, counted from 1.
    request: u64,
    aside: u64,
    cost: u64,
    at: u64,
}
impl Record for Draft {
    const TABLE: &'static str = "agent_draft";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.by.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::member(&self.by)
    }
}
impl Draft {
    /// The budgets that pay for it.
    fn draws(&self) -> Vec<String> {
        let mut all = vec![self.place.0.clone(), Scope::org().0];
        all.dedup();
        all
    }
    fn seen(&self) -> Drafted {
        Drafted {
            id: self.id.clone(),
            state: self.state,
            text: self.text.clone(),
            said: self.said.clone(),
            model: self.model.title().to_owned(),
            cost: self.cost,
            improves: self.improves.clone(),
        }
    }
}
/// The text of a draft of the actor's that is ready, what the model said about it, and what it improves.
pub(crate) fn ready(v: &View, id: &str) -> Result<Option<(String, String, Improves)>, Fault> {
    let d = v.get::<Draft>(&(v.actor().member.clone(), id.to_owned()))?;
    Ok(d.filter(|d| d.state == State::Ready).and_then(|d| Some((d.text, d.said, d.improves?))))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Drafted {
    pub id: String,
    pub state: State,
    /// What it wrote, once it is ready. It is not saved.
    pub text: String,
    /// What the model says about it, or why there is no text.
    pub said: String,
    /// The model that writes it.
    pub model: String,
    /// What it cost so far, in millionths of a dollar.
    pub cost: u64,
    /// Which agent it improves, and the runs that went wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub improves: Option<Improves>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DraftIn")]
pub struct BeginIn {
    pub what: What,
    /// What it should do, or what should change, in your words.
    pub wish: String,
    /// The text to change. Leave out for something new.
    #[serde(default)]
    pub text: Option<String>,
    /// Where a workflow belongs, such as `team:core`. Not for an agent.
    #[serde(default)]
    pub place: Option<Scope>,
    /// The model that writes it, such as `claude-opus-5-6`. The organization's first one if left out.
    #[serde(default)]
    pub model: Option<String>,
}
operation!(Begin: BeginIn => Drafted, "agents.draft", "Write from a description", "Has a model write a workflow or an agent from what you want in your own words, or change one you have. It takes a moment: read it with agents.get_draft. Nothing is saved until you save the text.");
impl Command for Begin {
    fn run(tx: &mut Tx, i: BeginIn) -> Result<Drafted, Fault> {
        begin(tx, i, None)
    }
}
pub(crate) fn begin(tx: &mut Tx, i: BeginIn, improves: Option<Improves>) -> Result<Drafted, Fault> {
        let place = match (i.what, i.place) {
            (What::Workflow, Some(p)) => {
                tx.require(&p, Level::Write)?;
                p
            }
            (What::Workflow, None) => return Err(Fault::invalid("Say where the workflow belongs, such as team:core.")),
            (What::Agent, None) => Scope::org(),
            (What::Agent, Some(_)) => return Err(Fault::invalid("An agent belongs to no place. Leave the place out.")),
        };
        tx.require(&Scope::org(), Level::Read)?;
        let by = tx.actor().member.clone();
        tx.require(&Scope::member(&by), Level::Write)?;
        let (wish, before) = (i.wish.trim().to_owned(), i.text.unwrap_or_default());
        if wish.is_empty() {
            return Err(Fault::invalid("Say what it should do."));
        }
        if wish.len() > WISH || before.len() > LONGEST {
            return Err(Fault::invalid("This is too long. Describe it in fewer words."));
        }
        let id = tx.new_id();
        tx.as_system(WHY, |tx| {
            if engine::stopped(tx, &place)? {
                return Err(Fault::conflict("All agent activity here is stopped."));
            }
            for old in tx.list::<Draft>(&(by.clone(),), None, usize::MAX)?.items {
                if old.state == State::Writing {
                    return Err(Fault::conflict("Something is being written for you already. Wait until it is done."));
                }
                if tx.now().saturating_sub(old.at) > KEPT {
                    tx.remove(&old)?;
                }
            }
            let (provider, model) = providers::find(tx, i.model.as_deref())?.ok_or_else(|| match &i.model {
                Some(m) => Fault::invalid(format!("There is no model called {m} here.")),
                None => Fault::conflict("No model is connected yet. Someone who manages the organization can connect one under Agents, Models."),
            })?;
            let mut d = Draft {
                id,
                by,
                what: i.what,
                place,
                before,
                wish,
                improves,
                system: String::new(),
                state: State::Writing,
                text: String::new(),
                said: String::new(),
                provider: provider.id,
                model,
                rounds: Vec::new(),
                failures: 0,
                request: 0,
                aside: 0,
                cost: 0,
                at: tx.now(),
            };
            d.system = system(tx, &d)?;
            Ok(ask(tx, d, 0)?.seen())
        })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichDraft {
    pub draft: String,
}
operation!(Get: WhichDraft => Drafted, "agents.get_draft", "Read a draft", "What became of a workflow or an agent that you had written from a description.");
impl Query for Get {
    fn run(v: &View, i: WhichDraft) -> Result<Drafted, Fault> {
        let key = (v.actor().member.clone(), i.draft);
        Ok(v.get::<Draft>(&key)?.ok_or_else(|| Fault::not_found("such draft"))?.seen())
    }
}

/// Puts a request in line, if there is money for it.
fn ask(tx: &mut Tx, mut d: Draft, delay: u64) -> Result<Draft, Fault> {
    if d.rounds.len() >= ROUNDS {
        return over(tx, d, State::Failed, "It did not get it right. Describe it in other words, or in smaller steps.");
    }
    let turns = conversation(&d);
    let sent: usize = d.system.len() + tools().iter().map(|t| t.input.to_string().len()).sum::<usize>();
    // A byte is at least as much as a token, so this is never too little.
    let input = turns.iter().map(size).sum::<u64>() + sent as u64 + 2_000;
    let draws = d.draws();
    let left = engine::left_in(tx, &draws)?.min(COST.saturating_sub(d.cost));
    let price = d.model.price(input);
    let room = rule::room(&price, input, left, d.model.output.min(WANTED), LEAST.min(d.model.output));
    let Some(room) = room else {
        return over(tx, d, State::Failed, "The budget here cannot cover it.");
    };
    let most = rule::most(&price, input, room);
    if engine::set_aside(tx, &draws, most)?.is_err() {
        return over(tx, d, State::Failed, "The budget here cannot cover it.");
    }
    (d.aside, d.request) = (most, d.request + 1);
    let wish = Wish { by: d.by.clone(), draft: d.id.clone(), request: d.request, most: room };
    tx.effect(WRITE, &d.place, serde_json::to_value(wish)?, tx.now() + delay)?;
    save(tx, &d)?;
    Ok(d)
}
fn save(tx: &mut Tx, d: &Draft) -> Result<(), Fault> {
    tx.put(d)?;
    tx.emit(&Scope::member(&d.by), &format!("draft:{}", d.id), &DraftMoved { draft: d.id.clone() })
}
fn over(tx: &mut Tx, mut d: Draft, state: State, said: &str) -> Result<Draft, Fault> {
    (d.state, d.said) = (state, said.to_owned());
    // The conversation is of no use any more, and whoever asked has the text.
    d.rounds.clear();
    d.system.clear();
    save(tx, &d)?;
    Ok(d)
}
fn size(t: &Turn) -> u64 {
    match t {
        Turn::Told(t) => t.len() as u64 + 200,
        Turn::Results(all) => all.iter().map(Done::size).sum(),
        Turn::Model { raw, .. } => raw.content.to_string().len() as u64,
    }
}

/// What a worker is asked to do. No words of anyone's.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Wish {
    by: String,
    draft: String,
    request: u64,
    most: u64,
}
fn awaiting(v: &View, w: &Wish) -> Result<Option<Draft>, Fault> {
    let d = v.get::<Draft>(&(w.by.clone(), w.draft.clone()))?;
    Ok(d.filter(|d| d.state == State::Writing && d.request == w.request))
}
fn write(e: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    let Some(wish) = e.take_effect(realm, WRITE, "server", HOLD, now)? else { return Ok(false) };
    let w: Wish = serde_json::from_value(wish.payload.clone())?;
    let look = |v: &View| {
        v.as_system(WHY, |v| {
            let Some(d) = awaiting(v, &w)? else { return Ok(None) };
            Ok(Some((compose(v, &d, w.most)?, v.service::<Minds>()?.clone())))
        })
    };
    if let Some((ask, minds)) = e.look(realm, Actor::nobody("system"), now, look)?.0 {
        // Someone took this before and never said what came of it, so it may have to be paid for.
        let result = if wish.attempts > 1 {
            Err(Failure { trouble: Trouble::Busy, why: "The server that asked it stopped.".into(), may_cost: true })
        } else {
            minds.0.answer(&ask)
        };
        e.system(realm, "agents.wrote", now, move |tx| answered(tx, &w, result).map(|()| Value::Null))?;
    }
    e.finish_effect(realm, &wish, Value::Null, now)?;
    Ok(true)
}
fn compose(v: &View, d: &Draft, most: u64) -> Result<Ask, Fault> {
    let to = match v.get::<Provider>(&d.provider)? {
        Some(p) => providers::connection(v, &p)?,
        // Disconnected a moment ago. Without a key the provider refuses, and the draft says so.
        None => {
            crate::talk::Connection { kind: crate::talk::Kind::Compatible, address: String::new(), key: String::new() }
        }
    };
    let (model, sees) = (d.model.name.clone(), d.model.sees);
    Ok(Ask {
        to,
        model,
        sees,
        effort: Effort::Medium,
        system: d.system.clone(),
        tools: tools(),
        turns: conversation(d),
        most,
    })
}

/// Takes what came of a request. It is paid for even if the text is of no use.
fn answered(tx: &mut Tx, w: &Wish, result: Result<Answer, Failure>) -> Result<(), Fault> {
    let Some(mut d) = awaiting(tx, w)? else { return Ok(()) };
    let most = std::mem::take(&mut d.aside);
    let cost = match &result {
        Ok(a) => {
            let used: rule::Used = a.used.into();
            rule::cost(&d.model.price(used.all_input()), &used).min(most)
        }
        // Nobody knows, so it counts as the most it can have been.
        Err(f) if f.may_cost => most,
        Err(_) => 0,
    };
    engine::settle(tx, &d.draws(), most, cost)?;
    d.cost += cost;
    let trouble = result.as_ref().err().filter(|f| f.trouble != Trouble::Invalid).map(|f| f.why.clone());
    providers::answered(tx, &d.provider, trouble.as_deref())?;
    match result {
        Ok(a) => took(tx, d, a),
        Err(f) if f.trouble == Trouble::Busy && d.failures + 1 < TRIES => {
            d.failures += 1;
            let delay = 5_000 * d.failures;
            ask(tx, d, delay)
        }
        Err(f) => over(tx, d, State::Failed, &f.why),
    }
    .map(|_| ())
}
fn took(tx: &mut Tx, mut d: Draft, a: Answer) -> Result<Draft, Fault> {
    d.failures = 0;
    let words: Vec<&str> =
        a.blocks.iter().filter_map(|b| if let Block::Text(t) = b { Some(t.trim()) } else { None }).collect();
    let words = words.join("\n\n");
    let uses: Vec<Use> =
        a.blocks.iter().filter_map(|b| if let Block::Use(u) = b { Some(u.clone()) } else { None }).collect();
    match a.stop {
        Stop::Refused => return over(tx, d, State::Failed, "The model refused to write this."),
        // What it asked for last may be incomplete, so all of it is left out.
        Stop::Length if !uses.is_empty() || words.is_empty() => {
            d.rounds
                .push(Round::Told("Your last answer was cut off before it was complete. Give a shorter one.".into()));
            return ask(tx, d, 0);
        }
        _ if a.blocks.is_empty() => return over(tx, d, State::Failed, "The model said nothing."),
        _ if uses.is_empty() => return over(tx, d, State::Unclear, &words),
        _ => {}
    }
    let mut results = Vec::new();
    for u in &uses {
        let (text, failed) = match u.name.as_str() {
            "look_up" => (look_up(tx, &u.input), false),
            "propose" => match serde_json::from_value::<Proposal>(u.input.clone()) {
                Err(e) => (format!("This is not a proposal: {e}."), true),
                Ok(p) => {
                    let (text, wrong) = check(tx, &d, &p.text)?;
                    // The last one is better than none: whoever asked sees what is wrong with it.
                    if wrong.is_empty() || d.rounds.len() + 1 == ROUNDS {
                        d.text = text;
                        return over(tx, d, State::Ready, p.about.trim());
                    }
                    (format!("Nothing was shown to the person yet, because this has mistakes:\n{wrong}"), true)
                }
            },
            other => (format!("There is no tool called {other}."), true),
        };
        results.push(Done { id: u.id.clone(), text, failed, picture: None });
    }
    d.rounds.push(Round::Answer { blocks: a.blocks, raw: a.raw, results });
    ask(tx, d, 0)
}

/// The text as it would be saved, and what is wrong with it, one mistake in each line. What did not
/// change stays as people wrote it, with its comments.
fn check(v: &View, d: &Draft, text: &str) -> Result<(String, String), Fault> {
    let mut wrong = String::new();
    let mut say = |line: Option<usize>, step: Option<usize>, field: &str, message: &str| {
        let line = line.map(|n| format!("Line {n}: ")).unwrap_or_default();
        let step = step.map(|n| format!("Step {}: ", n + 1)).unwrap_or_default();
        let field = if field.is_empty() { String::new() } else { format!("{field}: ") };
        let _ = writeln!(wrong, "{line}{step}{field}{message}");
    };
    let changed = !d.before.trim().is_empty();
    let mut kept = None;
    match d.what {
        What::Workflow => match workflows::definition::read(text) {
            Err(p) => say(p.line, p.step, &p.field, &p.message),
            Ok(new) => {
                workflows::ops::problems(v, &new).iter().for_each(|p| say(p.line, p.step, &p.field, &p.message));
                kept = changed.then(|| workflows::rewrite::rewrite(&d.before, &new).ok()).flatten();
            }
        },
        What::Agent => match crate::definition::read(text) {
            Err(p) => say(p.line, None, &p.field, &p.message),
            Ok(new) => {
                ops::problems(v, &new)?.iter().for_each(|p| say(p.line, None, &p.field, &p.message));
                kept = changed.then(|| workflows::rewrite::rewrite(&d.before, &new).ok()).flatten();
            }
        },
    }
    Ok((kept.unwrap_or_else(|| text.to_owned()), wrong))
}

#[derive(Deserialize)]
struct Proposal {
    text: String,
    #[serde(default)]
    about: String,
}
fn tools() -> Vec<Tool> {
    let text = |about: &str| json!({ "type": "string", "description": about });
    vec![
        Tool {
            name: "look_up",
            about: "Gives exactly what operations take and what events carry. Use it before you write a step that calls an operation, or a condition on what an event carries.",
            input: json!({
                "type": "object",
                "properties": { "names": { "type": "array", "items": { "type": "string" }, "description": "Such as tickets.create or ticket.created" } },
                "required": ["names"]
            }),
        },
        Tool {
            name: "propose",
            about: "Shows the person your text. If it has mistakes, you are told them and can propose again.",
            input: json!({
                "type": "object",
                "properties": {
                    "text": text("The whole text, in TOML"),
                    "about": text("What it does, in two or three plain sentences to the person, in their language: what you chose for them, and what they have to do or check before it works"),
                },
                "required": ["text", "about"]
            }),
        },
    ]
}
fn look_up(v: &View, input: &Value) -> String {
    let mut out = String::new();
    for name in input["names"].as_array().into_iter().flatten().filter_map(Value::as_str).take(20) {
        let r = v.registry();
        let _ = match (r.ops.get(name), r.events.get(name)) {
            (Some(o), _) => {
                writeln!(out, "{name}: {}\nTakes: {}\nGives: {}\n", o.about, json!(o.input), json!(o.output))
            }
            (_, Some(e)) => writeln!(out, "{name}: {}\nevent.data: {}\n", e.about, json!(e.data)),
            _ => writeln!(out, "{name}: there is nothing called this.\n"),
        };
    }
    if out.is_empty() { "Say which names to look up.".into() } else { workflows::expr::cut(&out, LONGEST) }
}

/// Everything that was said, as the model sees it.
fn conversation(d: &Draft) -> Vec<Turn> {
    let mut first = format!("What the person wants:\n{}\n", d.wish);
    if !d.before.trim().is_empty() {
        let _ = write!(
            first,
            "\nThis is what they have now. Change only what is needed for that, and keep the rest as it is:\n{}\n",
            d.before
        );
    }
    let mut turns = vec![Turn::Told(first)];
    for r in &d.rounds {
        match r {
            Round::Answer { blocks, raw, results } => {
                turns.push(Turn::Model { blocks: blocks.clone(), raw: raw.clone() });
                turns.push(Turn::Results(results.clone()));
            }
            Round::Told(text) => turns.push(Turn::Told(text.clone())),
        }
    }
    turns
}
/// What the model has to know to write one. The same for the same product, so providers keep it.
fn system(v: &View, d: &Draft) -> Result<String, Fault> {
    let r = v.registry();
    let mut out = String::from(match d.what {
        What::Workflow => WORKFLOW,
        What::Agent => AGENT,
    });
    let form = match d.what {
        What::Workflow => json!(schemars::schema_for!(workflows::definition::Definition)),
        What::Agent => json!(schemars::schema_for!(crate::definition::Definition)),
    };
    let _ = write!(out, "\n\nThe text in TOML has exactly this form:\n{form}\n\nExamples of texts that work:\n");
    for text in crate::ready::examples(v, d.what == What::Workflow)? {
        let _ = write!(out, "---\n{text}\n");
    }
    out += "---\n\nOperations:\n";
    for o in r.ops.values().filter(|o| !o.needs_person && !o.personal) {
        let _ = writeln!(out, "{}: {}", o.name, o.about);
    }
    if d.what == What::Workflow {
        out += "\nEvents:\n";
        for e in r.events.values() {
            let _ = writeln!(out, "{}: {}", e.kind, e.about);
        }
    }
    out += "\nAgents there are:\n";
    for a in v.list::<Agent>(&(), None, 200)?.items {
        let _ = writeln!(out, "{}: {}", a.definition.name, a.definition.about);
    }
    out += "\nModels there are:\n";
    for p in v.by::<Provider>("since", &(), None, usize::MAX)?.items {
        p.models.iter().for_each(|m| out += &format!("{}\n", m.name));
    }
    let _ = match d.what {
        What::Workflow => write!(out, "\nThe workflow belongs to {}.", d.place.0),
        What::Agent => Ok(()),
    };
    Ok(out)
}
const WORKFLOW: &str = "You write workflows for Plumbline, a product with code, tickets, checks, chat and agents. A \
workflow is a text in TOML that says what starts it and which steps follow. A person tells you what they want in \
their own words. Write the workflow with the propose tool.

Choose the simplest workflow that does it. Use an agent for what needs judgement, and a plain step for what does \
not. Name agents only from the list below. If none fits, say in `about` which agent the person should make first. \
Ask for no more access than the steps need. Give a limit in dollars wherever an agent works. Never write a password \
or a key into the text: name a secret instead. If something is open, choose what most people would, and say so in \
`about`. Only if you cannot even guess what is wanted, answer in words with one question instead of proposing.";
const AGENT: &str = "You describe agents for Plumbline, a product with code, tickets, checks, chat and agents. An \
agent is a text in TOML with its instructions, the tools it can use, where it may work, and its limits. A person \
tells you what they want in their own words. Write the agent with the propose tool.

Write instructions as you would to a capable colleague on their first day: what the work is for, what good work \
looks like, what to do when something is missing, and what to leave alone. Give it only the tools and the access \
that the work needs, and a limit in dollars. Never write a password or a key into the text. If something is open, \
choose what most people would, and say so in `about`. Only if you cannot even guess what is wanted, answer in words \
with one question instead of proposing.";
