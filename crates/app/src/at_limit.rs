//! Tasks of agents that used up what they may, for whoever decides whether they are worth more (FAC-16).

use agents::at_limit::{self, LimitOf, TaskAtLimit};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;

/// All of them are one line, with what each cost and how far it is.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let all: Vec<TaskAtLimit> = at_limit::known(v, None)?.into_iter().filter(|t| t.for_you).collect();
    let Some(first) = all.first() else { return Ok(Vec::new()) };
    let one = all.len() == 1;
    let title = match one {
        true => match of(first) {
            LimitOf::Money => format!("{} spent all it may on “{}”", first.agent_name, first.name),
            LimitOf::Requests => {
                format!("{} asked its model as often as it may for “{}”", first.agent_name, first.name)
            }
            LimitOf::Time => format!("{} worked as long as it may on “{}”", first.agent_name, first.name),
        },
        false if all.iter().all(|t| of(t) == LimitOf::Money) => {
            format!("{} tasks cost all that they may", all.len())
        }
        false => format!("{} tasks used up what they may", all.len()),
    };
    let said = match one {
        true => told(first),
        false => all
            .iter()
            .map(|t| format!("- **{}**, {}: {}", t.agent_name, t.name, told(t)))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    let ids: Vec<&String> = all.iter().take(100).map(|t| &t.run).collect();
    let act =
        |op: &str, label: String| Action { label: Some(label), ..crate::home::action(op, json!({ "runs": ids })) };
    let more = match of(first) {
        LimitOf::Money => format!("{} more", dollars(first.more)),
        LimitOf::Requests => format!("{} more requests", first.more),
        LimitOf::Time => format!("{} more minutes", first.more),
    };
    let give = match (one, all.iter().all(|t| (of(t), t.more) == (of(first), first.more))) {
        (true, _) => format!("Give {more}"),
        (false, true) => format!("Give each {more}"),
        (false, false) => "Give each as much again".into(),
    };
    let end = if one { "End it" } else { "End them" };
    let what = match one {
        true if first.kept_until.is_some() => {
            "It waits. With more in the next two hours it goes on where it stopped. After that its machine is gone, with \
             all that it did not push. If you end it, its ticket is free again."
        }
        true if first.begins_again => {
            "It waits. Its machine is gone, so with more it begins again, and finds what it had pushed. If you end it, \
             its ticket is free again."
        }
        true => "It waits. With more it goes on where it stopped. If you end it, its ticket is free again.",
        false if all.iter().any(|t| t.kept_until.is_some()) => {
            "They wait. With more they go on where they stopped. Some have files on a machine that is kept for only two \
             hours. If you end them, their tickets are free again."
        }
        false => "They wait. With more they go on where they stopped. If you end them, their tickets are free again.",
    };
    Ok(vec![Need {
        about: at_limit::subject(&first.run),
        title: Some(title),
        place: Scope::org(),
        kind: NeedKind::Request,
        what: crate::at_limit::with_why(all.iter().map(|t| &t.because), what),
        said: Some(said),
        said_by: None,
        part_of: if one { first.about.iter().cloned().collect() } else { vec![] },
        work: 0,
        serves: None,
        holds_up: all.iter().map(|t| t.agent.clone()).collect::<std::collections::BTreeSet<_>>().into_iter().collect(),
        urgent: false,
        due: None,
        since: first.since,
        actions: vec![act("agents.give_more", give), act("agents.end_tasks", end.into())],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }])
}
/// Begins with why it is for them, if that is the same for all of it.
pub(crate) fn with_why<'a>(mut all: impl Iterator<Item = &'a Option<String>>, what: &str) -> String {
    match all.next() {
        Some(Some(why)) if all.all(|w| w.as_ref() == Some(why)) => format!("{why} {what}"),
        _ => what.into(),
    }
}
fn of(t: &TaskAtLimit) -> LimitOf {
    t.reached.as_ref().map_or(LimitOf::Money, |r| r.of)
}
/// What came of it so far.
fn told(t: &TaskAtLimit) -> String {
    let parts = if t.parts > 0 { format!(", {} of {} parts done", t.done, t.parts) } else { String::new() };
    let mut all = vec![match &t.reached {
        None => format!("{} spent{parts}.", dollars(t.cost)),
        Some(r) if t.cost == 0 => format!("{}{parts}.", r.in_words()),
        Some(r) => format!("{}, {} spent{parts}.", r.in_words(), dollars(t.cost)),
    }];
    if t.rest_elsewhere {
        all.push("The rest of what it may cost went to its machine or to other steps.".into());
    }
    if t.repeats.is_some() {
        all.push("It went in circles.".into());
    }
    all.extend(quoted(t.said.as_deref(), t.untrusted));
    all.join(" ")
}
/// What an agent said, with where it may come from.
pub(crate) fn quoted(said: Option<&str>, untrusted: bool) -> Option<String> {
    let whence = if untrusted { " (It read something from outside.)" } else { "" };
    said.map(|said| format!("“{said}”{whence}"))
}
/// Cents, or what is less than one of them.
pub(crate) fn dollars(millionths: u64) -> String {
    if millionths > 0 && millionths < 10_000 {
        return "less than $0.01".into();
    }
    crate::costs::dollars(millionths)
}
