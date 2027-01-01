//! Budgets that are used up while work waits, for whoever decides what goes on (FAC-16, ADM-3).

use crate::at_limit::dollars;
use agents::short::{Stands, WaitingOut, known, lacking};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;
use tickets::model::Ticket;
use workflows::model::{Money, Told};

/// What tickets know of a piece of work.
pub fn in_line(v: &View, about: &str) -> Result<Stands, Fault> {
    let Some(t) = about.strip_prefix("ticket:") else { return Ok(Stands::default()) };
    let Some(t) = v.get::<Ticket>(&t.to_owned())? else { return Ok(Stands::default()) };
    let waits = v.as_system("each is then read as the reader", |v| tickets::links::waits_on_it(v, &t.id))?;
    let mut holds_up = 0;
    for w in waits {
        holds_up += u64::from(v.get::<Ticket>(&w.id)?.is_some());
    }
    let put_first = v.as_system("only whether someone put it first", |v| tickets::first::ahead(v, &t.team))?;
    Ok(Stands { comes_first: t.priority == 0 || put_first.contains_key(&t.id), holds_up, title: Some(t.title) })
}

/// Each budget is one line, with all that waits for it.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    for m in v.list::<Money>(&(), None, usize::MAX)?.items {
        if m.id.starts_with("run:") || m.clone().at(v.now()).told != Told::Up {
            continue;
        }
        if let Some(w) = known(v, &m.id)?.filter(|w| w.can_decide && (w.unseen > 0 || w.work.iter().any(|w| w.waits))) {
            all.push(need(v, &w)?);
        }
    }
    Ok(all)
}
fn need(v: &View, all: &WaitingOut) -> Result<Need, Fault> {
    let m = &all.budget;
    let about = format!("budget:{}", m.id);
    let whose = crate::inbox::title(v, &about)?.unwrap_or_default();
    let whose = whose.replacen("The ", "the ", 1);
    let waits: Vec<_> = all.work.iter().filter(|w| w.waits).collect();
    let title = match (waits.as_slice(), all.unseen) {
        ([one], 0) => format!("“{}” waits, because {whose} is used up", one.stands.title.as_ref().unwrap_or(&one.name)),
        ([], 1) => format!("Work that you cannot see waits, because {whose} is used up"),
        ([], n) => format!("{n} pieces of work that you cannot see wait, because {whose} is used up"),
        (_, n) => format!("{} pieces of work wait, because {whose} is used up", waits.len() as u64 + n),
    };
    let more = lacking(&waits, all.unseen_next, all.left);
    let label = if more == 0 { "Let all go on".into() } else { format!("Let all go on with {} more", dollars(more)) };
    #[allow(clippy::cast_precision_loss)]
    let input = json!({ "budget": m.id, "dollars": more as f64 / 1e6 });
    Ok(Need {
        about,
        title: Some(title),
        place: m.place.clone(),
        kind: NeedKind::Request,
        what: format!(
            "{} of {} is spent. {}",
            dollars(m.spent),
            dollars(m.limit),
            if waits.is_empty() {
                "Let it go on with more, or wait until the budget starts again."
            } else {
                "Choose what goes on."
            }
        ),
        said: None,
        said_by: None,
        part_of: vec![],
        work: waits.iter().map(|w| w.stands.holds_up).sum(),
        serves: None,
        holds_up: waits.iter().filter_map(|w| w.agent.clone()).collect::<BTreeSet<_>>().into_iter().collect(),
        urgent: waits.iter().any(|w| w.stands.comes_first),
        due: None,
        since: waits.iter().filter_map(|w| w.since).min().unwrap_or(m.since),
        actions: vec![Action { label: Some(label), ..crate::home::action("budgets.let_go_on", input) }],
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    })
}
