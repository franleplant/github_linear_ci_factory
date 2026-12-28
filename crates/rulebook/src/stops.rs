//! What a rule stops, and what a refusal says about the rule behind it (FAC-28).

use crate::ops::MOST;
use crate::{Kinds, Rule};
use kernel::op::Refusal;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// What stands behind a rule, for whoever it stops.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleBehind")]
pub struct Behind {
    /// Such as `branch_rule:k3f9a`. Pass it to `rules.get` or `rules.question`.
    pub rule: String,
    pub title: String,
    /// None if it was brought in from elsewhere without one.
    pub reason: Option<String>,
    /// The person who agreed to it.
    pub agreed_by: String,
    /// Some of the people who can change it, for whoever can see the members.
    pub can_change: Vec<String>,
}
/// What stands behind these rules. Those that the actor cannot see are left out, and so are those
/// that nobody set.
pub fn behind(v: &View, rules: &[String]) -> Result<Vec<Behind>, Fault> {
    let mut all: Vec<Behind> = Vec::new();
    for id in rules {
        if all.iter().any(|b| b.rule == *id) {
            continue;
        }
        let Some(r) = v.get::<Rule>(id)? else { continue };
        let kind = r.id.split(':').next().unwrap_or_default();
        let kind = v.service::<Kinds>()?.0.iter().find(|k| k.name == kind);
        let (Some(kind), Some(last)) = (kind, r.last().filter(|s| !s.removed)) else { continue };
        all.push(Behind {
            title: (kind.now)(v, &r)?.title,
            reason: last.reason.clone(),
            agreed_by: last.agreed_by.clone(),
            can_change: {
                // Who is closest to it first.
                let mut all = crate::others(v, id)?;
                all.extend(
                    v.who_manages(&r.place)?.into_iter().map(|m| m.id).filter(|m| !all.contains(m)).collect::<Vec<_>>(),
                );
                all
            },
            rule: id.clone(),
        });
    }
    Ok(all)
}

/// Adds to a refusal which rules it comes from, why they are there, and who can change them. `about`
/// is what was stopped, such as `pull:12`, and `place` is where that is.
pub fn because(v: &View, refused: Fault, rules: &[String], about: &str, place: &Scope) -> Result<Fault, Fault> {
    let all = behind(v, rules)?;
    let Fault::Refused(mut r) = refused else { return Ok(refused) };
    if all.is_empty() {
        return Ok(Fault::Refused(r));
    }
    let name = |id: &String| Ok::<_, Fault>(v.get::<Member>(id)?.map(|m| m.name));
    for b in &all {
        let why = match &b.reason {
            Some(why) => format!("The reason given for this rule ({}) is: {}", b.title, why.trim()),
            None => format!("Nobody gave a reason for this rule ({}).", b.title),
        };
        let end = if why.ends_with(['.', '!', '?']) { "" } else { "." };
        let who = b.can_change.iter().map(name).collect::<Result<Vec<_>, _>>()?;
        let who: Vec<String> = who.into_iter().flatten().collect();
        let who = match who.as_slice() {
            [] => "Someone who manages it".into(),
            [one] => one.clone(),
            [some @ .., last] => format!("{} or {last}", some.join(", ")),
        };
        r.message += &format!(
            " {why}{end} {who} can change it. Ask about it under Agents, Rules, or with rules.question and {}.",
            b.rule
        );
    }
    if !r.detail.is_object() {
        r.detail = json!({});
    }
    let stopped: Vec<_> = all.iter().map(|b| json!({ "rule": b.rule, "about": about, "place": place })).collect();
    if let Some(d) = r.detail.as_object_mut() {
        d.insert("rules".into(), serde_json::to_value(all)?);
        d.insert("stopped".into(), stopped.into());
    }
    Ok(Fault::Refused(r))
}

/// Adds to `detail`, an object, the rules behind all of these refusals, for an operation that is
/// refused because of several.
pub fn join<'a>(detail: &mut Value, refused: impl Iterator<Item = &'a Refusal>) {
    let (mut rules, mut stopped) = (Vec::new(), Vec::new());
    for r in refused.filter(|r| is_of_a_rule(r)) {
        for (all, name) in [(&mut rules, "rules"), (&mut stopped, "stopped")] {
            for one in r.detail[name].as_array().into_iter().flatten() {
                if !all.contains(one) {
                    all.push(one.clone());
                }
            }
        }
    }
    if !rules.is_empty() {
        detail["rules"] = rules.into();
        detail["stopped"] = stopped.into();
    }
}

/// How often a rule stopped someone from the same thing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RuleStop")]
pub struct Stop {
    pub rule: String,
    /// What was stopped, such as `pull:12`.
    pub about: String,
    pub by: Author,
    pub times: u64,
    /// The last time, in milliseconds since 1970.
    pub at: u64,
    pub place: Scope,
}
impl Record for Stop {
    const TABLE: &'static str = "rulebook_stop";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.rule.clone(), self.about.clone(), self.by.member.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}
events! {
    RuleStopped "rule.stopped" "A rule stopped someone from doing something." { rule: String, about: String, by: String }
}

/// What a rule has stopped, as far as the actor may see that, the latest first.
pub(crate) fn of(v: &View, rule: &str) -> Result<Vec<Stop>, Fault> {
    let mut all = v.list::<Stop>(&(rule,), None, MOST)?.items;
    all.sort_by(|a, b| (b.at, &b.about).cmp(&(a.at, &a.about)));
    Ok(all)
}

pub(crate) fn is_of_a_rule(r: &Refusal) -> bool {
    r.detail["stopped"].is_array()
}
/// Keeps that rules stopped someone. What is refused leaves nothing behind, so the kernel calls this
/// afterwards, by itself. An operation that succeeds in part calls it for what it refused.
pub fn keep(tx: &mut Tx, who: &Author, r: &Refusal) -> Result<(), Fault> {
    if who.member.is_empty() {
        return Ok(());
    }
    for one in r.detail["stopped"].as_array().into_iter().flatten() {
        let (Some(rule), Some(about), Some(place)) =
            (one["rule"].as_str(), one["about"].as_str(), one["place"].as_str())
        else {
            continue;
        };
        let old = tx.get::<Stop>(&(rule.into(), about.into(), who.member.clone()))?;
        let s = Stop {
            rule: rule.into(),
            about: about.into(),
            by: who.clone(),
            times: old.map_or(0, |s| s.times) + 1,
            at: tx.now(),
            place: Scope(place.into()),
        };
        tx.put(&s)?;
        let e = RuleStopped { rule: s.rule.clone(), about: s.about.clone(), by: who.member.clone() };
        tx.emit(&s.place, &format!("rule:{rule}"), &e)?;
    }
    Ok(())
}
