use crate::model::*;
use kernel::log::sha256_hex;
use kernel::op::RefusalCode;
use kernel::*;
use rules::approval::{self as rule, Asked, Decider, Next};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;

/// How long people have to answer, in milliseconds.
pub const WAITS: u64 = 7 * 24 * 3_600_000;
/// How long an approval counts after it was given.
const COUNTS: u64 = 24 * 3_600_000;
/// The most that is listed of what would happen.
const MOST: usize = 200;

/// A person who does something on screen decides it then and there.
fn by_hand(tx: &Tx, who: &Actor) -> Result<bool, Fault> {
    let person = || Ok::<_, Fault>(tx.get::<Member>(&who.member)?.is_some_and(|m| m.kind == MemberKind::Person));
    Ok(who.run.is_none() && who.client.is_none() && (who.in_person || who.route == "web") && person()?)
}
/// The operation with its input, whatever the order of its fields.
fn action(operation: &str, input: &Value) -> Result<String, Fault> {
    Ok(sha256_hex(&serde_json::to_vec(&(operation, in_order(input)))?))
}
fn in_order(v: &Value) -> Value {
    match v {
        Value::Object(o) => {
            let mut all: Vec<_> = o.iter().collect();
            all.sort_by_key(|(k, _)| *k);
            Value::Object(all.into_iter().map(|(k, v)| (k.clone(), in_order(v))).collect::<Map<_, _>>())
        }
        Value::Array(a) => a.iter().map(in_order).collect(),
        other => other.clone(),
    }
}
/// The input without what may be a secret, by the name of the field.
fn shown(v: &Value) -> Value {
    const HIDDEN: [&str; 6] = ["secret", "password", "token", "key", "value", "credential"];
    match v {
        Value::Object(o) => {
            let one = |(k, v): (&String, &Value)| {
                let hide = v.is_string() && HIDDEN.iter().any(|h| k.to_lowercase().contains(h));
                (k.clone(), if hide { json!("•••") } else { shown(v) })
            };
            Value::Object(o.iter().map(one).collect())
        }
        Value::Array(a) => a.iter().map(shown).collect(),
        other => other.clone(),
    }
}
/// What the command that is being carried out did to what was there before it.
fn would(tx: &Tx) -> Result<Vec<Would>, Fault> {
    let mut all = BTreeSet::new();
    for e in tx.happened() {
        let version = tx.version_before(&e.subject)?;
        let to = (version > 0).then(|| e.subject.clone());
        all.insert(Would { event: e.kind.clone(), to, version });
    }
    Ok(all.into_iter().collect())
}
/// The latest request of this member for the action.
fn latest(v: &View, member: &str, action: &str) -> Result<Vec<Approval>, Fault> {
    Ok(v.by::<Approval>("action", &(member, action), None, 20)?.items)
}

/// Lets a command through, or calls it off until a person has approved it.
pub(crate) fn check(tx: &mut Tx, operation: &'static str, input: &Value) -> Result<(), Fault> {
    let who = tx.actor().clone();
    if by_hand(tx, &who)? {
        return Ok(());
    }
    let mut places: BTreeSet<Scope> = tx.happened().iter().map(|e| e.scope.clone()).collect();
    let place = places.iter().find(|p| **p != Scope::org()).cloned().unwrap_or_else(Scope::org);
    places.insert(Scope::org());
    let mut rules = Vec::new();
    for p in &places {
        if tx.get::<Policy>(&p.0)?.is_some_and(|x| names(&x.operations, operation, tx.happened())) {
            rules.push(Policy::rule(p));
        }
    }
    rules.extend(crate::agent::rules_for(tx, &who, operation, tx.happened())?);
    if rules.is_empty() {
        return Ok(());
    }
    let (action, would, now) = (action(operation, input)?, would(tx)?, tx.now());
    // What was asked for other work, or for things as they were, does not count.
    let mine = |a: &Approval| Asked {
        state: a.state.into(),
        same_asker: a.by.member == who.member && a.by.run == who.run,
        same_action: a.action == action,
        unchanged: a.would == would && a.rules == rules,
        until: a.answer.as_ref().map_or(0, |x| x.at + COUNTS),
    };
    let before = latest(tx, &who.member, &action)?;
    let found = before.into_iter().find(|a| !a.tells && a.by.run == who.run && a.state != State::Lapsed);
    match (rule::next(true, found.as_ref().map(mine), now), found) {
        (Next::Go, Some(mut a)) => {
            a.state = State::Used;
            tx.put(&a)?;
            tx.emit(&a.place, &a.subject(), &ApprovalUsed { approval: a.id.clone() })
        }
        (Next::Wait, Some(a)) => Err(Fault::conflict(
            "A person has been asked to approve this and has not answered yet. Go on with something else, and try exactly the same again later.",
        )
        .with(json!({ "approval": a.id }))),
        (Next::Refused, Some(a)) => {
            let why = a.answer.map(|x| x.comment).filter(|c| !c.is_empty());
            let why = why.map_or(String::new(), |c| format!(" They said: {c}"));
            Err(Fault::refuse(
                RefusalCode::Forbidden,
                format!("A person refused exactly this.{why} Do not try it again. Find another way, or say what is left undone."),
            )
            .with(json!({ "approval": a.id })))
        }
        _ => {
            if would.len() > MOST {
                return Err(Fault::invalid("This does too much at once for a person to approve. Do it in smaller parts."));
            }
            let title = tx.registry().ops.get(operation).map_or(operation, |o| o.title);
            let asked = Approval {
                id: String::new(),
                place: place.clone(),
                rules: rules.clone(),
                operation: operation.into(),
                input: shown(input),
                action,
                would,
                by: who.author(),
                at: now,
                state: State::Waiting,
                decision: None,
                tells: false,
                answer: None,
            };
            let e = Fault::conflict(format!(
                "\"{title}\" needs a person's approval here. Nothing was changed. People who can give it are asked now. Once they approved it, do exactly the same again."
            ))
            .with(json!({ "asks": asked }));
            let about = asked.would.iter().find_map(|w| w.to.clone()).unwrap_or_else(|| place.0.clone());
            Err(rulebook::because(tx, e, &rules, &about, &place)?)
        }
    }
}

