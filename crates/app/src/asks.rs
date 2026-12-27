//! Agents ask people through decisions. Neither area knows the other, so they meet here: the answer
//! goes to the agent, and a question that no agent waits for any more is withdrawn (FAC-8).

use agents::people::{self, Ended};
use chat::decisions;
use chat::model::{Decision, Outcome};
use kernel::{Event, Fault, Tx};

pub fn on_event(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    match e.kind.as_str() {
        "decision.answered" | "decision.expired" | "decision.withdrawn" => ended(tx, &text("decision")),
        // When the whole run is over, `bridges` withdraws all of them.
        "step.changed" => {
            for d in decisions::open_of_run(tx, &text("run"))? {
                if people::is_over(tx, &d)? {
                    decisions::no_longer_needed(tx, &d)?;
                }
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn ended(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(d) = tx.get::<Decision>(&id.to_owned())?.map(|d| d.at(tx.now())) else { return Ok(()) };
    let chosen = d.chosen.and_then(|c| d.options.get(c)).map(|o| o.label.as_str());
    let how = match (d.state, chosen) {
        (Outcome::Open, _) => return Ok(()),
        (Outcome::Withdrawn, _) => Ended::Withdrawn,
        (Outcome::Answered, Some(option)) => Ended::Chosen { option, comment: &d.comment, in_time: true },
        (_, Some(option)) => Ended::Chosen { option, comment: "", in_time: false },
        (_, None) => Ended::Silence { stop: d.on_silence == chat::model::Silence::Stop },
    };
    people::answered(tx, id, &how)?;
    // Someone changed an earlier answer, and the agent that got that one may still be at work.
    let (Some(old), Some(option)) = (&d.instead_of, chosen.filter(|_| d.hears.is_some())) else { return Ok(()) };
    match tx.get::<Decision>(old)?.and_then(|o| o.run) {
        Some(run) => people::changed(tx, &run, id, &d.question, option, &d.comment),
        None => Ok(()),
    }
}
