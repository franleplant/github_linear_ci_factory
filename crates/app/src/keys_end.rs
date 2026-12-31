//! Keys of connected services and of model providers that end soon, or whose replacement was refused, for those
//! who can enter a new one (FAC-2, FAC-19). Once a key is refused while work waits, that has a line of its own.

use agents::keys::AboutKey;
use agents::{connections, outage, providers, stopped};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const DAY: u64 = 86_400_000;
/// A key can have been made long before it was entered, so one with an end is taken to last this long at least.
const MONTH: u64 = 30 * DAY;

struct Of {
    name: String,
    about: String,
    place: Scope,
    /// How to enter a new one.
    op: &'static str,
    which: Value,
    key: AboutKey,
    /// The new key was let in, but not for what an agent wanted first.
    lacks: bool,
}
pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let mut all = Vec::new();
    let stopped: BTreeSet<String> = stopped::known(v)?.into_iter().map(|(c, _)| c.id).collect();
    for c in v.list::<connections::Connection>(&(), None, usize::MAX)?.items {
        let lacks = c.trouble.is_some() && c.about_key.as_ref().is_some_and(|k| k.untried);
        let worth = |k: &AboutKey| lacks || is_worth_a_line(k, v.now());
        let Some(key) = c.about_key.filter(|k| !stopped.contains(&c.id) && worth(k)) else { continue };
        let place = connections::place(&c.id);
        if v.level(&place)? < Level::Manage {
            continue;
        }
        let agents = v.as_system("they manage it, and hear only how many need it", |v| connections::users(v, &c.id))?;
        let (about, which) = (place.0.clone(), json!({ "connection": c.id }));
        all.push(line(
            v.now(),
            Of { name: c.name, about, place, op: "connections.connect", which, key, lacks },
            agents.len(),
        ));
    }
    if v.level(&Scope::org())? >= Level::Manage {
        let away: BTreeSet<String> = outage::known(v)?.into_iter().map(|(_, p)| p.id).collect();
        for p in v.list::<providers::Provider>(&(), None, usize::MAX)?.items {
            let Some(key) = p.about_key.filter(|k| !away.contains(&p.id) && is_worth_a_line(k, v.now())) else {
                continue;
            };
            let agents = providers::users(v, &p.id)?.len();
            let (about, which) = (format!("provider:{}", p.id), json!({ "provider": p.id, "kind": p.kind }));
            let of = Of { name: p.name, about, place: Scope::org(), op: "providers.connect", which, key, lacks: false };
            all.push(line(v.now(), of, agents));
        }
    }
    Ok(all)
}
fn starts(k: &AboutKey, ends: u64) -> u64 {
    k.since.min(ends.saturating_sub(MONTH))
}
fn is_worth_a_line(k: &AboutKey, now: u64) -> bool {
    k.refused.is_some() || k.ends.is_some_and(|e| rules::access::is_ending(starts(k, e), e, now))
}
fn line(now: u64, of: Of, agents: usize) -> Need {
    let (name, k) = (&of.name, &of.key);
    let left = k.ends.map(|e| e.saturating_sub(now));
    let users = match agents {
        0 => "No agent has it now.".into(),
        1 => "1 agent needs it.".into(),
        n => format!("{n} agents need it."),
    };
    let act = |label: &str| Action { label: Some(label.into()), ..crate::home::action(of.op, of.which.clone()) };
    let mut actions = vec![act("Enter a new key")];
    let (title, what) = match (k.refused, left) {
        _ if of.lacks => (
            format!("The new key of {name} did not work for an agent"),
            "It may lack a right. The key before is not used in its place, because it may do more.".into(),
        ),
        (Some(_), left) => {
            actions.push(act("Keep the one before"));
            let until = match left {
                Some(0) => ", which should have ended already".into(),
                Some(left) => format!(", which runs out {}", crate::running_out::within(left)),
                None => String::new(),
            };
            (format!("{name} refused its new key"), format!("Nothing stopped: the one before is used again{until}."))
        }
        (None, Some(0)) => {
            (format!("The key of {name} should have ended"), format!("{users} They stop once it is refused."))
        }
        (None, left) => (
            format!("The key of {name} runs out {}", crate::running_out::within(left.unwrap_or_default())),
            format!("{users} Enter a new one before that, and nothing stops."),
        ),
    };
    Need {
        about: of.about,
        title: Some(title),
        place: of.place,
        kind: NeedKind::Request,
        what,
        said: None,
        said_by: None,
        part_of: vec![],
        work: 0,
        serves: None,
        holds_up: vec![],
        urgent: left.is_some_and(|l| l <= DAY),
        due: None,
        since: k.refused.unwrap_or_else(|| k.ends.map_or(now, |e| rules::access::ends_from(starts(k, e), e))),
        actions,
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }
}
