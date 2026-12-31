//! Agents that stopped because the one person who answered for them left, for those who manage members (ACC-5). An
//! identity provider takes someone out without asking who has their agents from then on, and so does whoever leaves by
//! themselves, so otherwise this is found when work is missed.

use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;
use std::collections::BTreeMap;

pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    if v.level(&Scope::org())? < Level::Manage {
        return Ok(vec![]);
    }
    let mut of: BTreeMap<String, Vec<Member>> = BTreeMap::new();
    for a in v.by::<Member>("sponsor", &("member",), None, usize::MAX)?.items {
        if let (true, Some(Subject::Member(s))) = (a.active && a.is_agent(), a.sponsor.clone()) {
            of.entry(s).or_default().push(a);
        }
    }
    let mut all = Vec::new();
    for (from, mut agents) in of {
        let who = v.get::<Member>(&from)?;
        if who.as_ref().is_some_and(|m| m.active) {
            continue;
        }
        let name = who.as_ref().map_or("Someone", |m| m.name.as_str());
        let about = format!("member:{from}");
        let left = v.history(&about, None, 20)?.into_iter().find(|h| h.event.kind == "member.removed");
        agents.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
        let title = match agents.as_slice() {
            [one] => format!("{} stopped, because {name} left", one.name),
            many => format!("{} agents stopped, because {name} left", many.len()),
        };
        let take = json!({ "from": from, "to": { "member": v.actor().member } });
        all.push(Need {
            about,
            title: Some(title),
            place: Scope::org(),
            kind: NeedKind::Request,
            what: if agents.len() == 1 {
                "It goes on once someone answers for it. To choose somebody else, open the page of whoever left.".into()
            } else {
                "They go on once someone answers for them. To choose somebody else, open the page of whoever left."
                    .into()
            },
            said: (agents.len() > 1)
                .then(|| agents.iter().map(|a| format!("- {}", a.name)).collect::<Vec<_>>().join("\n")),
            said_by: None,
            part_of: vec![],
            work: 0,
            serves: None,
            holds_up: agents.iter().map(|a| a.id.clone()).collect(),
            urgent: false,
            due: None,
            since: left.map_or_else(|| v.now(), |h| h.at),
            actions: vec![Action {
                label: Some(if agents.len() == 1 { "Answer for it" } else { "Answer for them" }.into()),
                ..crate::home::action("access.hand_over", take)
            }],
            own_words: false,
            same: vec![],
            others: vec![],
            alike: None,
            handed_in: None,
        });
    }
    Ok(all)
}
