use crate::model::*;
use crate::yours::{AssistantChanged, changed, needed};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Rings when it is time to look.
pub(crate) const DUE: &str = "assistants.due";
const MOST: usize = 30;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetStandingIn {
    /// To change one there is. A new one if left out.
    #[serde(default)]
    pub standing: Option<String>,
    /// What to look out for, such as "tell me when a customer reports a payment problem".
    pub text: String,
    /// How often to look. Each time costs something.
    pub every: StandingEvery,
}
operation!(SetStanding: SetStandingIn => Standing, "assistant.set_standing", "Set a standing request", "Has your own agent look out for something from now on, every hour, day or week, and write to you when there is something to say. Changes one if you name it.");
impl Command for SetStanding {
    fn run(tx: &mut Tx, i: SetStandingIn) -> Result<Standing, Fault> {
        let a = needed(tx)?;
        let text = i.text.trim().to_owned();
        if text.is_empty() || text.len() > 2_000 {
            return Err(Fault::invalid("Say in up to 2,000 characters what to look out for."));
        }
        let (by, now) = (tx.actor().author(), tx.now());
        let next = now + i.every.time();
        let s = match i.standing {
            Some(id) => {
                let old = tx.get::<Standing>(&(a.member.clone(), id))?;
                let old = old.ok_or_else(|| Fault::not_found("such standing request"))?;
                Standing { text, every: i.every, next, by, ..old }
            }
            None => {
                if tx.list::<Standing>(&(&a.member,), None, MOST)?.items.len() >= MOST {
                    return Err(Fault::conflict("There are 30 standing requests already. End one first."));
                }
                Standing {
                    id: tx.new_id(),
                    member: a.member.clone(),
                    text,
                    every: i.every,
                    at: now,
                    by,
                    next,
                    looked: None,
                    run: None,
                    told: None,
                    conversation: a.conversation.clone(),
                }
            }
        };
        tx.put(&s)?;
        ring(tx, &s)?;
        tx.emit(&a.place(), &format!("standing:{}", s.id), &AssistantChanged { member: a.member })?;
        Ok(s)
    }
}
fn ring(tx: &mut Tx, s: &Standing) -> Result<(), Fault> {
    let payload = json!({ "member": s.member, "standing": s.id, "next": s.next });
    tx.at(DUE, &s.scope(), payload, s.next).map(|_| ())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EndStandingIn {
    pub standing: String,
}
operation!(EndStanding: EndStandingIn => Standing, "assistant.end_standing", "End a standing request", "Has your own agent stop looking out for this.");
impl Command for EndStanding {
    fn run(tx: &mut Tx, i: EndStandingIn) -> Result<Standing, Fault> {
        let a = needed(tx)?;
        let s = tx.get::<Standing>(&(a.member.clone(), i.standing))?;
        let s = s.ok_or_else(|| Fault::not_found("such standing request"))?;
        tx.remove(&s)?;
        tx.emit(&a.place(), &format!("standing:{}", s.id), &AssistantChanged { member: a.member })?;
        Ok(s)
    }
}

pub(crate) fn on_due(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let text = |f: &str| payload[f].as_str().unwrap_or_default().to_owned();
    let Some(mut s) = tx.get::<Standing>(&(text("member"), text("standing")))? else { return Ok(()) };
    // It was changed meanwhile, and rings at another time.
    if payload["next"].as_u64() != Some(s.next) {
        return Ok(());
    }
    let Some(a) = tx.get::<Assistant>(&s.member)? else { return Ok(()) };
    let since = s.looked.unwrap_or(s.at);
    let ago = (tx.now() - since) / 60_000;
    let task = format!(
        "The person you work for asked you to look out for something:\n\n{}\n\nLook at what is new in the last {ago} minutes, \
         with your tools for searching and listing. If there is something that they asked to hear about, write it to \
         them once with `chat.post` in the conversation {}, in a few plain sentences that name what you found. If \
         there is nothing, write nothing there. Then finish.",
        s.text, a.conversation
    );
    let say = tx.service::<Ways>()?.say;
    let said = Said { text: task, information: vec![], from: None, quietly: true };
    // If it cannot now, such as because it is paused, it tries again next time and still looks as far back.
    if let Ok(run) = say(tx, &a, said)? {
        (s.run, s.looked) = (Some(run), Some(tx.now()));
    }
    s.next = tx.now() + s.every.time();
    tx.put(&s)?;
    ring(tx, &s)?;
    changed(tx, &a)
}
/// A run ended in which it looked.
pub(crate) fn looked(tx: &mut Tx, run: &str) -> Result<(), Fault> {
    let Some(mut s) = tx.by::<Standing>("run", &(run,), None, 1)?.items.pop() else { return Ok(()) };
    let Some(a) = tx.get::<Assistant>(&s.member)? else { return Ok(()) };
    let told = tx.service::<Ways>()?.told;
    if told(tx, &a, run)? {
        s.told = Some(tx.now());
        tx.put(&s)?;
        changed(tx, &a)?;
    }
    Ok(())
}
