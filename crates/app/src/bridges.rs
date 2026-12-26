//! What happens in one area because of what happened in another, in the same commit. Areas do not
//! know each other, so they meet here.

mod given;
pub(crate) mod mentions;
mod wanted;

use crate::objects::Product;
use chat::decisions::{self, AskIn};
use chat::model::{Decision, Outcome, PollChoice, Silence};
use kernel::{Event, Fault, Tx};
use workflows::engine::{Attempt, Doing, asked, cannot_ask, decided};
use workflows::expr;
use workflows::model::{RunState, StepState, run_subject};

pub use given::{GIVEN, TO_PLAN, begin as take_up, plan};
pub use mentions::{MENTIONED, begin};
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
        "ticket.assigned" => given::assigned(tx, e),
        "ticket.ready" | "ticket.moved" if given::is_free(e) => given::freed(tx, e),
        "ticket.moved" => tickets::given::went_on(tx, &text("ticket")),
        "ticket.moved_team" => given::moved_team(tx, e),
        "proposal.asked" => given::to_plan(tx, e),
        "claim.evidence_wanted" => wanted::asked(tx, e),
        "agent.worked" | "run.changed" => {
            if e.kind == "run.changed" {
                given::by_workflow(tx, &text("run"))?;
            }
            mentions::worked(tx, &text("run"))
        }
        "run.finished" => {
            decisions::withdraw_for_run(tx, &text("run"), None)?;
            given::ended(tx, &text("run"))?;
            mentions::worked(tx, &text("run"))
        }
        "decision.answered" | "decision.expired" | "decision.withdrawn" => decision_moved(tx, &text("decision")),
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
    match decisions::ask::<Product>(tx, &who, input, Some(step_name(&step.id, a.item)), &tell) {
        Ok(d) => asked(tx, a, &d.id),
        Err(Fault::Refused(r)) => cannot_ask(tx, a, &r.message),
        Err(broken) => Err(broken),
    }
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
