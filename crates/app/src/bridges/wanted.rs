//! Asking an agent for evidence starts its work (EV-22). It writes the check, pushes it and links it
//! to the claim like anyone else. That the claim is supported then is worked out from what ran, and
//! not from what the agent says.

use super::mentions::is_taken_care_of;
use agents::ops::Agent;
use agents::own::{self, Task};
use evidence::claims::{self, Asked};
use evidence::model::Basis;
use kernel::{Event, Fault, Record, Scope, Tx};
use pulls::Pull;
use serde_json::{Value, json};
use tickets::model::Ticket;
use workflows::engine::Start;
use workflows::in_code::Repositories;
use workflows::model::{Cause, Contents, Run, StartedBy};
use workflows::triggers::seen;

/// Rings right after an agent was asked.
pub const WANTED: &str = "evidence.asked_of_agent";

/// In a commit of its own, so that asking does not wait for it (QUAL-4).
pub fn asked(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let Some(agent) = e.data["assignee"].as_str() else { return Ok(()) };
    if tx.is_taken::<Agent>(&agent.to_owned())? && !is_taken_care_of(tx, e, agent)? {
        let what = json!({ "repo": e.data["repo"], "claim": e.data["claim"], "event": seen(tx, e) });
        tx.at(WANTED, &e.scope, what, tx.now())?;
    }
    Ok(())
}

pub fn begin(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |name: &str| payload[name].as_str().unwrap_or_default().to_owned();
    let (repo, claim) = (text("repo"), text("claim"));
    // Taken back, or supplied by someone else already.
    let Some(a) = claims::asked(tx, &repo, &claim)? else { return Ok(()) };
    let Some(agent) = a.wanted.assignee.clone().filter(|_| a.wanted.run.is_none() && a.wanted.not_started.is_none())
    else {
        return Ok(());
    };
    let pull = a.wanted.on.as_deref().and_then(|on| on.strip_prefix("pull:")?.parse::<u64>().ok());
    let pull = pull.map(|id| tx.get::<Pull>(&id)).transpose()?.flatten();
    let contents = match &pull {
        Some(p) => Some(Contents { repo: p.from.repo.clone(), commit: p.head.to_string() }),
        None => Repositories::newest(tx, &repo)?,
    };
    // Whether a ticket came from outside is known to tickets.
    let outside = match &a.from {
        Basis::Ticket { ticket, .. } => {
            tx.get::<Ticket>(ticket)?.is_none_or(|t| t.origins().iter().any(|o| o.untrusted.is_some()))
        }
        _ => false,
    };
    let by = &a.wanted.said.by;
    let cause = Cause {
        by: StartedBy::Event,
        event: payload["event"].clone(),
        author: Some(by.clone()),
        run: by.run.clone(),
        repeats: None,
        replays: None,
    };
    let parent = by.run.as_ref().map(|r| tx.get::<Run>(r)).transpose()?.flatten();
    let start = Start {
        parent,
        contents,
        asked_by: Some(by.member.clone()),
        untrusted: a.untrusted || outside,
        ..Start::new(cause)
    };
    let task = Task {
        agent,
        place: Scope::repo(&repo),
        text: words(&a, &repo, &claim, pull.as_ref()),
        information: vec![format!("The claim: {}", a.text)],
        start,
    };
    let run = own::start(tx, task)?.map(|r| r.id);
    claims::taken_up(tx, &repo, &claim, run)
}

fn words(a: &Asked, repo: &str, claim: &str, pull: Option<&Pull>) -> String {
    let place = match pull {
        Some(p) => format!("It is about pull:{}. Push the check to its branch, {}.", p.id, p.from.branch),
        None => "It is about the main branch. Open a pull request with the check.".into(),
    };
    format!(
        "You are asked to supply evidence that the claim {claim} in the repository {repo} holds. It has to be \
         {level} or stronger. {place}\n\nWhat is missing, in the words of whoever asks:\n\n{why}\n\nTry to show that the claim is wrong before you try to show that it is right. If it \
         is wrong, that is your result. Do not weaken the claim, or a test or proof that is there. Link the check to \
         the claim with evidence.link, say in plain words what it states, and report what it does not cover.",
        level = a.wanted.at_least.word().to_lowercase(),
        why = a.wanted.said.why,
    )
}
