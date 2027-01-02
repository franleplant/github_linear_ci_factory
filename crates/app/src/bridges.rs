//! What happens in one area because of what happened in another, in the same commit. Areas do not
//! know each other, so they meet here.

mod given;
pub(crate) mod hears;
mod meanwhile;
pub(crate) mod mentions;
mod returned;
mod wanted;

use crate::objects::Product;
use chat::decisions::{self, AskIn, ByStep};
use chat::model::{Decision, Finding, Outcome, PollChoice, Silence};
use kernel::{Author, Event, Fault, Tx};
use std::collections::BTreeSet;
use workflows::engine::{Attempt, Doing, asked, cannot_ask, decided};
use workflows::expr;
use workflows::model::{RunState, StepState, run_subject};

pub use given::{ELSEWHERE, GIVEN, NEXT, TO_LOOK, TO_PLAN, begin as take_up, is_silent, look, next, plan, whom, wrote};
pub use hears::{WRITTEN, hear, who as who_hears};
pub use meanwhile::works_elsewhere;
pub use mentions::{MENTIONED, begin};
pub use returned::{ASKED, begin as settle};
pub use wanted::{WANTED, begin as supply};

pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        "step.asks" => step_asks(tx, &serde_json::from_value(e.data.clone())?),
        // Its time was up, or it was cancelled. After an answer there is nothing left to withdraw.
        "step.changed" if e.data["state"] != serde_json::to_value(StepState::Waiting)? => {
            let step = step_name(&text("step"), e.data["item"].as_u64().unwrap_or_default());
            decisions::withdraw_for_run(tx, &text("run"), Some(&step))
        }
        "message.mentioned" => mentions::mentioned(tx, e),
        "message.posted" => hears::posted(tx, e),
        "ticket.assigned" => given::assigned(tx, e),
        "ticket.changed" => meanwhile::changed(tx, e),
        "ticket.closed" => {
            meanwhile::not_theirs(tx, e)?;
            crate::left_over::on_closed(tx, e)
        }
        "ticket.taken_over" | "ticket.given_to_another" => meanwhile::not_theirs(tx, e),
        "ticket.ready" | "ticket.moved" if given::is_free(e) => {
            given::freed(tx, e)?;
            given::one_more(tx, e)
        }
        "ticket.created" => given::one_more(tx, e),
        "ticket.agents_keep_on" => given::keep_on(tx, e),
        "agent.begins_like" => {
            let of = |name: &str| e.data[name].as_str().unwrap_or_default();
            tickets::suits::begins_like(tx, of("agent"), of("like"))
        }
        "ticket.moved" => tickets::given::went_on(tx, &text("ticket")),
        "ticket.hold_expired" => given::lapsed(tx, e),
        "ticket.released" => given::given_back(tx, e),
        "ticket.moved_team" => given::moved_team(tx, e),
        "proposal.asked" => given::to_plan(tx, e),
        "project.look_due" => given::to_look(tx, e),
        "claim.evidence_wanted" => wanted::asked(tx, e),
        "pull.reviewed" if e.data["verdict"] == "request_changes" => returned::reviewed(tx, e),
        "pull.reviewed" if e.data["verdict"] == "approve" => returned::good_as_it_is(tx, e),
        "pull.moved" if e.data["to"] == "closed" || e.data["to"] == "merged" => returned::good_as_it_is(tx, e),
        "pull.assumption_settled" if e.data["corrected"] == true => returned::corrected(tx, e),
        "pull.handed_over" => returned::asked(tx, e),
        "pull.request_ended" if e.data["state"] != "answered" => returned::not_wanted(tx, e),
        "agent.worked" | "run.changed" => {
            if e.kind == "run.changed" {
                given::by_workflow(tx, &text("run"))?;
            }
            mentions::worked(tx, &text("run"))
        }
        "run.finished" => {
            tx.as_system("whoever asked has to know that nobody works on it", |tx| {
                pulls::hand::run_ended(tx, &text("run"))
            })?;
            decisions::withdraw_for_run(tx, &text("run"), None)?;
            given::ended(tx, &text("run"))?;
            mentions::worked(tx, &text("run"))
        }
        "decision.asked" => given::asks(tx, &text("decision")),
        "decision.answered" | "decision.expired" | "decision.withdrawn" => {
            decision_moved(tx, &text("decision"))?;
            given::knows(tx, &text("decision"))
        }
        _ => Ok(()),
    }
}

/// How a decision remembers which step asked for it.
fn step_name(step: &str, item: u64) -> String {
    format!("{step}/{item}")
}

