//! An agent asks people to decide something (FAC-8). The question is a decision like any other, asked
//! by the agent as itself. The agent waits for the answer, or goes on with other work and hears it.

use crate::act;
use crate::own::Awaited;
use crate::talk::Use;
use crate::work::{self, Heard, Session, Wish};
use kernel::*;
use serde::Deserialize;
use serde_json::{Value, json};
use workflows::expr;
use workflows::model::{Run, run_subject};

/// The operation behind it, which belongs to chat.
pub(crate) const ASK: &str = "decisions.ask";
pub(crate) const TOOL: &str = "ask";
pub(crate) const SILENCE: &str = "Nobody answered its question in time, so it stopped as it had said.";

const SETTLED: &str = "Nobody had to be asked, because a person settled questions like this in advance. Do no more than you said. The answer is:";

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Silence {
    #[default]
    Wait,
    Stop,
    Recommended,
}
#[derive(Deserialize)]
struct Question {
    question: String,
    options: Vec<Value>,
    #[serde(default)]
    recommended: Option<usize>,
    #[serde(default)]
    looked_up: Vec<String>,
    #[serde(default)]
    ask: Vec<String>,
    #[serde(default)]
    hours: Option<f64>,
    #[serde(default)]
    on_silence: Silence,
}

/// Any agent may ask in the discussion of its own run, whatever else it was given. If it says what an
/// option would do, that is tried with what it was given, so its limits stay and only this is added.
pub(crate) fn may_ask(v: &View, s: &Session, what: &Use, actor: &mut Actor) -> Result<(), Fault> {
    let says = what.input["options"].as_array().is_some_and(|all| all.iter().any(|o| !o["does"].is_null()));
    if !says {
        (actor.caps, actor.when_untrusted) = (Vec::new(), None);
        return Ok(());
    }
    let run = v.get::<Run>(&s.run)?.ok_or_else(|| Fault::Broken("agents: no run".into()))?;
    for c in &mut actor.caps {
        let level = c.at(&run.place).max(Level::Write);
        c.places.insert(run.place.clone(), level);
        c.operations.iter_mut().for_each(|o| {
            o.insert(ASK.into());
        });
    }
    actor.when_untrusted.iter_mut().for_each(|o| {
        o.insert(ASK.into());
    });
    Ok(())
}
/// What the operation takes. The agent asks in the discussion of its own run, where nothing it was not
/// given can be told, so asking is not an ability that a workflow has to list.
pub(crate) fn question(v: &View, s: &Session, what: &Use) -> Result<Result<Value, String>, Fault> {
    let q: Question = match serde_json::from_value(what.input.clone()) {
        Ok(q) => q,
        Err(e) => return Ok(Err(format!("This is not a question with options: {e}."))),
    };
    let run = v.get::<Run>(&s.run)?.ok_or_else(|| Fault::Broken("agents: no run".into()))?;
    let on_silence = match (q.on_silence, q.recommended) {
        (Silence::Wait, _) => json!("wait"),
        (Silence::Stop, _) => json!("stop"),
        (Silence::Recommended, Some(r)) => json!({ "take": r }),
        (Silence::Recommended, None) => return Ok(Err("Say which option you recommend.".into())),
    };
    if q.hours.is_none() && !matches!(q.on_silence, Silence::Wait) {
        return Ok(Err("Say after how many hours without an answer that happens.".into()));
    }
    // An option that approves something is for a person themselves, and never for another agent.
    let approves = q.options.iter().any(|o| o["approves"] == true);
    let (mut ask, mut or_else) = (q.ask, Vec::new());
    if ask.is_empty() {
        ask = whoever(v, s, &run)?;
        // What a ticket means is best known to whoever wrote it. What needs an approval, or would be done with an
        // answer, stays with those who asked for the work.
        let means = !approves && q.options.iter().all(|o| o["does"].is_null());
        let wrote = v.service::<Wrote>().ok().filter(|_| means);
        if let Some(w) = wrote.map(|w| (w.0)(v, &run)).transpose()?.flatten()
            && !ask.contains(&w)
        {
            or_else = std::mem::replace(&mut ask, vec![w]);
        }
    }
    // It also shows at what the work is about, if that is an object.
    let subject = run.cause.event["subject"].as_str().unwrap_or_default();
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let is_object = subject.split_once(':').is_some_and(|(kind, id)| {
        !kind.is_empty() && !id.is_empty() && kind.chars().all(plain) && id.chars().all(plain)
    });
    let about: Vec<&str> = if is_object && subject != run_subject(&s.run) { vec![subject] } else { Vec::new() };
    let deadline = q.hours.map(|h| v.now() + (h.clamp(0.0, 8760.0) * 3_600_000.0) as u64);
    Ok(Ok(json!({
        "conversation": run_subject(&s.run), "question": q.question, "options": q.options,
        "recommended": q.recommended, "looked_up": q.looked_up, "ask": ask, "or_else": or_else, "needs_person": approves, "deadline": deadline,
        "on_silence": on_silence, "about": about,
    })))
}
/// Filled in by `crates/app`: who wrote what a run was begun for, if that is a person who may still change it.
pub struct Wrote(pub fn(&View, &Run) -> Result<Option<String>, Fault>);

