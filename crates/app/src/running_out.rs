//! Access tokens in use that run out, for whoever answers for them (ACC-6). Tokens that were made on one day end
//! on one day, so however many there are, it is one line, with one answer for all.

use ::access::tokens::{Ending, ending};
use inbox::home::{Action, Need, NeedKind};
use kernel::*;
use serde_json::json;
use std::collections::BTreeSet;

const DAY: u64 = 86_400_000;
const DAYS: u32 = 90;

pub fn needs(v: &View) -> Result<Vec<Need>, Fault> {
    let (now, me) = (v.now(), v.actor().member.clone());
    // What one answer takes at most. The rest comes after it.
    let all: Vec<Ending> = ending(v)?.into_iter().take(100).collect();
    let stay: Vec<String> = all.iter().filter(|t| t.can_stay).map(|t| t.token.client()).collect();
    let none_stays = stay.is_empty();
    let stuck: BTreeSet<String> = all.iter().filter(|t| !t.can_stay).map(|t| t.token.client()).collect();
    let all: Vec<Token> = all.into_iter().map(|t| t.token).collect();
    let Some(first) = all.first() else { return Ok(vec![]) };
    let ends = |t: &Token| t.expires.unwrap_or(u64::MAX);
    let ended = all.iter().filter(|t| ends(t) <= now).count();
    let members: BTreeSet<&String> = all.iter().map(|t| &t.member).collect();
    let agents = members.iter().filter(|m| ***m != me).count();
    let name = |m: &str| Ok::<_, Fault>(v.get::<Member>(&m.to_owned())?.map_or_else(|| "An agent".into(), |m| m.name));
    let whose = match (all.len(), agents, members.len()) {
        (1, 0, _) => format!("Your access token “{}”", first.name),
        (1, ..) => format!("The access token of {}", name(&first.member)?),
        (_, a, m) if a == m && a > 1 => format!("The access tokens of {a} agents"),
        (n, 1, 1) => format!("{n} access tokens of {}", name(&first.member)?),
        (n, 0, _) => format!("{n} of your access tokens"),
        (n, ..) => format!("{n} access tokens"),
    };
    let one = all.len() == 1;
    let title = match ended {
        0 if one => format!("{whose} runs out {}", within(ends(first) - now)),
        0 => format!("{whose} run out soon"),
        n if n == all.len() => format!("{whose} ran out"),
        n => format!("{whose} run out, {n} did already"),
    };
    let (it, them) = if one { ("it", "Its program is") } else { ("them", "Their programs are") };
    let what = if none_stays {
        let since = if ended == all.len() { "since then" } else { "once that happens" };
        let made =
            if one { "It was made with another access token" } else { "They were made with other access tokens" };
        format!("{them} refused {since}. {made}, and cannot work longer than that. Create a new one if you need it.")
    } else if ended == 0 {
        format!("{them} refused after that. Keep {it}, and nothing has to change there.")
    } else if ended == all.len() {
        format!("{them} refused since then. Keep {it}, and they are let in again with the same secret.")
    } else {
        format!("{them} refused once that happens. Keep {it}, and they are let in with the same secret.")
    };
    let what = crate::at_limit::with_why([&::access::instead::because(v, members.iter().copied())?].into_iter(), &what);
    let mut said = Vec::new();
    for t in all.iter().filter(|_| !one) {
        let who = if t.member == me { "You".into() } else { name(&t.member)? };
        let when = match ends(t).checked_sub(now) {
            Some(left) if left > 0 => format!("runs out {}", within(left)),
            _ => "ran out".into(),
        };
        let new = if stuck.contains(&t.client()) && !none_stays { ", and needs a new one" } else { "" };
        said.push(format!("- **{who}**, {}: {when}{new}", t.name));
    }
    let clients: Vec<String> = all.iter().map(Token::client).collect();
    let act = |op: &str, input, label: &str| Action { label: Some(label.into()), ..crate::home::action(op, input) };
    Ok(vec![Need {
        about: format!("member:{}", first.member),
        title: Some(title),
        place: Scope::org(),
        kind: NeedKind::Request,
        what,
        said: (!one).then(|| said.join("\n")),
        said_by: None,
        part_of: vec![],
        work: 0,
        serves: None,
        holds_up: members.into_iter().filter(|m| **m != me && ended > 0).cloned().collect(),
        urgent: ends(first) <= now + DAY,
        due: None,
        since: all
            .iter()
            .filter_map(|t| t.expires.map(|e| rules::access::ends_from(t.created, e)))
            .min()
            .unwrap_or(now),
        actions: (!none_stays)
            .then(|| act("access.keep_tokens", json!({ "clients": stay, "days": DAYS }), "Keep for three months"))
            .into_iter()
            .chain([act(
                "access.let_tokens_end",
                json!({ "clients": clients }),
                if one { "Let it end" } else { "Let them end" },
            )])
            .collect(),
        own_words: false,
        same: vec![],
        others: vec![],
        alike: None,
        handed_in: None,
    }])
}
pub(crate) fn within(left: u64) -> String {
    match left.div_ceil(DAY) {
        0 | 1 => "within a day".into(),
        n => format!("in {n} days"),
    }
}
