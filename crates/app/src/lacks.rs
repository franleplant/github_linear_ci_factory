//! Access that agents asked for and wait for, for those who can give or refuse it (FAC-8, ACC-4).

use agents::lacks::{self, AccessAskOut};
use inbox::home::{Action, Need, NeedKind};
use kernel::access::names::LevelName;
use kernel::*;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// The same access at the same place is one line, however many agents lack it.
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let mut same = BTreeMap::<(Scope, &str, bool), Vec<AccessAskOut>>::new();
    for a in lacks::known(v)?.into_iter().filter(|a| a.refused.is_none() && a.for_you) {
        same.entry((a.place.clone(), word(a.level), a.can_give)).or_default().push(a);
    }
    let mut lines = Vec::new();
    for ((place, level, can_give), all) in same {
        lines.push(line(&all, level, can_give, v.level(&place)? >= Level::Manage));
    }
    Ok(lines)
}
fn word(l: LevelName) -> &'static str {
    match Level::from(l) {
        Level::Manage => "manage",
        Level::Write => "write",
        _ => "read",
    }
}
fn line(all: &[AccessAskOut], level: &str, can_give: bool, manages: bool) -> Need {
    let first = &all[0];
    let place = &first.place_name;
    let agents: BTreeSet<String> = all.iter().map(|a| a.agent.clone()).collect();
    let title = match agents.len() {
        1 => format!("{} asks for {level} access to {place}", first.agent_name),
        n => format!("{n} agents ask for {level} access to {place}"),
    };
    let allows = match level {
        "manage" => format!("change everything in {place}, and who has access to it"),
        "write" => format!("make and change things in {place}, not who has access to it"),
        _ => format!("read what is in {place}, and change nothing"),
    };
    let (it, waits, has) = if agents.len() == 1 { ("it", "It waits", "has") } else { ("they", "They wait", "have") };
    let mut what = format!(
        "With it, {it} can {allows}, until someone takes it back. {waits}, and go{} on once {it} {has} it.",
        if agents.len() == 1 { "es" } else { "" }
    );
    if !can_give {
        let who = match first.who_can.as_slice() {
            [] => "Someone who manages it".into(),
            [one] => one.clone(),
            [some @ .., last] => format!("{} or {last}", some.join(", ")),
        };
        what = if manages {
            format!(
                "Only a person can give it, because something from outside was read before asking. {who} can. {what}"
            )
        } else {
            format!("You cannot give it, because you do not manage {place}. {who} can. {what}")
        };
    }
    let reason = |a: &AccessAskOut| {
        let why = a.why.clone().unwrap_or_else(|| "You may not see why.".into());
        match (a.untrusted, a.from_outside) {
            (true, _) => format!("{why} (It read something from outside before it asked.)"),
            (_, true) => {
                format!("{why} (It works outside of Plumbline, which does not know what it read before it asked.)")
            }
            _ => why,
        }
    };
    let said = match all {
        [one] => reason(one),
        _ => all.iter().map(|a| format!("- **{}**: {}", a.agent_name, reason(a))).collect::<Vec<_>>().join("\n"),
    };
    let ids: Vec<&String> = all.iter().take(100).map(|a| &a.id).collect();
    let act =
        |op: &str, label: &str| Action { label: Some(label.into()), ..crate::home::action(op, json!({ "asks": ids })) };
    let to = if agents.len() == 1 { "Give it access" } else { "Give them access" };
    let give = can_give.then(|| act("agents.give_access", to));
    Need {
        about: format!("access_ask:{}", first.id),
        title: Some(title),
        place: first.place.clone(),
        kind: NeedKind::Request,
        what: crate::at_limit::with_why(all.iter().map(|a| &a.because), &what),
        said: Some(said),
        said_by: None,
        part_of: vec![],
        work: 0,
        serves: None,
        holds_up: agents.into_iter().collect(),
        urgent: false,
        due: None,
        since: all.iter().map(|a| a.at).min().unwrap_or_default(),
        actions: give.into_iter().chain([act("agents.refuse_access", "Refuse")]).collect(),
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }
}
