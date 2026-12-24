//! What an organization, and any of its places, sets as the most that is allowed there (ADM-2).
//!
//! It is part of the kernel because who can see a place, and what an agent may do there, are
//! decided here. No area can forget to ask. What holds at a place is worked out by
//! [`rules::policy::both`], so a place can ask for more than the organization and never for less.

use crate::access::{Author, Scope, names};
use crate::op::RefusalCode;
use crate::tx::State;
use crate::{Fault, Record, View};
use rules::access::{Level, Visibility};
use rules::policy::{self as rule, EVERYTHING, both};
use rules::unattended::{Limits, Risk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

fn yes() -> bool {
    true
}
fn is_yes(b: &bool) -> bool {
    *b
}
fn is_no(b: &bool) -> bool {
    !*b
}

/// What is allowed at most. Whatever is left out is not limited here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PolicyAllows")]
pub struct Allows {
    /// People outside the organization can see what is made public. If not, public places are open
    /// to members only, for as long as that holds.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub public: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub agents: AgentsMay,
    /// The only addresses that workflows, agents' machines and calls to outside can reach, such as
    /// `*.npmjs.org`. A workflow still has to name the ones it uses. Any that it names, if left out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub unattended: Unattended,
    #[serde(default, skip_serializing_if = "is_default")]
    pub evidence: EvidenceMust,
    /// Whether people who can read the code and not change it may open workbenches, which cost money and
    /// cannot push for them. They may not if neither the organization nor the place says so, or if one of
    /// them says no.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub readers_open_workbenches: Option<bool>,
}
impl Default for Allows {
    fn default() -> Self {
        Allows {
            public: true,
            agents: AgentsMay::default(),
            reach: None,
            unattended: Unattended::default(),
            evidence: EvidenceMust::default(),
            readers_open_workbenches: None,
        }
    }
}
fn is_default<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PolicyAgents")]
pub struct AgentsMay {
    /// The most that any agent may do, whatever access it was given.
    #[serde(default = "manage", with = "names::level")]
    #[schemars(with = "names::LevelName")]
    pub level: Level,
    /// Only people who manage the organization can add agents. This holds for the whole
    /// organization, and is not asked of a single place.
    #[serde(default, skip_serializing_if = "is_no")]
    pub added_by_managers: bool,
}
fn manage() -> Level {
    Level::Manage
}
impl Default for AgentsMay {
    fn default() -> Self {
        AgentsMay { level: Level::Manage, added_by_managers: false }
    }
}

/// What may merge with no person involved. A repository's own policy still has to allow it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PolicyUnattended")]
pub struct Unattended {
    #[serde(default = "yes")]
    pub allowed: bool,
    /// The most files that such a change may touch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub files: Option<u32>,
    /// The most lines that it may add and remove, together.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<u32>,
    /// The riskiest that it may be.
    #[serde(default)]
    pub risk: AtMost,
}
impl Default for Unattended {
    fn default() -> Self {
        Unattended { allowed: true, files: None, lines: None, risk: AtMost::High }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PolicyRisk")]
pub enum AtMost {
    /// Only documentation and tests.
    Low,
    /// Code too, but nothing marked critical and no workflow.
    Medium,
    #[default]
    High,
}

/// What is asked of evidence everywhere.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PolicyEvidence")]
pub struct EvidenceMust {
    /// A pass after a retry does not count.
    #[serde(default, skip_serializing_if = "is_no")]
    pub first_try: bool,
    /// Someone has to accept that evidence shows what a change claims, before it counts.
    #[serde(default, skip_serializing_if = "is_no")]
    pub matches_accepted: bool,
    /// Someone who did not make the change has to accept each weakened check.
    #[serde(default, skip_serializing_if = "is_no")]
    pub warnings_accepted: bool,
    /// How many days evidence is kept at least.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_days: Option<u32>,
}

/// What one place sets, or the organization for all. One version, with who set it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PlacePolicy")]
pub struct Policy {
    pub place: Scope,
    /// Goes up by one with each change.
    pub version: u64,
    pub allows: Allows,
    pub set_by: Author,
    /// Milliseconds since 1970.
    pub set_at: u64,
}
impl Record for Policy {
    const TABLE: &'static str = "place_policy";
    const IS_DIRECTORY: bool = true;
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.place.0.clone()
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
}

/// What holds at a place: the organization's policy and its own, together.
#[derive(Clone, Debug, PartialEq)]
pub struct Holds {
    /// The organization's first. Only those that were set.
    pub from: Vec<Policy>,
}
impl Allows {
    pub fn rule(&self) -> rule::Policy {
        rule::Policy {
            public: self.public,
            agents: self.agents.level,
            unattended: Limits {
                on: self.unattended.allowed,
                files: self.unattended.files.map(u64::from),
                lines: self.unattended.lines.map(u64::from),
                risk: match self.unattended.risk {
                    AtMost::Low => Risk::Low,
                    AtMost::Medium => Risk::Medium,
                    AtMost::High => Risk::High,
                },
                untrusted: true,
            },
            retries_count: !self.evidence.first_try,
            matches_unread: !self.evidence.matches_accepted,
            warnings_unread: !self.evidence.warnings_accepted,
            keep_days: self.evidence.keep_days,
        }
    }
    pub fn reaches(&self, host: &str) -> bool {
        self.reach.as_ref().is_none_or(|all| all.iter().any(|r| reaches(r, host)))
    }
}
impl Holds {
    pub fn rule(&self) -> rule::Policy {
        self.from.iter().fold(EVERYTHING, |all, p| both(all, p.allows.rule()))
    }
    /// Whether people who can only read may open a workbench there (CI-20).
    pub fn readers_open_workbenches(&self) -> bool {
        let says = |org: bool| {
            let p = self.from.iter().find(|p| (p.place == Scope::org()) == org);
            p.and_then(|p| p.allows.readers_open_workbenches)
        };
        rules::workbenches::readers_may(says(true), says(false))
    }
    /// The place whose policy keeps a host from being reached, if one does.
    pub fn keeps_from(&self, host: &str) -> Option<&Scope> {
        self.from.iter().find(|p| !p.allows.reaches(host)).map(|p| &p.place)
    }
    /// What is left of a list of hosts, some of them patterns. A pattern goes in whole, or else
    /// what policy allows of it.
    pub fn of(&self, wanted: &[String]) -> Vec<String> {
        let mut left = wanted.to_vec();
        for allowed in self.from.iter().filter_map(|p| p.allows.reach.as_ref()) {
            let narrowed = left.iter().flat_map(|w| {
                if allowed.iter().any(|a| within(w, a)) {
                    return vec![w.clone()];
                }
                allowed.iter().filter(|a| within(a, w)).cloned().collect()
            });
            left = narrowed.collect();
        }
        left.sort();
        left.dedup();
        left
    }
}

/// Whether an entry such as `registry.npmjs.org` or `*.npmjs.org` covers a host.
pub fn reaches(entry: &str, host: &str) -> bool {
    match entry.strip_prefix("*.") {
        Some(rest) => host.strip_suffix(rest).is_some_and(|h| h.ends_with('.')),
        None => entry == host,
    }
}
/// Whether every host that one entry covers is covered by another.
fn within(entry: &str, other: &str) -> bool {
    match entry.strip_prefix("*.") {
        Some(rest) => entry == other || (other.starts_with("*.") && reaches(other, rest)),
        None => reaches(other, entry),
    }
}

/// Decides, so it reads as the system does.
pub(crate) fn holds(state: &State, scope: &Scope) -> Result<Holds, Fault> {
    let org = Scope::org();
    let mut from: Vec<Policy> = state.get::<Policy>(&org.0)?.into_iter().collect();
    if *scope != org {
        from.extend(state.get::<Policy>(&scope.0)?);
    }
    Ok(Holds { from })
}

impl View<'_> {
    /// The policy that holds at a place. Anyone whom it stops may be told what it says, so this
    /// does not ask for access.
    pub fn policy(&self, scope: &Scope) -> Result<Holds, Fault> {
        holds(self.state, scope)
    }
    /// Who can see a place now. That is less than its own setting says where policy keeps it from
    /// being public.
    pub fn seen(&self, scope: &Scope) -> Result<Visibility, Fault> {
        crate::access::visibility_of(self.state, scope)
    }
    /// Refuses to make a place public where policy does not let it be.
    pub fn may_be(&self, scope: &Scope, v: Visibility) -> Result<(), Fault> {
        if v != Visibility::Public || self.policy(scope)?.rule().public {
            return Ok(());
        }
        Err(Fault::refuse(
            RefusalCode::Forbidden,
            "Policy does not let anything here be public. Make it visible to the organization, or ask an administrator to change the policy under Settings.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(reach: &[&[&str]]) -> Holds {
        let from = reach
            .iter()
            .map(|r| Policy {
                place: Scope::org(),
                version: 1,
                allows: Allows { reach: Some(r.iter().map(|s| (*s).into()).collect()), ..Allows::default() },
                set_by: Author { member: "ada".into(), client: None, run: None },
                set_at: 0,
            })
            .collect();
        Holds { from }
    }
    fn of(h: &Holds, wanted: &[&str]) -> Vec<String> {
        h.of(&wanted.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn what_a_workflow_reaches_is_cut_to_what_policy_allows() {
        assert_eq!(of(&with(&[]), &["a.org", "*.b.org"]), ["*.b.org", "a.org"]);
        assert_eq!(of(&with(&[&[]]), &["a.org"]), [""; 0]);
        let one = with(&[&["*.npmjs.org", "github.com"]]);
        assert_eq!(of(&one, &["registry.npmjs.org", "evil.org", "github.com"]), ["github.com", "registry.npmjs.org"]);
        assert_eq!(of(&one, &["*.org"]), ["*.npmjs.org"]);
        assert_eq!(of(&one, &["npmjs.org"]), [""; 0]);
        let two = with(&[&["*.npmjs.org"], &["registry.npmjs.org", "github.com"]]);
        assert_eq!(of(&two, &["*.npmjs.org", "github.com"]), ["registry.npmjs.org"]);
    }

    /// For every host and every list: it is reached exactly if the workflow and all policies allow it.
    #[test]
    fn the_cut_list_reaches_exactly_what_both_allow() {
        let entries = ["a.x.org", "*.x.org", "*.a.x.org", "x.org", "*.org", "b.x.org"];
        let hosts = ["x.org", "a.x.org", "b.x.org", "c.a.x.org", "y.org", "ax.org"];
        let some = |n: usize| -> Vec<&str> { (0..6).filter(|i| n >> i & 1 == 1).map(|i| entries[i]).collect() };
        for (wanted, first) in (0..64).flat_map(|w| (0..64).map(move |p| (some(w), some(p)))) {
            for second in [some(2), some(9), some(48), some(63)] {
                let h = with(&[&first, &second]);
                let left = of(&h, &wanted);
                for host in hosts {
                    let all = [&wanted, &first, &second].iter().all(|l| l.iter().any(|e| reaches(e, host)));
                    assert_eq!(left.iter().any(|e| reaches(e, host)), all, "{host} {wanted:?} {first:?} {second:?}");
                    assert_eq!(
                        h.keeps_from(host).is_none(),
                        [&first, &second].iter().all(|l| l.iter().any(|e| reaches(e, host)))
                    );
                }
            }
        }
    }
}
