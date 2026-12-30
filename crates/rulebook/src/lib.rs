//! Every rule that people set for others has a person and a reason behind it (FAC-28).
//!
//! The areas keep their own rules, and check them. Here is what is the same for all: who proposed
//! one, which person agreed, when and why, and the rules that are proposed and bind nobody yet. An
//! area that saves a rule says so with [`saved`], which refuses one without a reason or without the
//! right person. What each kind of rule is, and how it reads in plain words, comes from [`Kinds`],
//! which `crates/app` fills in.

mod built_in;
#[macro_use]
mod model;
mod ops;
mod stops;

pub use built_in::BuiltInRule;
pub use model::*;
pub use ops::*;
pub use stops::*;

use kernel::*;
use serde_json::Value;

pub fn register(r: Registry) -> Registry {
    r.query::<List>()
        .query::<Get>()
        .command::<Propose>()
        .command::<Amend>()
        .command::<Agree>()
        .command::<Decline>()
        .command::<Confirm>()
        .command::<Ask>()
        .command::<Answer>()
        .event::<RuleChanged>()
        .event::<RuleProposed>()
        .event::<ProposalClosed>()
        .event::<RuleQuestioned>()
        .event::<RuleStopped>()
        .refusal(stops::is_of_a_rule, |tx, who, _, r| stops::keep(tx, who, r))
}

/// What a text would set, and where.
pub struct About {
    pub place: Scope,
    /// The rule that it changes, as in [`Rule::id`]. None for a new one.
    pub rule: Option<String>,
    pub reads: Reads,
}
/// The rule about what is flagged, of which an organization has one.
pub const FLAGS: &str = "flag_policy:org";

type ToCopy = fn(&View, &Rule, repo: &str) -> Result<Option<Value>, Fault>;
/// One kind of rule.
#[derive(Clone, Copy)]
pub struct Kind {
    /// What identifiers of these rules begin with.
    pub name: &'static str,
    /// The operations that set and end one. None if it is kept elsewhere, such as in a file.
    pub ops: &'static [&'static str],
    /// Checks a text without saving it.
    pub about: fn(&View, op: &str, &Value) -> Result<About, Fault>,
    /// Saves it, as whoever asks, and says which rule it is.
    pub set: fn(&mut Tx, op: &str, Value) -> Result<String, Fault>,
    /// How the rule in force reads.
    pub now: fn(&View, &Rule) -> Result<Reads, Fault>,
    /// What to give the first of `ops` for the same rule in another repository, for those that a
    /// repository has. Without the reason. None if this one stays behind.
    pub copy: Option<ToCopy>,
    /// Who else can set and change the rule about this, besides whoever manages its place. It is given what
    /// follows the name in [`Rule::id`].
    pub also: Option<AlsoMay>,
}
type AlsoMay = fn(&View, &str) -> Result<Vec<String>, Fault>;
/// Those who can change a rule without managing its place.
pub fn others(v: &View, rule: &str) -> Result<Vec<String>, Fault> {
    let (name, id) = rule.split_once(':').unwrap_or((rule, ""));
    let also = v.service::<Kinds>()?.0.iter().find(|k| k.name == name).and_then(|k| k.also);
    also.map_or(Ok(vec![]), |f| f(v, id))
}
/// Whether the actor can change a rule, or agree to one. That it takes a person is checked besides.
pub(crate) fn may_change(v: &View, rule: Option<&String>, place: &Scope) -> Result<bool, Fault> {
    let me = &v.actor().member;
    Ok(v.level(place)? >= Level::Manage || rule.map_or(Ok(vec![]), |r| others(v, r))?.contains(me))
}
/// Refuses whoever cannot, and says who can.
pub(crate) fn allow(v: &View, rule: Option<&String>, place: &Scope) -> Result<(), Fault> {
    let is_one = rule.map_or(Ok(vec![]), |r| others(v, r))?.contains(&v.actor().member);
    if is_one && v.actor().in_person { Ok(()) } else { v.allow(Action::ChangeRules, place) }
}
pub struct Kinds(pub Vec<Kind>);
impl Kinds {
    fn of(v: &View, op: &str) -> Result<Kind, Fault> {
        let found = v.service::<Kinds>()?.0.iter().find(|k| k.ops.contains(&op)).copied();
        found.ok_or_else(|| Fault::invalid("Name the operation that would set the rule, such as code.set_rule."))
    }
}