pub(crate) fn is_asking(r: &Refusal) -> bool {
    r.detail["asks"].is_object()
}
/// Keeps the request, after the command was called off.
pub(crate) fn keep(tx: &mut Tx, _: &Author, r: &Refusal) -> Result<(), Fault> {
    let mut a: Approval = serde_json::from_value(r.detail["asks"].clone())?;
    for old in latest(tx, &a.by.member, &a.action)? {
        if old.by.run == a.by.run && !old.tells {
            // Asked twice at the same moment.
            if old.state == State::Waiting && old.would == a.would && old.rules == a.rules {
                return Ok(());
            }
            lapse(tx, &old.id)?;
        }
    }
    (a.id, a.at) = (tx.new_id(), tx.now());
    tx.put(&a)?;
    let e = ApprovalAsked { approval: a.id.clone(), operation: a.operation.clone(), run: a.by.run.clone() };
    tx.emit(&a.place, &a.subject(), &e)
}

/// People were asked with this decision.
pub fn asked_with(tx: &mut Tx, id: &str, decision: &str) -> Result<(), Fault> {
    let Some(mut a) = tx.get::<Approval>(&id.to_owned())? else { return Ok(()) };
    a.decision = Some(decision.into());
    tx.put(&a)
}
/// Whether this person can approve it: they manage each place whose rule asks for it, and they answer for each
/// agent whose own rule does, or manage the organization. What is about telling others needs only reading.
pub fn may_answer(v: &View, a: &Approval, member: &str) -> Result<bool, Fault> {
    let who = Actor::member(member, "web");
    let level = |place: &str| v.level_for(&who, &Scope(place.into()));
    let mut needs = Level::Read;
    for r in &a.rules {
        let (kind, id) = r.split_once(':').unwrap_or(("", "org"));
        let may = if kind == crate::agent::RULE {
            level("org")? >= Level::Manage || crate::agent::answer_for(v, id)?.iter().any(|m| m == member)
        } else {
            needs = Level::Manage;
            level(id)? >= Level::Manage
        };
        if !may {
            return Ok(false);
        }
    }
    Ok(level(&a.place.0)? >= needs)
}
/// A person answered, themselves. An answer from someone who may not give it counts as none.
pub fn answered(tx: &mut Tx, id: &str, approve: bool, by: &str, comment: &str) -> Result<(), Fault> {
    let Some(mut a) = tx.get::<Approval>(&id.to_owned())? else { return Ok(()) };
    let manages = may_answer(tx, &a, by)?;
    let is_person = tx.get::<Member>(&by.to_owned())?.is_some_and(|m| m.active && m.kind == MemberKind::Person);
    // Chat takes an answer to such a question only from a person who confirmed it themselves.
    let state = match rule::decide(a.state.into(), approve, Decider { is_person, in_person: true, manages }) {
        Some(rule::State::Approved) => State::Approved,
        Some(_) => State::Refused,
        None if a.state == State::Waiting => State::Lapsed,
        None => return Ok(()),
    };
    a.answer = Some(Answered { by: by.into(), at: tx.now(), comment: comment.into() });
    a.state = state;
    tx.put(&a)?;
    tx.emit(&a.place, &a.subject(), &ApprovalAnswered { approval: a.id.clone(), state })
}
/// Asks a person to let a run tell exactly this where others can read it, after it was refused
/// because of what the run read (FAC-27). None if that is no way out: the request would show what
/// the run read to people who cannot read all of it, or someone refused the same already.
pub fn ask_to_tell(
    tx: &mut Tx,
    who: &Actor,
    operation: &str,
    input: &Value,
    r: &Refusal,
) -> Result<Option<String>, Fault> {
    let (Some(run), Some(from)) = (&who.run, r.detail["from"].as_str()) else { return Ok(None) };
    let from = Scope(from.into());
    let kept = shown(input);
    // Nobody can approve what they are not shown.
    if r.detail["leaks"] != true || kept != *input || !tx.all_readers_can_read(&from, &tx.read_by_run(run)?)? {
        return Ok(None);
    }
    let action = action(operation, input)?;
    for old in latest(tx, &who.member, &action)?.into_iter().filter(|a| a.tells && a.by.run == who.run) {
        match old.state {
            State::Waiting => return Ok(Some(old.id)),
            State::Refused => return Ok(None),
            _ => {}
        }
    }
    let a = Approval {
        id: tx.new_id(),
        place: from,
        rules: vec![],
        operation: operation.into(),
        input: kept,
        action,
        would: vec![],
        by: who.author(),
        at: tx.now(),
        state: State::Waiting,
        decision: None,
        tells: true,
        answer: None,
    };
    tx.put(&a)?;
    let e = ApprovalAsked { approval: a.id.clone(), operation: a.operation.clone(), run: a.by.run.clone() };
    tx.emit(&a.place, &a.subject(), &e)?;
    Ok(Some(a.id))
}
/// The approval with which this run may tell exactly this, and the person who gave it.
pub fn may_tell(v: &View, who: &Actor, operation: &str, input: &Value) -> Result<Option<(String, String)>, Fault> {
    let counts = |a: &Approval| {
        let in_time = a.answer.as_ref().is_some_and(|x| v.now() < x.at + COUNTS);
        a.tells && a.state == State::Approved && a.by.run == who.run && in_time
    };
    let found = latest(v, &who.member, &action(operation, input)?)?.into_iter().find(counts);
    Ok(found.and_then(|a| Some((a.id, a.answer?.by))))
}
/// It is told in this commit, and the approval does not count again.
pub fn told(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let found = tx.get::<Approval>(&id.to_owned())?.filter(|a| a.state == State::Approved);
    let mut a = found.ok_or_else(|| Fault::conflict("The approval for this does not count any more."))?;
    a.state = State::Used;
    tx.put(&a)?;
    tx.emit(&a.place, &a.subject(), &ApprovalUsed { approval: a.id.clone() })
}
/// Nobody will answer it any more, or an approval will not be used.
pub fn lapse(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let Some(mut a) = tx.get::<Approval>(&id.to_owned())? else { return Ok(()) };
    if !matches!(a.state, State::Waiting | State::Approved) {
        return Ok(());
    }
    a.state = State::Lapsed;
    tx.put(&a)?;
    tx.emit(&a.place, &a.subject(), &ApprovalAnswered { approval: a.id.clone(), state: a.state })
}
/// The request that this member waits for in this run, if a refusal says that people were asked.
pub fn redo_of(v: &View, r: &Refusal, who: &Author) -> Result<Option<String>, Fault> {
    let action = r.detail["asks"]["action"].as_str().unwrap_or_default();
    let found = latest(v, &who.member, action)?;
    Ok(found.into_iter().find(|a| !a.tells && a.by.run == who.run && a.state == State::Waiting).map(|a| a.id))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn what_may_be_a_secret_is_not_kept() {
        let input =
            json!({ "name": "npm", "value": "s3cret", "to": [{ "api_token": "t0ken", "title": "Fine" }], "keys": 3 });
        let kept = shown(&input).to_string();
        assert!(!kept.contains("s3cret") && !kept.contains("t0ken") && kept.contains("Fine") && kept.contains("npm"));
        // Yet another value is another action.
        assert_ne!(action("a.b", &input).unwrap(), action("a.b", &shown(&input)).unwrap());
    }
    #[test]
    fn the_order_of_fields_makes_no_other_action() {
        let one: Value = serde_json::from_str(r#"{"a":1,"b":{"c":2,"d":3}}"#).unwrap();
        let two: Value = serde_json::from_str(r#"{"b":{"d":3,"c":2},"a":1}"#).unwrap();
        assert_eq!(action("x.y", &one).unwrap(), action("x.y", &two).unwrap());
        assert_ne!(action("x.y", &one).unwrap(), action("x.z", &two).unwrap());
    }
}