/// With nobody named: the person who asked for the work, or else the people who answer for the agent.
fn whoever(v: &View, s: &Session, run: &Run) -> Result<Vec<String>, Fault> {
    if let Some(p) = &run.asked_by
        && v.get::<Member>(p)?.is_some_and(|m| m.active && m.kind == MemberKind::Person)
    {
        return Ok(vec![p.clone()]);
    }
    Ok(match v.get::<Member>(&s.agent)?.and_then(|m| m.sponsor) {
        Some(Subject::Member(m)) => vec![m],
        Some(Subject::Team(t)) => v.everyone_in(&t)?.into_iter().collect(),
        None => Vec::new(),
    })
}

/// The question was asked. In the same commit, the agent waits for the answer or goes on.
pub(crate) fn asked(tx: &mut Tx, w: &Wish, decision: &Value) -> Result<(), Fault> {
    let Some((s, what)) = work::undone(tx, w)? else { return Ok(()) };
    if decision["state"] == "answered" {
        let chosen = decision["chosen"].as_u64().and_then(|c| usize::try_from(c).ok()).unwrap_or_default();
        let option = decision["options"][chosen]["label"].as_str().unwrap_or_default();
        return work::did(tx, w, &format!("{SETTLED} {option}."), false);
    }
    let id = format!("decision:{}", decision["id"].as_str().unwrap_or_default());
    tx.put(&Awaited { id: id.clone(), session: s.key(), aside: 0 })?;
    if what.input["wait"] == false {
        return work::did(tx, w, "Asked. You will hear the answer. Go on with what does not depend on it.", false);
    }
    work::waits(tx, w, id)
}