/// What an area says when it saves or ends a rule.
pub struct Saving<'a> {
    /// The kind and the identifier there, such as `branch_rule:k3f9a`.
    pub id: String,
    pub place: Scope,
    pub version: u64,
    pub reason: &'a str,
    pub removed: bool,
}
/// Keeps who set a rule and why. Refuses whoever may not, and a rule without a reason.
pub fn saved(tx: &mut Tx, s: Saving) -> Result<(), Fault> {
    allow(tx, Some(&s.id), &s.place)?;
    let step = Step {
        version: s.version,
        reason: Some(reason(s.reason)?),
        proposed_by: tx.actor().author(),
        agreed_by: tx.actor().member.clone(),
        at: tx.now(),
        removed: s.removed,
    };
    let before = tx.get::<Rule>(&s.id)?;
    let mut steps = before.map(|r| r.steps).unwrap_or_default();
    steps.push(step);
    let r = Rule { id: s.id, place: s.place, steps };
    let e = RuleChanged { rule: r.id.clone(), version: s.version, ended: s.removed };
    tx.as_system("who may set it was just checked", |tx| {
        tx.put(&r)?;
        tx.emit(&r.place, &r.subject(), &e)
    })?;
    ops::drop_others(tx, &r)
}
/// A rule that came into force outside Plumbline's own forms, such as in a file of a repository.
pub struct Brought {
    pub id: String,
    pub place: Scope,
    pub removed: bool,
    pub reason: Option<String>,
    pub by: Author,
    /// The person who agreed, if that is known.
    pub agreed_by: Option<String>,
}
/// Keeps a rule that is in force already. Without a reason or a person, whoever can change it is asked.
pub fn brought(tx: &mut Tx, b: Brought) -> Result<(), Fault> {
    let mut steps = tx.get::<Rule>(&b.id)?.map(|r| r.steps).unwrap_or_default();
    let version = steps.last().map_or(0, |s| s.version) + 1;
    let reason = b.reason.map(|r| r.trim().chars().take(LONGEST).collect::<String>()).filter(|r| !r.is_empty());
    steps.push(Step {
        version,
        reason,
        proposed_by: b.by,
        agreed_by: b.agreed_by.unwrap_or_default(),
        at: tx.now(),
        removed: b.removed,
    });
    let r = Rule { id: b.id, place: b.place, steps };
    tx.put(&r)?;
    tx.emit(&r.place, &r.subject(), &RuleChanged { rule: r.id.clone(), version, ended: b.removed })?;
    ops::drop_others(tx, &r)
}
/// The rules that a place has of its own and that a new repository can have too, with how each reads
/// and what sets the same one in `repo` (CODE-21).
pub fn to_copy(v: &View, place: &Scope, repo: &str) -> Result<Vec<Copied>, Fault> {
    let mut out = Vec::new();
    for r in v.list::<Rule>(&(), None, usize::MAX)?.items.into_iter().filter(|r| r.place == *place) {
        let name = r.id.split(':').next().unwrap_or_default();
        let kind = v.service::<Kinds>()?.0.iter().find(|k| k.name == name).copied();
        let (Some(last), Some(kind)) = (r.last().filter(|s| !s.removed), kind) else { continue };
        let Some(input) = kind.copy.map(|c| c(v, &r, repo)).transpose()?.flatten() else { continue };
        let reason = last.reason.clone().unwrap_or_else(|| "It comes from a template.".into());
        out.push(Copied { reads: (kind.now)(v, &r)?, kind, input, reason });
    }
    Ok(out)
}
pub struct Copied {
    pub reads: Reads,
    kind: Kind,
    input: Value,
    reason: String,
}
impl Copied {
    /// Sets it, as whoever asks. They have to be allowed to.
    pub fn set(mut self, tx: &mut Tx) -> Result<(), Fault> {
        self.input["reason"] = self.reason.into();
        (self.kind.set)(tx, self.kind.ops[0], self.input).map(|_| ())
    }
}
/// Ends a rule that cannot go on by itself, such as one whose person is gone. Call it as the system.
pub fn ended(tx: &mut Tx, id: &str, why: &str) -> Result<(), Fault> {
    let Some(mut r) = tx.get::<Rule>(&id.to_owned())? else { return Ok(()) };
    let Some(last) = r.last().filter(|s| !s.removed).cloned() else { return Ok(()) };
    let version = last.version + 1;
    r.steps.push(Step { version, reason: Some(why.to_owned()), at: tx.now(), removed: true, ..last });
    tx.put(&r)?;
    tx.emit(&r.place, &r.subject(), &RuleChanged { rule: r.id.clone(), version, ended: true })?;
    ops::drop_others(tx, &r)
}
/// How long a reason can be.
const LONGEST: usize = 2000;
fn reason(text: &str) -> Result<String, Fault> {
    let text = text.trim();
    if text.is_empty() || text.len() > LONGEST {
        return Err(Fault::invalid(
            "Say why, in up to 2,000 characters. Whoever the rule stops reads it, so that they can tell what it is for.",
        ));
    }
    Ok(text.to_owned())
}
