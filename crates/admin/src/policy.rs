//! Policy that an organization sets for all its repositories and teams, and that each of them may
//! only tighten (ADM-2). What it means is decided in [`kernel::policy`] and by the areas that ask
//! there. Here is how it is read, set and proposed.

use kernel::access::names::LevelName;
use kernel::policy::{Allows, AtMost, Policy, reaches};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// An earlier version, or the current one. Every one stays.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
#[schemars(rename = "PlacePolicyVersion")]
pub struct PolicyVersion(pub Policy);
impl Record for PolicyVersion {
    const TABLE: &'static str = "place_policy_version";
    const WRITE: Level = Level::Manage;
    type Key = (String, u64);
    fn key(&self) -> Self::Key {
        (self.0.place.0.clone(), self.0.version)
    }
    fn scope(&self) -> Scope {
        self.0.place.clone()
    }
}

#[derive(Serialize, JsonSchema)]
#[schemars(rename = "PolicyChangedEvent")]
pub struct PolicyChanged {
    pub place: Scope,
    pub version: u64,
}
impl EventType for PolicyChanged {
    const KIND: &'static str = "policy.changed";
    const ABOUT: &'static str = "What an organization or one of its places allows at most was changed.";
}

pub fn register(r: Registry) -> Registry {
    r.query::<Get>().command::<Set>().event::<PolicyChanged>()
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PolicyIn {
    /// Such as `repo:site` or `team:core`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PolicyOut {
    /// What was set for this place itself, if anything.
    pub own: Option<Policy>,
    /// What the organization set, which holds here too. Left out when you ask for the organization.
    pub above: Option<Policy>,
    /// What holds here, in plain words, and where each comes from.
    pub holds: Vec<Limit>,
    /// Earlier versions of this place's own policy, newest first.
    pub before: Vec<Policy>,
    /// Whether you can change it.
    pub yours: bool,
    /// Whether people who can only read may open workbenches here, by both together.
    pub readers_open_workbenches: bool,
}
/// One thing that policy limits at a place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PolicyLimit")]
pub struct Limit {
    pub says: String,
    /// The place that set it: `org`, or the place itself.
    pub from: Scope,
}
operation!(Get: PolicyIn => PolicyOut, "policy.get", "Policy", "What is allowed at most in the organization, a repository or a team: who can see it, what agents may do, what can be reached from it, what merges without a person, and what is asked of evidence. Each limit says where it was set.");
impl Query for Get {
    fn run(v: &View, i: PolicyIn) -> Result<PolicyOut, Fault> {
        let place = there(v, i.place)?;
        v.require(&place, Level::Read)?;
        let holds = v.policy(&place)?;
        let readers_open_workbenches = holds.readers_open_workbenches();
        let mut from = holds.from;
        let own = from.iter().position(|p| p.place == place).map(|i| from.remove(i));
        let above = from.pop();
        let mut before = v.list::<PolicyVersion>(&(&place.0,), None, usize::MAX)?.items;
        before.pop();
        before.reverse();
        let limits =
            |p: &Policy| says(&p.allows).into_iter().map(|says| Limit { says, from: p.place.clone() }).collect();
        let mut holds: Vec<Limit> = above.as_ref().map(limits).unwrap_or_default();
        let ours: Vec<Limit> = own.as_ref().map(limits).unwrap_or_default();
        // The same said twice is said once, by whoever nobody here can overrule.
        let more: Vec<Limit> = ours.into_iter().filter(|o| holds.iter().all(|h| h.says != o.says)).collect();
        holds.extend(more);
        Ok(PolicyOut {
            own,
            above,
            holds,
            before: before.into_iter().map(|p| p.0).collect(),
            yours: v.level(&place)? >= Level::Manage,
            readers_open_workbenches,
        })
    }
}
fn there(v: &View, place: Option<Scope>) -> Result<Scope, Fault> {
    let place = place.unwrap_or_else(Scope::org);
    let has = place == Scope::org()
        || ((place.0.starts_with("repo:") || place.0.starts_with("team:")) && v.get::<Place>(&place.0)?.is_some());
    if has { Ok(place) } else { Err(Fault::not_found("such repository or team")) }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetPolicyIn {
    /// Such as `repo:site` or `team:core`. The whole organization, if left out.
    #[serde(default)]
    pub place: Option<Scope>,
    /// All of it. What is left out is not limited by this place.
    pub allows: Allows,
    /// Why, for whoever it stops.
    pub reason: String,
}
operation!(Set: SetPolicyIn => Policy, "policy.set", "Set policy", "Says what is allowed at most, in the whole organization or in one repository or team. It holds at once, for what is there already too. A place cannot allow more than the organization does. Rules for branches everywhere are set with `code.set_rule`. Only a person can do this. Anyone else can propose it with `rules.propose`.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Set {
    fn run(tx: &mut Tx, i: SetPolicyIn) -> Result<Policy, Fault> {
        let place = there(tx, i.place)?;
        tx.allow(Action::ChangeRules, &place)?;
        let allows = sensible(i.allows, &place)?;
        let p = Policy {
            version: tx.get::<Policy>(&place.0)?.map_or(1, |p| p.version + 1),
            allows,
            set_by: tx.actor().author(),
            set_at: tx.now(),
            place,
        };
        let id = rule_id(&p.place);
        let saving = rulebook::Saving {
            id: id.clone(),
            place: p.place.clone(),
            version: p.version,
            reason: &i.reason,
            removed: false,
        };
        rulebook::saved(tx, saving)?;
        tx.put(&PolicyVersion(p.clone()))?;
        tx.put(&p)?;
        tx.emit(&p.place, &id, &PolicyChanged { place: p.place.clone(), version: p.version })?;
        Ok(p)
    }
}

fn sensible(mut a: Allows, place: &Scope) -> Result<Allows, Fault> {
    if a.agents.added_by_managers && *place != Scope::org() {
        return Err(Fault::invalid("Agents belong to the whole organization, so who can add them is set there."));
    }
    if a.evidence.keep_days == Some(0) {
        return Err(Fault::invalid("Ask for evidence to be kept for at least one day, or leave it out."));
    }
    if let Some(all) = &mut a.reach {
        for r in all.iter_mut() {
            *r = r.trim().to_ascii_lowercase();
            let bare = r.strip_prefix("*.").unwrap_or(r);
            let fits = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
            if !bare.contains('.') || bare.len() > 253 || !bare.chars().all(fits) || bare.split('.').any(str::is_empty)
            {
                return Err(Fault::invalid(format!(
                    "{r} is not an address such as registry.npmjs.org or *.npmjs.org."
                )));
            }
        }
        all.sort();
        all.dedup();
        if all.len() > 500 {
            return Err(Fault::invalid("Name at most 500 addresses. One such as *.example.com covers many."));
        }
        // What a wider one covers says nothing more.
        let whole = all.clone();
        all.retain(|r| {
            let bare = r.strip_prefix("*.").unwrap_or(r);
            !whole.iter().any(|o| o != r && o.starts_with("*.") && reaches(o, bare))
        });
    }
    Ok(a)
}

/// What a policy limits, one thing in each sentence.
pub fn says(a: &Allows) -> Vec<String> {
    let mut all: Vec<String> = Vec::new();
    if !a.public {
        all.push("Nothing is public.".into());
    }
    match a.agents.level.into() {
        LevelName::Manage => {}
        LevelName::Write => all.push("Agents can change things, and manage nothing.".into()),
        LevelName::Read => all.push("Agents can only read.".into()),
        LevelName::None => all.push("Agents have no access.".into()),
    }
    if a.agents.added_by_managers {
        all.push("Only people who manage the organization add agents.".into());
    }
    match a.reach.as_deref() {
        None => {}
        Some([]) => all.push("Workflows and agents reach nothing outside.".into()),
        Some(r) => all.push(format!("Workflows and agents reach only {}.", r.join(", "))),
    }
    let u = &a.unattended;
    if !u.allowed {
        all.push("Nothing merges without a person.".into());
    } else {
        if let Some(n) = u.files {
            all.push(format!("Without a person, only changes of up to {n} files merge."));
        }
        if let Some(n) = u.lines {
            all.push(format!("Without a person, only changes of up to {n} lines merge."));
        }
        match u.risk {
            AtMost::Low => all.push("Without a person, only documentation and tests merge.".into()),
            AtMost::Medium => all.push("Without a person, no critical code and no workflow merges.".into()),
            AtMost::High => {}
        }
    }
    let e = &a.evidence;
    if e.first_try {
        all.push("A pass after a retry does not count as evidence.".into());
    }
    if e.matches_accepted {
        all.push("Someone accepts that evidence shows what a change claims, before it counts.".into());
    }
    if e.warnings_accepted {
        all.push("Someone who did not make the change accepts each weakened check.".into());
    }
    if let Some(n) = e.keep_days {
        all.push(format!("Evidence is kept for {n} days at least."));
    }
    match a.readers_open_workbenches {
        None => {}
        Some(true) => all.push("People who can only read the code may open workbenches.".into()),
        Some(false) => all.push("Only people who can change the code open workbenches.".into()),
    }
    all
}

fn rule_id(place: &Scope) -> String {
    format!("policy:{}", place.0)
}
/// Policy, for proposing a change and for the page that lists all rules.
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "policy", ops: &[Set::NAME], about, set, now, copy: Some(copy), also: None };

fn read(input: &Value) -> Result<SetPolicyIn, Fault> {
    serde_json::from_value(input.clone()).map_err(|e| Fault::invalid(format!("This is not a policy: {e}.")))
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    let place = there(v, i.place)?;
    let reads = reads(v, &place, &sensible(i.allows, &place)?)?;
    Ok(rulebook::About { rule: Some(rule_id(&place)), place, reads })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Ok(rule_id(&Set::run(tx, read(&input)?)?.place))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let own = v.get::<Policy>(&r.place.0)?;
    own.map_or_else(|| Ok(rulebook::Reads::default()), |p| reads(v, &p.place, &p.allows))
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let own = v.get::<Policy>(&r.place.0)?.filter(|p| p.place != Scope::org());
    let place = Some(Scope::repo(to));
    Ok(own.map(|p| serde_json::json!(SetPolicyIn { place, allows: p.allows, reason: String::new() })))
}
fn reads(v: &View, place: &Scope, a: &Allows) -> Result<rulebook::Reads, Fault> {
    let name = v.get::<Place>(&place.0)?.map(|p| p.name);
    let mut says = says(a);
    if says.is_empty() {
        says.push("Nothing is limited.".into());
    }
    Ok(rulebook::Reads {
        title: name.map_or("Policy of the organization".into(), |n| format!("Policy of {n}")),
        says,
        address: if *place == Scope::org() {
            "/settings/policy".into()
        } else {
            format!("/settings/policy?in={}", place.0)
        },
    })
}
