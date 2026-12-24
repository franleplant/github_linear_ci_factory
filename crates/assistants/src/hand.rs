use crate::model::*;
use crate::yours::{changed, mine, needed};
use kernel::op::RefusalCode;
use kernel::*;
use rules::assist::{self as rule, Pass};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// The most that is passed on at once, in bytes.
const LONGEST: usize = 10_000;
/// How much can wait for one person at a time.
const WAITING: usize = 20;

/// Rings when something may go to whoever it is for.
pub(crate) const GOES: &str = "assistants.goes";
/// Rings when work that was handed over ended.
pub(crate) const BACK: &str = "assistants.back";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HandedOut {
    #[serde(flatten)]
    pub handed: Handed,
    /// What whoever gets it is called.
    pub to_name: String,
    /// Something of yours went to this place before.
    pub known_place: bool,
}
pub(crate) fn out(v: &View, handed: Handed) -> Result<HandedOut, Fault> {
    let who = v.service::<Ways>()?.who;
    let to_name = v.as_system("only what it is called", |v| who(v, &handed.to))?.map_or_else(String::new, |w| w.1);
    let known_place = known(v, &handed.member, &handed.place)?;
    Ok(HandedOut { handed, to_name, known_place })
}
fn known(v: &View, member: &str, place: &Scope) -> Result<bool, Fault> {
    v.as_system("only whether they agreed to this place before", |v| {
        Ok(!v.by::<Handed>("known", &(member, &place.0), None, 1)?.items.is_empty())
    })
}
fn pass(v: &View, a: &Assistant, h: &Handed, agreed: bool) -> Result<Pass, Fault> {
    let who = Actor::member(&a.member, "system");
    Ok(rule::pass(rule::Passing {
        allowed: crate::policy::policy(v)?.allowed,
        could: v.level_for(&who, &h.place)? >= Level::Write,
        own_words: h.own_words,
        known: known(v, &a.member, &h.place)?,
        agreed,
    }))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct HandIn {
    /// The agent or workflow that should do it, by name or identifier.
    pub to: String,
    /// The team or repository that it is work for, such as `team:core`.
    pub place: Scope,
    /// Everything they need to know, exactly as they should read it. They see nothing else of the conversation.
    pub text: String,
}
operation!(Hand: HandIn => HandedOut, "assistant.hand", "Hand on work", "For an agent that works for one person: gives a part of what they want to another agent or a workflow. Use the person's own words where you can. The first time something goes to a place, and whenever the words are not the person's, they are shown the exact text and have to agree. You are told how it went in the conversation, so do not wait for it.");
impl Command for Hand {
    fn run(tx: &mut Tx, i: HandIn) -> Result<HandedOut, Fault> {
        let me = tx.actor().clone();
        let a = mine(tx)?.filter(|a| a.agent == me.member && me.run.is_some()).ok_or_else(|| {
            Fault::refuse(RefusalCode::Forbidden, "Only an agent that works for one person can do this, while it works. Use agents.assign to give work to an agent yourself.")
        })?;
        let text = i.text.trim().to_owned();
        if text.is_empty() || text.len() > LONGEST {
            return Err(Fault::invalid("Say in up to 10,000 characters what they should do."));
        }
        let (who, wrote) = {
            let w = tx.service::<Ways>()?;
            (w.who, w.wrote)
        };
        let person = Actor::member(&a.member, "system");
        let Some((to, name)) = who(tx, i.to.trim())? else {
            return Err(Fault::not_found("agent or workflow with this name"));
        };
        if to == format!("agent:{}", a.agent) {
            return Err(Fault::invalid("This is you. Do it yourself, or name another agent."));
        }
        let own_words = tx.as_system("only whether the person wrote exactly this", |v| wrote(v, &a, &text))?;
        let mut h = Handed {
            id: tx.new_id(),
            member: a.member.clone(),
            agent: a.agent.clone(),
            to,
            place: i.place,
            text,
            own_words,
            state: HandedState::Working,
            note: String::new(),
            run: None,
            at: tx.now(),
            answered_at: None,
            conversation: a.conversation.clone(),
        };
        match pass(tx, &a, &h, false)? {
            Pass::Refused if tx.level_for(&person, &h.place)? < Level::Read => {
                return Err(Fault::not_found("such place"));
            }
            Pass::Refused => {
                return Err(Fault::refuse(
                    RefusalCode::Forbidden,
                    "The person you work for cannot give out work there, so neither can you.",
                ));
            }
            Pass::Asks => {
                h.state = HandedState::Waits;
                if tx.by::<Handed>("waits", &(&a.member,), None, WAITING)?.items.len() >= WAITING {
                    return Err(Fault::conflict("Too much waits for this person already. Tell them so."));
                }
            }
            Pass::Goes => {
                tx.at(GOES, &h.scope(), json!({ "handed": h.id }), tx.now())?;
            }
        }
        tx.put(&h)?;
        changed(tx, &a)?;
        Ok(HandedOut { known_place: known(tx, &a.member, &h.place)?, handed: h, to_name: name })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AnswerHandedIn {
    pub handed: String,
    /// The text you were shown. It is refused if that is not what would be sent.
    pub text: String,
    /// Whether it may go there.
    pub agree: bool,
}
operation!(Answer: AnswerHandedIn => HandedOut, "assistant.answer", "Let it pass on, or not", "Lets your own agent send exactly this text to where it says, or not. From then on it can send words that you wrote yourself to that place without asking.", NEEDS_PERSON);
impl Command for Answer {
    fn run(tx: &mut Tx, i: AnswerHandedIn) -> Result<HandedOut, Fault> {
        let a = needed(tx)?;
        let found = tx.get::<Handed>(&i.handed)?.filter(|h| h.member == tx.actor().member);
        let mut h = found.ok_or_else(|| Fault::not_found("such text"))?;
        if h.state != HandedState::Waits {
            return Err(Fault::conflict("This was answered already."));
        }
        if h.text != i.text {
            return Err(Fault::conflict("This is not the text that would be sent. Read it again."));
        }
        if i.agree && pass(tx, &a, &h, true)? != Pass::Goes {
            return Err(Fault::refuse(RefusalCode::Forbidden, "You cannot give out work there any more."));
        }
        h.answered_at = Some(tx.now());
        h.state = if i.agree { HandedState::Working } else { HandedState::Declined };
        tx.put(&h)?;
        if i.agree {
            tx.at(GOES, &h.scope(), json!({ "handed": h.id }), tx.now())?;
        }
        changed(tx, &a)?;
        out(tx, h)
    }
}
/// What waits for this person to agree.
pub fn waiting(v: &View, member: &str) -> Result<Vec<HandedOut>, Fault> {
    let all = v.by::<Handed>("waits", &(member,), None, WAITING)?.items;
    all.into_iter().map(|h| out(v, h)).collect()
}

fn handed(tx: &Tx, payload: &Value) -> Result<Option<(Assistant, Handed)>, Fault> {
    let id = payload["handed"].as_str().unwrap_or_default().to_owned();
    let Some(h) = tx.get::<Handed>(&id)? else { return Ok(None) };
    let a = tx.get::<Assistant>(&h.member)?.filter(|a| a.agent == h.agent);
    Ok(a.map(|a| (a, h)))
}
/// In a commit of its own and as the system, because the agent itself can write nowhere but in the conversation.
/// All that leaves it is the text that was checked.
pub(crate) fn on_goes(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let Some((a, mut h)) = handed(tx, payload)? else { return Ok(()) };
    if h.state != HandedState::Working || h.run.is_some() {
        return Ok(());
    }
    let agreed = h.answered_at.is_some();
    let done = if pass(tx, &a, &h, agreed)? == Pass::Goes {
        let give = tx.service::<Ways>()?.give;
        give(tx, &h)?
    } else {
        Err("The person you work for cannot give out work there any more.".into())
    };
    match done {
        Ok(run) => h.run = Some(run),
        Err(why) => {
            (h.state, h.note) = (HandedState::Failed, why.clone());
            tell(tx, &a, &h, Over { done: false, text: why })?;
        }
    }
    tx.put(&h)?;
    changed(tx, &a)
}

pub(crate) fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(matches!(e.kind.as_str(), "run.finished" | "member.removed"))
}
pub(crate) fn hear(tx: &mut Tx, h: &kernel::tx::Happened) -> Result<(), Fault> {
    let e = &h.event;
    if e.kind == "member.removed" {
        // Nobody takes it over.
        let who = e.data["member"].as_str().unwrap_or_default().to_owned();
        return tx.get::<Assistant>(&who)?.map_or(Ok(()), |a| crate::yours::end(tx, &a));
    }
    let run = e.data["run"].as_str().unwrap_or_default().to_owned();
    if let Some(h) = tx.by::<Handed>("run", &(&run,), None, 1)?.items.pop() {
        tx.at(BACK, &h.scope(), json!({ "handed": h.id }), tx.now())?;
    }
    crate::standing::looked(tx, &run)
}
pub(crate) fn on_back(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let Some((a, mut h)) = handed(tx, payload)? else { return Ok(()) };
    let Some(run) = h.run.clone().filter(|_| h.state == HandedState::Working) else { return Ok(()) };
    let over = tx.service::<Ways>()?.over;
    let Some(o) = over(tx, &run)? else { return Ok(()) };
    h.state = if o.done { HandedState::Done } else { HandedState::Failed };
    if !o.done {
        h.note.clone_from(&o.text);
    }
    tx.put(&h)?;
    changed(tx, &a)?;
    tell(tx, &a, &h, o)
}
/// Has the agent say in the conversation what came of it.
fn tell(tx: &mut Tx, a: &Assistant, h: &Handed, o: Over) -> Result<(), Fault> {
    let who = tx.service::<Ways>()?.who;
    let name = who(tx, &h.to)?.map_or_else(|| h.to.clone(), |w| w.1);
    let how = if o.done { "is done with" } else { "could not do" };
    let text = format!(
        "{name} {how} what you handed on for the person you work for:\n\n{}\n\nWhat it reported is below. Tell the person \
         in a few plain sentences what came of it. If more is needed for what they asked, and you can hand it on, do \
         that. If they have to decide something, ask them.",
        h.text
    );
    let say = tx.service::<Ways>()?.say;
    let said = Said { text, information: vec![o.text], from: h.run.clone(), quietly: false };
    // Without a model or money nobody can retell it. What it says is on the page of the agent all the same.
    say(tx, a, said).map(|_| ())
}
