//! Work that waits for a model that does not answer, for those who can put that right and for those whose
//! work it is (FAC-2). However much of it there is, it is one line.

use ::inbox::home::{Need, NeedKind};
use agents::outage::{self, Outage};
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;
use workflows::jumps;

pub fn needs(v: &View, me: &str) -> Result<Vec<Need>, Fault> {
    let can_repair = v.level(&Scope::org())? >= Level::Manage;
    let mut all = Vec::new();
    for (o, p) in outage::known(v)? {
        let (tasks, agents) = waiting(v, &o, me, can_repair)?;
        if tasks == 0 {
            continue;
        }
        let why = p.trouble.unwrap_or_else(|| "It does not answer.".into());
        let then = match can_repair {
            true => "The work goes on by itself once it answers.",
            false => {
                "Those who manage the organization were told, and can put it right. Then the work goes on by itself."
            }
        };
        let again = crate::home::action("providers.try", json!({ "provider": p.id, "model": o.model }));
        all.push(Need {
            about: format!("provider:{}", p.id),
            title: Some(format!("{}: {} does not answer", counted(tasks), p.name)),
            place: Scope::org(),
            kind: NeedKind::Failure,
            what: then.into(),
            said: Some(why),
            said_by: None,
            part_of: vec![],
            work: tasks,
            serves: None,
            holds_up: agents.into_iter().collect(),
            urgent: false,
            due: None,
            since: o.since,
            actions: can_repair
                .then(|| ::inbox::home::Action { label: Some("Try it now".into()), ..again })
                .into_iter()
                .collect(),
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
fn counted(tasks: u64) -> String {
    if tasks == 1 { "A task waits".into() } else { format!("{tasks} tasks wait") }
}
/// How many tasks wait for it, and which agents have them: all of them, or those that they began or answer
/// for.
fn waiting(v: &View, o: &Outage, me: &str, all: bool) -> Result<(u64, BTreeSet<String>), Fault> {
    let waits =
        v.as_system("only what they began or answer for is told, or how much there is", |v| outage::waiting(v, o))?;
    let (mut tasks, mut agents) = (0, BTreeSet::new());
    for (r, s) in waits {
        if all || r.asked_by.as_deref() == Some(me) || jumps::answers(v, &format!("agent:{}", s.agent))? {
            tasks += 1;
            agents.insert(s.agent);
        }
    }
    Ok((tasks, agents))
}
/// The agents all of whose work waits for a model, so that nobody wonders why nothing is heard of them.
pub fn quiet(v: &View) -> Result<BTreeSet<String>, Fault> {
    v.as_system("only used to leave out a second line about the same", |v| {
        let mut all = BTreeSet::new();
        for (o, _) in outage::known(v)? {
            all.extend(outage::waiting(v, &o)?.into_iter().map(|(_, s)| s.agent));
        }
        Ok(all)
    })
}
