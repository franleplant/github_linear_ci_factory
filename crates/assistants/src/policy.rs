use crate::model::*;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, JsonSchema)]
pub struct AssistantPolicyChanged {
    pub allowed: bool,
}
impl EventType for AssistantPolicyChanged {
    const KIND: &'static str = "assistant.policy_changed";
    const ABOUT: &'static str = "Someone changed whether people may have an agent of their own, or what one may spend.";
}

const ID: &str = "assistants:org";
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "assistants", ops: &[SetPolicy::NAME], about, set, now, copy: None, also: None };
fn read(input: &Value) -> Result<SetAssistantPolicyIn, Fault> {
    let i: SetAssistantPolicyIn = serde_json::from_value(input.clone()).map_err(|e| {
        Fault::invalid(format!("This does not say whether people may have an agent of their own: {e}."))
    })?;
    check(&i)?;
    Ok(i)
}
fn check(i: &SetAssistantPolicyIn) -> Result<(), Fault> {
    if (0.0..=100_000.0).contains(&i.dollars_a_month) {
        return Ok(());
    }
    Err(Fault::invalid("Give an amount from 0 to 100,000 dollars."))
}
fn about(_: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    Ok(rulebook::About { rule: Some(ID.into()), reads: reads(i.allowed, i.dollars_a_month), place: Scope::org() })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    SetPolicy::run(tx, read(&input)?)?;
    Ok(ID.into())
}
fn now(v: &View, _: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let p = policy(v)?;
    Ok(reads(p.allowed, p.dollars_a_month))
}
fn reads(allowed: bool, dollars: f64) -> rulebook::Reads {
    let says = if allowed {
        format!("Each person may have an agent of their own, which may spend up to {dollars} dollars in 30 days.")
    } else {
        "Nobody has an agent of their own. Those there are wait.".into()
    };
    rulebook::Reads { title: "Agents of one's own".into(), says: vec![says], address: "/agents/mine".into() }
}
pub(crate) fn policy(v: &View) -> Result<AssistantPolicy, Fault> {
    let own = v.as_system("everyone may know what holds for them", |v| v.get::<AssistantPolicy>(&Scope::org().0))?;
    Ok(own.unwrap_or_default())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AssistantPolicyIn {}
operation!(Policy: AssistantPolicyIn => AssistantPolicy, "assistant.policy", "Rule for agents of one's own", "Whether people here may have an agent of their own, and the most a new one may spend.");
impl Query for Policy {
    fn run(v: &View, _: AssistantPolicyIn) -> Result<AssistantPolicy, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        policy(v)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetAssistantPolicyIn {
    pub allowed: bool,
    /// The most that a new one may spend in 30 days. Those there are keep their limit.
    pub dollars_a_month: f64,
    pub reason: String,
}
operation!(SetPolicy: SetAssistantPolicyIn => AssistantPolicy, "assistant.set_policy", "Set the rule for agents of one's own", "Lets people have an agent of their own, up to an amount a month, or not. Turned off, those there are wait until it is on again. Only a person can set it. Anyone else can propose it with `rules.propose`.", NEEDS_PERSON);
impl Command for SetPolicy {
    fn run(tx: &mut Tx, i: SetAssistantPolicyIn) -> Result<AssistantPolicy, Fault> {
        tx.require(&Scope::org(), Level::Manage)?;
        check(&i)?;
        let old = policy(tx)?;
        let version = old.version + 1;
        rulebook::saved(
            tx,
            rulebook::Saving { id: ID.into(), place: Scope::org(), version, reason: &i.reason, removed: false },
        )?;
        let p = AssistantPolicy {
            allowed: i.allowed,
            dollars_a_month: i.dollars_a_month,
            version,
            set_by: Some(tx.actor().author()),
            set_at: tx.now(),
        };
        tx.put(&p)?;
        if old.allowed != p.allowed {
            let hold = tx.service::<Ways>()?.hold;
            tx.as_system("the rule holds for everyone's, and none of them is shown", |tx| {
                for a in tx.list::<Assistant>(&(), None, usize::MAX)?.items {
                    hold(tx, &a.agent, !i.allowed)?;
                }
                Ok::<_, Fault>(())
            })?;
        }
        tx.emit(&Scope::org(), &format!("rule:{ID}"), &AssistantPolicyChanged { allowed: p.allowed })?;
        Ok(p)
    }
}
