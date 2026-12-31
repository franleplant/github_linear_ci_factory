//! Agents that get nowhere in one task, for whoever answers for them (FAC-37).

use crate::at_limit::{dollars, quoted};
use agents::circles::{self, CirclingTask, NoFurther};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;

/// All of them are one line, with why and what it cost so far.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let all: Vec<CirclingTask> = circles::known(v)?.into_iter().filter(|t| t.for_you).collect();
    let Some(first) = all.first() else { return Ok(Vec::new()) };
    let one = all.len() == 1;
    let title = match one {
        true => format!("{} gets nowhere with “{}”", first.agent_name, first.name),
        false => format!("{} tasks get nowhere", all.len()),
    };
    let said = match one {
        true => told(v, first),
        false => {
            let line = |t: &CirclingTask| format!("- **{}**, {}: {}", t.agent_name, t.name, told(v, t));
            all.iter().map(line).collect::<Vec<_>>().join("\n")
        }
    };
    let what = match one {
        true if first.cost == 0 => "It was told, and goes on until you tell it what to do, or end it.",
        true => "It was told, and goes on. It spends money until you tell it what to do, or end it.",
        false => "They were told, and go on until you tell them what to do, or end them.",
    };
    let ids: Vec<&String> = all.iter().take(100).map(|t| &t.run).collect();
    let end = crate::home::action("agents.end_tasks", json!({ "runs": ids }));
    let label = Some(if one { "End it" } else { "End them" }.to_owned());
    Ok(vec![Need {
        about: circles::subject(&first.run),
        title: Some(title),
        place: Scope::org(),
        kind: NeedKind::Request,
        what: crate::at_limit::with_why(all.iter().map(|t| &t.because), what),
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
        handed_in: None,
    }])
}
fn told(v: &View, t: &CirclingTask) -> String {
    let ago = |n: &NoFurther| lasted(v.now().saturating_sub(n.since));
    let parts = match (&t.no_further, t.parts, t.done) {
        // Where the money is not what counts, how long it has been says more.
        (Some(n), 0, _) if t.nearest.is_some() => format!(", and no part of a plan done in {}", ago(n)),
        (Some(n), all, done @ 1..) if t.nearest.is_some() => {
            format!(", {done} of {all} parts done, the last one {} ago", ago(n))
        }
        (None, 0, _) => String::new(),
        (Some(n), 0, _) => format!(", and no part of a plan done for {}", dollars(n.cost)),
        (Some(n), all, 0) => format!(", 0 of {all} parts done in {}", ago(n)),
        (Some(n), all, done) => {
            format!(", {done} of {all} parts done, the last one {} and {} ago", dollars(n.cost), ago(n))
        }
        (None, all, done) => format!(", {done} of {all} parts done"),
    };
    let mut all = vec![match &t.nearest {
        None => format!("{} of {} spent{parts}.", dollars(t.cost), dollars(t.limit)),
        Some(n) => format!("{}{parts}.", n.in_words()),
    }];
    let repeated = (t.repeats > 0).then(|| match t.what.as_slice() {
        [] => format!("It repeated itself {} times.", t.repeats),
        what => {
            let what: Vec<String> = what.iter().map(|w| format!("“{w}”")).collect();
            format!("It repeated itself {} times, with {}.", t.repeats, what.join(" and "))
        }
    });
    all.extend(repeated);
    all.extend(quoted(t.said.as_deref(), t.untrusted));
    all.join(" ")
}
/// A length of time in the largest unit that fits.
fn lasted(ms: u64) -> String {
    let minutes = ms / 60_000;
    let (n, unit) = match minutes {
        0..=1 => return "a minute".into(),
        2..120 => (minutes, "minutes"),
        120..2880 => (minutes / 60, "hours"),
        _ => (minutes / 1440, "days"),
    };
    format!("{n} {unit}")
}
