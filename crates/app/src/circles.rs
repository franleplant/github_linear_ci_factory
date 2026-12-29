//! Agents that do the same again and again in one task, for whoever answers for them (FAC-37).

use crate::at_limit::{dollars, quoted};
use agents::circles::{self, CirclingTask};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;

/// All of them are one line, with what each repeats and what it cost so far.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let all: Vec<CirclingTask> = circles::known(v)?.into_iter().filter(|t| t.for_you).collect();
    let Some(first) = all.first() else { return Ok(Vec::new()) };
    let one = all.len() == 1;
    let title = match one {
        true => format!("{} goes in circles with “{}”", first.agent_name, first.name),
        false => format!("{} tasks go in circles", all.len()),
    };
    let said = match one {
        true => told(first),
        false => {
            let line = |t: &CirclingTask| format!("- **{}**, {}: {}", t.agent_name, t.name, told(t));
            all.iter().map(line).collect::<Vec<_>>().join("\n")
        }
    };
    let what = match one {
        true => "It was told, and goes on. It spends money until you tell it what to do, or end it.",
        false => "They were told, and go on. They spend money until you tell them what to do, or end them.",
    };
    let ids: Vec<&String> = all.iter().take(100).map(|t| &t.run).collect();
    let end = crate::home::action("agents.end_tasks", json!({ "runs": ids }));
    let label = Some(if one { "End it" } else { "End them" }.to_owned());
    Ok(vec![Need {
        about: circles::subject(&first.run),
        title: Some(title),
        place: Scope::org(),
        kind: NeedKind::Request,
        what: what.into(),
        said: Some(said),
        said_by: None,
        part_of: if one { first.about.iter().cloned().collect() } else { vec![] },
        work: 0,
        serves: None,
        holds_up: all.iter().map(|t| t.agent.clone()).collect::<BTreeSet<_>>().into_iter().collect(),
        urgent: false,
        due: None,
        since: first.since,
        actions: vec![Action { label, ..end }],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
    }])
}
fn told(t: &CirclingTask) -> String {
    let parts = if t.parts > 0 { format!(", {} of {} parts done", t.done, t.parts) } else { String::new() };
    let mut all = vec![format!("{} of {} spent{parts}.", dollars(t.cost), dollars(t.limit))];
    all.push(match t.what.as_slice() {
        [] => format!("It repeated itself {} times.", t.repeats),
        what => {
            let what: Vec<String> = what.iter().map(|w| format!("“{w}”")).collect();
            format!("It repeated itself {} times, with {}.", t.repeats, what.join(" and "))
        }
    });
    all.extend(quoted(t.said.as_deref(), t.untrusted));
    all.join(" ")
}