/// If the refusal says that people were asked to approve it, the agent waits for their answer.
pub(crate) fn waits_for_approval(tx: &mut Tx, w: &Wish, r: &Refusal) -> Result<bool, Fault> {
    let tells = r.detail["leaks"] == true;
    if r.detail["asks"].is_null() && !tells {
        return Ok(false);
    }
    let Some((s, what)) = work::undone(tx, w)? else { return Ok(false) };
    let Some(who) = work::actor(tx, &s)? else { return Ok(false) };
    let approval = if !tells {
        approvals::redo_of(tx, r, &who.author())?
    } else if what.input["ask"] == true {
        let (op, input) = act::wanted(&what);
        approvals::ask_to_tell(tx, &who, &op, &input, r)?
    } else {
        None
    };
    let Some(approval) = approval else { return Ok(false) };
    let id = format!("approval:{approval}");
    tx.put(&Awaited { id: id.clone(), session: s.key(), aside: 0 })?;
    work::waits(tx, w, id)?;
    Ok(true)
}
/// People answered such a request, or it lapsed. The agent does what it wanted then, which is checked
/// again, or hears why not.
pub fn approval_ended(tx: &mut Tx, approval: &str) -> Result<(), Fault> {
    let id = format!("approval:{approval}");
    let Some(w) = tx.get::<Awaited>(&id)? else { return Ok(()) };
    let Some(a) = tx.get::<approvals::Approval>(&approval.to_owned())? else { return Ok(()) };
    if a.state == approvals::State::Waiting {
        return Ok(());
    }
    tx.remove(&w)?;
    let said = a.answer.map(|x| x.comment).filter(|c| !c.is_empty());
    let said = said.map_or(String::new(), |c| format!(" They said: {}", expr::cut(&c, 2000)));
    let text = match a.state {
        approvals::State::Approved => return work::again(tx, &w.session, &id),
        approvals::State::Refused => format!(
            "A person refused this, so nothing was changed.{said} Do not try the same again. Find another way, or say what is left undone."
        ),
        _ => {
            "Nobody approved this in time, so nothing was changed. Go on without it, or say what is left undone.".into()
        }
    };
    work::heard(tx, &w.session, Heard { id, text, failed: true, aside: 0, spent: 0, stop: false })
}

/// How a question ended.
pub enum Ended<'a> {
    /// Someone chose this option, and perhaps said why. Also what was to be done without an answer.
    Chosen {
        option: &'a str,
        comment: &'a str,
        in_time: bool,
    },
    /// Nobody answered in time. `stop` says that the agent wanted to stop then.
    Silence {
        stop: bool,
    },
    Withdrawn,
}
/// Tells the agent that asked, if one did.
pub fn answered(tx: &mut Tx, decision: &str, how: &Ended) -> Result<(), Fault> {
    let id = format!("decision:{decision}");
    let Some(w) = tx.get::<Awaited>(&id)? else { return Ok(()) };
    tx.remove(&w)?;
    let text = match how {
        Ended::Chosen { option, comment: "", in_time: true } => {
            format!("The answer to your question is: {option}.")
        }
        Ended::Chosen { option, comment, in_time: true } => {
            format!("The answer to your question is: {option}. They added: {}", expr::cut(comment, 2000))
        }
        Ended::Chosen { option, .. } => {
            format!("Nobody answered in time, so this was taken as you had said: {option}.")
        }
        Ended::Silence { .. } => "Nobody answered your question in time. That approves nothing. Go on without what \
             needed the answer, ask again, or finish and say what is left."
            .to_owned(),
        Ended::Withdrawn => "Your question was withdrawn, so nobody will answer it.".to_owned(),
    };
    let failed = !matches!(how, Ended::Chosen { .. });
    work::heard(
        tx,
        &w.session,
        Heard { id, text, failed, aside: 0, spent: 0, stop: matches!(how, Ended::Silence { stop: true }) },
    )
}
/// Tells an agent that still works in this run that someone decided differently.
pub fn changed(
    tx: &mut Tx,
    run: &str,
    decision: &str,
    question: &str,
    option: &str,
    comment: &str,
) -> Result<(), Fault> {
    let added = if comment.is_empty() { String::new() } else { format!(" They added: {}", expr::cut(comment, 2000)) };
    let text = format!(
        "The answer to your question \"{}\" was changed. It is now: {option}.{added}",
        expr::cut(question, 500)
    );
    for s in tx.list::<Session>(&(run,), None, usize::MAX)?.items {
        let id = format!("decision:{decision}");
        work::heard(tx, &s.key(), Heard { id, text: text.clone(), failed: false, aside: 0, spent: 0, stop: false })?;
    }
    Ok(())
}
/// Whether the agent that asked this is done, so that the answer would change nothing.
pub fn is_over(v: &View, decision: &str) -> Result<bool, Fault> {
    let Some(w) = v.get::<Awaited>(&format!("decision:{decision}"))? else { return Ok(false) };
    Ok(v.get::<Session>(&w.session)?.is_none_or(|s| s.phase == work::Phase::Ended))
}
