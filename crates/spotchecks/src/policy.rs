use crate::model::*;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

event!(PolicyChanged "spot_check.policy_changed" "Someone changed how much of the work that no person looked at is picked for one.");

pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "spot_checks", ops: &[SetPolicy::NAME], about, set, now, copy: Some(copy), also: None };
fn read(input: &Value) -> Result<SetSpotChecksIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This does not say how much to pick: {e}.")))
}
fn rule_id(place: &Scope) -> String {
    format!("spot_checks:{}", place.0)
}
fn about(_: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    sensible(i.shares)?;
    Ok(rulebook::About { rule: Some(rule_id(&i.place)), reads: reads(i.shares), place: i.place })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Ok(rule_id(&SetPolicy::run(tx, read(&input)?)?.place))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let p = v.get::<Policy>(&r.place.0)?;
    Ok(reads(p.map(|p| p.shares).unwrap_or_default()))
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let own = v.get::<Policy>(&r.place.0)?.filter(|p| p.place != Scope::org());
    let place = Scope::repo(to);
    Ok(own.map(|p| serde_json::json!(SetSpotChecksIn { place, shares: p.shares, reason: String::new() })))
}
fn reads(s: Shares) -> rulebook::Reads {
    let says = if s.high == 0 {
        vec!["Work that no person looked at is not checked afterwards.".into()]
    } else {
        vec![format!(
            "Of the work that no person looked at, a person looks afterwards at {} percent if its risk is low, {} percent if it is medium and {} percent if it is high.",
            s.low, s.medium, s.high
        )]
    };
    rulebook::Reads { title: "Spot checks".into(), says, address: "/agents/checks".into() }
}
fn sensible(s: Shares) -> Result<(), Fault> {
    if rules::spot::Shares::from(s).is_sensible() {
        return Ok(());
    }
    Err(Fault::invalid(
        "Give three shares from 0 to 100 percent. Riskier work cannot be picked less often than safer work.",
    ))
}
/// The policy for a place: its own, or that of the organization.
pub(crate) fn shares(v: &View, place: &Scope) -> Result<Shares, Fault> {
    let own = v.get::<Policy>(&place.0)?;
    let p = if own.is_some() { own } else { v.get::<Policy>(&Scope::org().0)? };
    Ok(p.map(|p| p.shares).unwrap_or_default())
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SpotPoliciesIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SpotPolicies {
    /// A place without one goes by that of the organization. Without that, nothing is picked.
    pub items: Vec<Policy>,
}
operation!(Policies: SpotPoliciesIn => SpotPolicies, "spotchecks.policies", "How much is checked", "The share of the work that no person looked at which is picked for a person to look at afterwards, by place and risk.");
impl Query for Policies {
    fn run(v: &View, _: SpotPoliciesIn) -> Result<SpotPolicies, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        Ok(SpotPolicies { items: v.list::<Policy>(&(), None, usize::MAX)?.items })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetSpotChecksIn {
    /// `org`, a team such as `team:shop`, or a repository such as `repo:k3f9`.
    pub place: Scope,
    pub shares: Shares,
    pub reason: String,
}
operation!(SetPolicy: SetSpotChecksIn => Policy, "spotchecks.set_policy", "Set how much is checked", "Has a share of the work that no person looked at picked at random, for a person to look at afterwards. Riskier work is picked at least as often. Give 0 to stop. Only a person can set it. Anyone else can propose it with `rules.propose`.", NEEDS_PERSON);
impl Command for SetPolicy {
    fn run(tx: &mut Tx, i: SetSpotChecksIn) -> Result<Policy, Fault> {
        tx.require(&i.place, Level::Manage)?;
        sensible(i.shares)?;
        let version = tx.get::<Policy>(&i.place.0)?.map_or(1, |p| p.version + 1);
        let id = rule_id(&i.place);
        let saving =
            rulebook::Saving { id: id.clone(), place: i.place.clone(), version, reason: &i.reason, removed: false };
        rulebook::saved(tx, saving)?;
        let (set_by, set_at) = (tx.actor().author(), tx.now());
        let p = Policy { place: i.place, shares: i.shares, version, set_by, set_at };
        tx.put(&p)?;
        tx.emit(&p.place, &id, &PolicyChanged { subject: id.clone() })?;
        Ok(p)
    }
}
