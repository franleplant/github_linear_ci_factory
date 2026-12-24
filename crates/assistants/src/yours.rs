use crate::hand::HandedOut;
use crate::model::*;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, JsonSchema)]
pub struct AssistantChanged {
    pub member: String,
}
impl EventType for AssistantChanged {
    const KIND: &'static str = "assistant.changed";
    const ABOUT: &'static str = "Something changed about someone's own agent: it began or ended, handed on work, or was given a standing request.";
}
/// Tells whoever takes part in the conversation, and nobody else.
pub(crate) fn changed(tx: &mut Tx, a: &Assistant) -> Result<(), Fault> {
    let e = AssistantChanged { member: a.member.clone() };
    tx.emit(&a.place(), &format!("agent:{}", a.agent), &e)
}
/// The agent that is the actor's own, whether they are the person or that agent.
pub(crate) fn mine(v: &View) -> Result<Option<Assistant>, Fault> {
    let me = v.actor().member.clone();
    v.as_system("only ever that of whoever asks", |v| {
        Ok(match v.get::<Assistant>(&me)? {
            Some(a) => Some(a),
            None => v.by::<Assistant>("agent", &(&me,), None, 1)?.items.pop(),
        })
    })
}
pub(crate) fn needed(v: &View) -> Result<Assistant, Fault> {
    mine(v)?.ok_or_else(|| {
        Fault::conflict("You have no agent of your own yet. Begin with assistant.begin, or on screen under Agents.")
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssistantIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssistantOut {
    pub yours: Option<Assistant>,
    /// The organization lets people have one.
    pub allowed: bool,
    /// The most a new one may spend in 30 days, in dollars.
    pub dollars_a_month: f64,
    /// Everything it asked of others, the latest first, with the exact text.
    pub handed: Vec<HandedOut>,
    pub standing: Vec<Standing>,
}
operation!(Show: AssistantIn => AssistantOut, "assistant.show", "Your own agent", "The agent that works for you across Plumbline: where you talk with it, whom it asked for what in which words, what waits for you to agree, and what you told it to look out for.");
impl Query for Show {
    fn run(v: &View, _: AssistantIn) -> Result<AssistantOut, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let policy = crate::policy::policy(v)?;
        let yours = mine(v)?;
        let (mut handed, mut standing) = (Vec::new(), Vec::new());
        if let Some(a) = &yours {
            for h in v.by::<Handed>("member", &(&a.member,), None, 100)?.items {
                handed.push(crate::hand::out(v, h)?);
            }
            standing = v.list::<Standing>(&(&a.member,), None, usize::MAX)?.items;
        }
        Ok(AssistantOut { yours, allowed: policy.allowed, dollars_a_month: policy.dollars_a_month, handed, standing })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BeginAssistantIn {
    /// What to call it.
    pub name: String,
    /// The most it may spend in 30 days, in dollars. What the organization allows if left out.
    #[serde(default)]
    pub dollars_a_month: Option<f64>,
}
operation!(Begin: BeginAssistantIn => Assistant, "assistant.begin", "Get an agent of your own", "Makes an agent that works for you, and opens the direct conversation with it. It reads what the organization can read and changes nothing by itself. It hands work to other agents and workflows, and asks you before words go to a place for the first time.", NEEDS_PERSON);
impl Command for Begin {
    fn run(tx: &mut Tx, i: BeginAssistantIn) -> Result<Assistant, Fault> {
        tx.require(&Scope::org(), Level::Read)?;
        let p = crate::policy::policy(tx)?;
        if !p.allowed {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "This organization does not let people have an agent of their own. Its administrators can change that under Agents, Your own agent.",
            ));
        }
        if mine(tx)?.is_some() {
            return Err(Fault::conflict("You have an agent of your own already."));
        }
        let most = i.dollars_a_month.unwrap_or(p.dollars_a_month);
        if !(most > 0.0 && most <= p.dollars_a_month) {
            return Err(Fault::invalid(format!("It can spend up to {} dollars in 30 days here.", p.dollars_a_month)));
        }
        let create = tx.service::<Ways>()?.create;
        let (agent, conversation) = create(tx, i.name.trim(), most)?;
        let a = Assistant { member: tx.actor().member.clone(), agent, conversation, at: tx.now() };
        tx.as_system("it is theirs, and in their own conversation", |tx| tx.put(&a))?;
        changed(tx, &a)?;
        Ok(a)
    }
}

operation!(End: AssistantIn => Ended, "assistant.end", "Let your own agent go", "Ends the agent that works for you. What it has under way stops, what others do for it goes on, and the conversation stays for you to read. Nobody else can take it over.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AssistantEnded")]
pub struct Ended {
    pub agent: String,
}
impl Command for End {
    fn run(tx: &mut Tx, _: AssistantIn) -> Result<Ended, Fault> {
        let a = needed(tx)?;
        end(tx, &a)?;
        Ok(Ended { agent: a.agent })
    }
}
/// It ends with whoever it works for, and nothing of it is left for another.
pub(crate) fn end(tx: &mut Tx, a: &Assistant) -> Result<(), Fault> {
    let remove = tx.service::<Ways>()?.remove;
    tx.as_system("it is only ever the actor's own, or that of someone who left", |tx| {
        for s in tx.list::<Standing>(&(&a.member,), None, usize::MAX)?.items {
            tx.remove(&s)?;
        }
        for mut h in tx.by::<Handed>("waits", &(&a.member,), None, usize::MAX)?.items {
            h.state = HandedState::Declined;
            h.note = "The agent ended before anyone agreed.".into();
            tx.put(&h)?;
        }
        remove(tx, &a.agent)?;
        tx.remove(a)?;
        changed(tx, a)
    })
}
