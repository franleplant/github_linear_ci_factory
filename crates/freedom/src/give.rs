use crate::model::*;
use crate::stand::{FreedomGiven, lose, stand, standing};
use kernel::*;
use rules::freedom as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct FreedomChange {
    pub agent: String,
    /// The policy, as `freedom.show` names it.
    pub policy: String,
    /// Where it holds, such as `repo:ID`.
    pub place: Scope,
    /// For whoever wonders later.
    pub why: String,
}
/// The policy, if the actor may decide for whom it holds.
fn found(tx: &mut Tx, i: &FreedomChange) -> Result<Terms, Fault> {
    tx.require(&i.place, Level::Manage)?;
    let why = i.why.trim();
    if why.is_empty() || why.len() > 1_000 {
        return Err(Fault::invalid("Say in up to 1,000 characters why, for whoever wonders later."));
    }
    let policies = tx.service::<Ways>()?.policies;
    let all = tx.as_system("they manage the place whose policies these are", |tx| policies(tx, &i.place, &i.agent))?;
    all.into_iter().find(|t| t.policy == i.policy).ok_or_else(|| Fault::not_found("policy here that is for this agent"))
}

operation!(Give: FreedomChange => Standing, "freedom.give", "Let it work alone again", "Lets a policy hold for an agent again, after its results took it out or its model, instructions or tools changed. Counting starts anew. The policy itself stays as it is. Only a person who manages the place can do this.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Give {
    fn run(tx: &mut Tx, i: FreedomChange) -> Result<Standing, Fault> {
        let t = found(tx, &i)?;
        let now = tx.as_system("how the agent stands with a policy they manage", |tx| stand(tx, &t, &i.agent))?;
        // One that goes on meanwhile is put to a person as well.
        if now.stand == rule::Stand::Inside && !t.holds_meanwhile {
            return Err(Fault::conflict("This policy holds for this agent already."));
        }
        let given = Given { at: tx.now(), by: tx.actor().author(), why: i.why.trim().into() };
        let s = Standing {
            policy: t.policy,
            agent: i.agent,
            place: t.place,
            lost: None,
            given: Some(given),
            changed: None,
        };
        tx.put(&s)?;
        let e = FreedomGiven { agent: s.agent.clone(), policy: s.policy.clone() };
        tx.emit(&s.place, &::access::model::subject(&s.agent), &e)?;
        Ok(s)
    }
}

operation!(Take: FreedomChange => Standing, "freedom.take", "Have it work with a person", "Takes an agent out of a policy that lets its work go on without a person. The policy goes on for the others. Only a person can put the agent back.");
impl Command for Take {
    fn run(tx: &mut Tx, i: FreedomChange) -> Result<Standing, Fault> {
        let t = found(tx, &i)?;
        if standing(tx, &i.agent, &t.policy)?.is_some_and(|s| s.lost.is_some()) {
            return Err(Fault::conflict("This policy does not hold for this agent already."));
        }
        let lost = Lost { at: tx.now(), by: Some(tx.actor().author()), why: i.why.trim().into(), over: vec![] };
        lose(tx, &t, &i.agent, lost)?;
        standing(tx, &i.agent, &t.policy)?.ok_or_else(|| Fault::not_found("standing"))
    }
}