/// A step of a run needs an answer. The question goes to the run's own discussion (FAC-8, WF-3).
fn step_asks(tx: &mut Tx, a: &Attempt) -> Result<(), Fault> {
    let doing = Doing::load(tx, &a.run)?;
    let Some(i) = doing.find(a.at, a.item) else { return Ok(()) };
    let step = doing.step(i)?.clone();
    let Some(ask) = step.ask else { return Ok(()) };
    let question = match expr::fill(&ask.question.as_str().into(), &doing.about(Some(i))) {
        Ok(q) => q.as_str().map_or_else(|| q.to_string(), str::to_owned),
        Err(why) => return cannot_ask(tx, a, &why),
    };
    let case = case(&doing);
    let found = found(&doing, usize::try_from(a.at).unwrap_or(usize::MAX), &ask.question);
    let input = AskIn {
        conversation: run_subject(&a.run),
        question: expr::cut(&question, 1999),
        recommended: ask.recommend.as_ref().and_then(|r| ask.options.iter().position(|o| o == r)),
        options: ask
            .options
            .into_iter()
            .map(|label| PollChoice {
                label,
                consequence: String::new(),
                approves: false,
                own_words: false,
                does: None,
            })
            .collect(),
        ask: ask.of,
        // Both end at the same moment.
        deadline: doing.steps[i].until,
        // The step fails, because no answer is never an approval.
        on_silence: if ask.hours.is_some() { Silence::Stop } else { Silence::Wait },
        ..AskIn::default()
    };
    // Asking in its own discussion is not an ability that a workflow has to be given.
    let mut who = doing.actor();
    who.caps.clear();
    // With nobody named, whoever started it hears of it, or whoever answers for the workflow.
    let hears = doing.run.cause.author.clone().map(|a| a.member).unwrap_or_else(|| doing.workflow.owner.clone());
    let tell = if input.ask.is_empty() { vec![hears] } else { Vec::new() };
    let by = ByStep { name: step_name(&step.id, a.item), case, found };
    match decisions::ask::<Product>(tx, &who, input, Some(by), &tell) {
        Ok(d) => asked(tx, a, &d.id),
        Err(Fault::Refused(r)) => cannot_ask(tx, a, &r.message),
        Err(broken) => Err(broken),
    }
}

/// What a run is about, if two runs of the workflow can be about different things.
fn case(doing: &Doing) -> Option<String> {
    let run = &doing.run;
    match run.cause.event["subject"].as_str() {
        Some(subject) => Some(subject.to_owned()),
        // What it was given is told apart by nothing else.
        None => (!run.inputs.is_empty()).then(|| run_subject(&run.id)),
    }
}
/// How much of what a step found is shown to whoever is asked.
const FOUND: usize = 1500;
/// What the agents before a question found out, those nearest to it. Whoever agrees to something has to
/// know what it is, also where the question does not say so.
fn found(doing: &Doing, asks: usize, question: &str) -> Vec<Finding> {
    let mut near = doing.d.needs(asks);
    let mut seen = BTreeSet::new();
    let mut all = Vec::new();
    while all.is_empty() && !near.is_empty() {
        let mut further = Vec::new();
        for id in near {
            let Some(at) = doing.d.steps.iter().position(|s| s.id == id).filter(|_| seen.insert(id.clone())) else {
                continue;
            };
            let step = &doing.d.steps[at];
            let said = step.agent.as_ref().and_then(|agent| {
                let i = doing.find(at as u64, 0)?;
                let text = doing.steps[i].output["summary"].as_str()?.trim();
                Some((agent.agent.clone(), expr::cut(text, FOUND))).filter(|(_, text)| !text.is_empty())
            });
            match said {
                // The question says it already.
                Some(_) if question.contains(&format!("steps.{id}.output")) => {}
                Some((by, text)) => all.push(Finding {
                    step: if step.name.is_empty() { id } else { step.name.clone() },
                    by: Some(Author { member: by, client: None, run: Some(doing.run.id.clone()) }),
                    text,
                }),
                None => further.extend(doing.d.needs(at)),
            }
        }
        near = further;
    }
    all
}

/// Tells the run that asked.
fn decision_moved(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(d) = tx.get::<Decision>(&id.to_owned())?.map(|d| d.at(tx.now())) else { return Ok(()) };
    let chosen = d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.as_str());
    match d.state {
        Outcome::Open => Ok(()),
        Outcome::Answered => decided(tx, &d.id, chosen.ok_or("The answer is missing.")),
        Outcome::Expired => decided(tx, &d.id, Err("Nobody answered in time, which is not an approval.")),
        Outcome::Withdrawn => decided(tx, &d.id, Err("The question was withdrawn.")),
    }
}

/// What people call the state of a run.
pub fn state_name(s: RunState) -> &'static str {
    match s {
        RunState::Queued => "In line",
        RunState::Running => "Running",
        RunState::Waiting => "Waiting",
        RunState::Paused => "Paused",
        RunState::Cancelling => "Stopping",
        RunState::Succeeded => "Succeeded",
        RunState::Failed => "Failed",
        RunState::Cancelled => "Cancelled",
    }
}
