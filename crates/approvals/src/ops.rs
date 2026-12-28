use crate::model::*;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        pub struct $name;
        impl Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $extra: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalPoliciesIn")]
pub struct PoliciesIn {}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ApprovalPolicies")]
pub struct PoliciesOut {
    pub policies: Vec<Policy>,
    /// Operations that a rule can name.
    pub operations: Vec<Named>,
    /// Kinds of steps that a rule can name instead. Each covers every way to take it.
    pub steps: Vec<crate::steps::Step>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NamedOperation")]
pub struct Named {
    pub name: String,
    pub title: String,
    /// It deletes, merges, or changes who can do what.
    pub destructive: bool,
}
operation!(Policies: PoliciesIn => PoliciesOut, "approvals.policies", "Actions that need approval", "Which actions of agents and programs a person has to approve first, for the organization and for each place you can see, and which actions can be named.");
impl Query for Policies {
    fn run(v: &View, _: PoliciesIn) -> Result<PoliciesOut, Fault> {
        let policies = v.list::<Policy>(&(), None, usize::MAX)?.items;
        // What only a person can do needs no approval besides.
        let ops = v.registry().ops.values().filter(|o| !o.is_query() && !o.needs_person && !is_beyond(o.name));
        let named = |o: &op::OpInfo| Named { name: o.name.into(), title: o.title.into(), destructive: o.destructive };
        Ok(PoliciesOut { policies, operations: ops.map(named).collect(), steps: crate::steps::all() })
    }
}
/// Asking a person cannot itself wait for a person.
fn is_beyond(operation: &str) -> bool {
    ["approvals.", "decisions."].iter().any(|a| operation.starts_with(a))
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SetApprovalPolicyIn")]
pub struct SetPolicyIn {
    /// `org` for everywhere, or a place such as `repo:k3f9a`.
    pub place: Scope,
    /// All of them, such as `pulls.merge`, `chat.*` for a whole area, or `step:publish` for a kind of
    /// step. None ends the rule.
    pub operations: BTreeSet<String>,
    /// Why, for whoever has to wait.
    pub reason: String,
}
operation!(SetPolicy: SetPolicyIn => Policy, "approvals.set_policy", "Set which actions need approval", "Says which actions of agents and programs wait until a person has approved exactly that action. Only a person who manages the place can do this.", NEEDS_PERSON);
impl Command for SetPolicy {
    fn run(tx: &mut Tx, i: SetPolicyIn) -> Result<Policy, Fault> {
        sensible(tx, &i)?;
        let old = tx.get::<Policy>(&i.place.0)?;
        let removed = i.operations.is_empty();
        if removed && old.as_ref().is_none_or(|p| p.operations.is_empty()) {
            return Err(Fault::invalid("Name at least one action."));
        }
        let version = old.map_or(0, |p| p.version) + 1;
        let id = Policy::rule(&i.place);
        rulebook::saved(tx, rulebook::Saving { id, place: i.place.clone(), version, reason: &i.reason, removed })?;
        let p = Policy { place: i.place, operations: i.operations, version };
        tx.put(&p)?;
        tx.emit(&p.place, &format!("rule:{}", Policy::rule(&p.place)), &PolicySet { place: p.place.clone(), version })?;
        Ok(p)
    }
}
fn sensible(v: &View, i: &SetPolicyIn) -> Result<(), Fault> {
    if i.place != Scope::org() && v.get::<kernel::access::Place>(&i.place.0)?.is_none() {
        return Err(Fault::not_found("such place"));
    }
    knows(v, &i.operations)
}
/// Refuses names of what is not there, or cannot wait.
pub(crate) fn knows(v: &View, operations: &BTreeSet<String>) -> Result<(), Fault> {
    for name in operations {
        if crate::steps::named(name).is_some() {
            continue;
        }
        let known = match name.strip_suffix(".*") {
            Some(area) => v.registry().ops.keys().any(|o| o.split('.').next() == Some(area)),
            None => v.registry().ops.get(name.as_str()).is_some_and(|o| !o.is_query()),
        };
        if !known {
            return Err(Fault::invalid(format!(
                "There is no action called {name}. approvals.policies lists those that can be named."
            )));
        }
        if is_beyond(name) {
            return Err(Fault::invalid(format!(
                "{name} cannot wait for an approval, because it is how people are asked."
            )));
        }
    }
    Ok(())
}

/// A request with what is worked out for whoever reads it.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ApprovalOut {
    #[serde(flatten)]
    pub approval: Approval,
    /// The operation in words.
    pub title: String,
    /// What would happen, one for each entry of `would`, in words.
    pub happens: Vec<String>,
    /// Entries of `would` that are left out, because you cannot read what they are about.
    pub hidden: usize,
    /// Why the rules are there that ask for it, and who can change them.
    pub behind: Vec<rulebook::Behind>,
}
fn out(v: &View, mut a: Approval) -> Result<ApprovalOut, Fault> {
    let mut would = Vec::new();
    for w in a.would.drain(..) {
        if w.to.as_ref().is_none_or(|to| v.place_of(to).is_ok_and(|p| p.is_some())) {
            would.push(w);
        } else {
            would.push(Would { event: String::new(), to: None, version: 0 });
        }
    }
    let all = would.len();
    would.retain(|w| !w.event.is_empty());
    let about = |w: &Would| v.registry().events.get(w.event.as_str()).map_or(String::new(), |e| e.about.to_owned());
    Ok(ApprovalOut {
        title: v.registry().ops.get(a.operation.as_str()).map_or(a.operation.clone(), |o| o.title.into()),
        happens: would.iter().map(about).collect(),
        hidden: all - would.len(),
        behind: rulebook::behind(v, &a.rules)?,
        approval: Approval { would, ..a },
    })
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichApproval {
    pub approval: String,
}
operation!(Get: WhichApproval => ApprovalOut, "approvals.get", "One approval", "What an agent or program wants to do, exactly, what would happen, which rule asks for an approval, and what a person said.");
impl Query for Get {
    fn run(v: &View, i: WhichApproval) -> Result<ApprovalOut, Fault> {
        out(v, v.get::<Approval>(&i.approval)?.ok_or_else(|| Fault::not_found("such approval"))?)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ApprovalsIn {
    /// Only those that nobody has answered yet.
    #[serde(default)]
    pub waiting: bool,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(List: ApprovalsIn => Page<ApprovalOut>, "approvals.list", "Approvals", "What agents and programs asked to be approved, those that wait first, then the latest first.");
impl Query for List {
    fn run(v: &View, i: ApprovalsIn) -> Result<Page<ApprovalOut>, Fault> {
        let after = i.after.as_deref();
        let page = if i.waiting {
            v.by::<Approval>("open", &(false,), after, 50)?
        } else {
            v.by::<Approval>("open", &(), after, 50)?
        };
        Ok(Page { items: page.items.into_iter().map(|a| out(v, a)).collect::<Result<_, _>>()?, next: page.next })
    }
}

/// For proposing such a rule, and for the page that lists all rules.
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "approval_policy", ops: &[SetPolicy::NAME], about, set, now, copy: Some(copy), also: None };

fn read(input: &Value) -> Result<SetPolicyIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This does not say which actions need approval: {e}.")))
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    sensible(v, &i)?;
    let rule = v.get::<Policy>(&i.place.0)?.map(|_| Policy::rule(&i.place));
    let reads = reads(v, &i.place, &i.operations)?;
    Ok(rulebook::About { place: i.place, rule, reads })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Ok(Policy::rule(&SetPolicy::run(tx, read(&input)?)?.place))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let p = v.get::<Policy>(&r.place.0)?;
    reads(v, &r.place, &p.map(|p| p.operations).unwrap_or_default())
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let own = v.get::<Policy>(&r.place.0)?.filter(|p| p.place != Scope::org());
    let place = Scope::repo(to);
    Ok(own.map(|p| serde_json::json!(SetPolicyIn { place, operations: p.operations, reason: String::new() })))
}
/// What naming one thing means, in a sentence.
pub(crate) fn say(v: &View, name: &str) -> String {
    match (crate::steps::named(name), v.registry().ops.get(name)) {
        (Some(k), _) => format!("A person approves each time before an agent {}", k.before),
        (_, Some(op)) => format!("{} waits until a person approved exactly that", op.title),
        _ => format!("Everything in {} waits until a person approved exactly that", name.trim_end_matches(".*")),
    }
}
fn reads(v: &View, place: &Scope, operations: &BTreeSet<String>) -> Result<rulebook::Reads, Fault> {
    let name = v.get::<kernel::access::Place>(&place.0)?.map(|p| p.name);
    let title = match name.filter(|_| *place != Scope::org()) {
        Some(n) => format!("Approvals in {n}"),
        None => "Approvals everywhere".into(),
    };
    // Each stands for itself, because a change shows only those that come and go.
    let mut says: Vec<_> = operations.iter().map(|o| say(v, o)).collect();
    if operations.is_empty() {
        says = vec!["This rule ends.".into()];
    }
    Ok(rulebook::Reads { title, says, address: "/agents/approvals".into() })
}
