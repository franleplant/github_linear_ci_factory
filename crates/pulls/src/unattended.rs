//! Policies for merging with no person involved (FAC-25).
//!
//! A policy takes away nothing that a branch rule asks for: approvals, checks and evidence stay as
//! they are. It stands in for the person who would ask for the merge, for the changes it covers,
//! and each look at a pull request asks again whether it still does.

use crate::change;
use crate::files::{FileKind, kind_of};
use crate::model::*;
use crate::others::{About, others};
use code::Repo;
use code::critical;
use code::gate;
use code::model::{EvidenceDemand, Rule};
use code::ops::browse;
use kernel::*;
use objects::{Oid, Source, diff, names};
use rules::unattended as rule;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Set>().command::<Remove>().query::<List>().query::<Try>().query::<Why>()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "UnattendedMode")]
pub enum Mode {
    /// Say what it would have merged, and merge nothing.
    #[default]
    Report,
    On,
}
/// How much can go wrong with a change, as far as what it touches tells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ChangeRisk")]
pub enum Risk {
    /// Only documentation and tests.
    #[default]
    Low,
    /// Code, settings, or files that programs wrote.
    Medium,
    /// Code that is marked critical, or the definition of a workflow.
    High,
}
impl From<Risk> for rule::Risk {
    fn from(r: Risk) -> Self {
        match r {
            Risk::Low => rule::Risk::Low,
            Risk::Medium => rule::Risk::Medium,
            Risk::High => rule::Risk::High,
        }
    }
}

/// What happens to an agent that changed since a person agreed to the policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "UnattendedChangedAgent")]
pub enum ChangedAgent {
    /// Its changes wait until a person has agreed to it as it is now.
    #[default]
    Waits,
    /// The policy goes on holding for it.
    Holds,
}
/// After which results the policy stops holding for an agent, until a person gives that back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedOnRecord")]
pub struct OnRecord {
    /// This many of its changes were taken back. Never, if left out.
    #[serde(default)]
    pub reverted: Option<u32>,
    /// People who looked would not have accepted this many. Never, if left out.
    #[serde(default)]
    pub disliked: Option<u32>,
    /// Within this many days.
    #[serde(default)]
    pub days: u32,
    /// After its model, instructions or tools changed.
    #[serde(default)]
    pub changed: ChangedAgent,
}

/// Which changes merge by themselves, once nothing that the branch asks for is missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedRule")]
pub struct Limits {
    /// The branches it is for: a name, or a pattern such as `release/*`.
    pub pattern: String,
    #[serde(default)]
    pub mode: Mode,
    /// Only changes that touch nothing but paths these patterns cover, such as `docs/**`. All, if
    /// empty.
    #[serde(default)]
    pub paths: Vec<String>,
    /// No change that touches a path these patterns cover.
    #[serde(default)]
    pub except: Vec<String>,
    /// The most files a change may touch.
    #[serde(default)]
    pub files: Option<u32>,
    /// The most lines a change may add and remove, together.
    #[serde(default)]
    pub lines: Option<u32>,
    #[serde(default)]
    pub risk: Risk,
    /// Only what they opened. Anyone, if empty.
    #[serde(default)]
    pub authors: Vec<Subject>,
    /// Evidence it has to come with, besides what the branch asks for.
    #[serde(default)]
    pub evidence: Vec<EvidenceDemand>,
    /// When it stops holding for an agent.
    #[serde(default)]
    pub record: OnRecord,
    /// It may contain what nobody with write access accepted. That then runs with the secrets of
    /// this branch (ACC-14).
    #[serde(default)]
    pub allow_untrusted: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedPolicy")]
pub struct Policy {
    pub id: String,
    pub repo: String,
    /// Goes up by one with each change.
    pub version: u64,
    #[serde(flatten)]
    pub limits: Limits,
    /// It counts only while they manage the repository.
    pub set_by: kernel::Author,
    /// Milliseconds since 1970.
    pub set_at: u64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}
impl Record for Policy {
    const TABLE: &'static str = "unattended_policy";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.id.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// An earlier version, or the current one. Every one stays, so that a merge can always show what
/// allowed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct PolicyVersion(Policy);
impl Record for PolicyVersion {
    const TABLE: &'static str = "unattended_policy_version";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, u64);
    fn key(&self) -> Self::Key {
        (self.0.repo.clone(), self.0.id.clone(), self.0.version)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.0.repo)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "UnattendedStop")]
pub enum StoppedBy {
    /// It only reports.
    Report,
    SetBy,
    Rules,
    Untrusted,
    Author,
    Path,
    Files,
    Lines,
    Risk,
    Evidence,
    Record,
    /// The organization's policy, or the repository's own for all of it.
    Organization,
}
/// Why a policy does not cover a change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedWhyNot")]
pub struct WhyNot {
    pub what: StoppedBy,
    /// In plain words.
    pub text: String,
    /// The files it is about, where that is known. Not more than ten.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<String>,
}

/// The policies for a branch now.
fn policies(v: &View, repo: &Repo, branch: &str) -> Result<Vec<Policy>, Fault> {
    let mut all = v.list::<Policy>(&(&repo.id,), None, usize::MAX)?.items;
    all.retain(|p| !p.removed && names::matches(&p.limits.pattern, branch));
    Ok(all)
}

/// What a change touches, worked out once for all policies.
struct Touched {
    paths: Vec<String>,
    files: u64,
    lines: Option<u64>,
    /// Those files that make it more than a change to documentation and tests, by how much.
    medium: Vec<String>,
    high: Vec<String>,
    rules: Vec<String>,
    /// Why what is critical in it is so, each reason once with the first path that has it.
    critical: Vec<Risky>,
}
///
/// Critical code makes it a high risk. The target branch, at `onto`, says what is critical, so that a
/// change cannot take its own mark away (CODE-17).
fn touched(s: &impl Source, onto: Oid, from: Oid, to: Oid) -> Result<Touched, Fault> {
    let tree = |c: Oid| Ok::<_, Fault>(s.commit(c).map_err(code::packs::fault)?.tree);
    let critical = critical::read(s, onto)?;
    let mut high = BTreeSet::new();
    let mut why: Vec<Risky> = vec![];
    if !critical.marks.is_empty() {
        let changes = diff::trees(s, Some(tree(from)?), Some(tree(to)?)).map_err(code::packs::fault)?;
        for c in critical.touched(s, &changes)? {
            if why.iter().all(|w| w.reason.as_ref() != Some(&c.reason)) {
                why.push(Risky { path: c.path.clone(), reason: Some(c.reason) });
            }
            high.insert(c.path);
        }
    }
    let all = browse::changes(s, Some(tree(from)?), tree(to)?)?;
    let mut t = Touched {
        paths: vec![],
        files: all.total as u64,
        // Those that are not listed were not counted either.
        lines: (all.files.len() == all.total).then_some(0),
        medium: vec![],
        high: high.into_iter().collect(),
        rules: vec![],
        critical: why,
    };
    for f in all.files {
        let one = f.lines_added.zip(f.lines_removed).map(|(a, r)| u64::from(a) + u64::from(r));
        t.lines = t.lines.zip(one).map(|(a, b)| a.saturating_add(b));
        // A file that moved touches both places.
        let paths: BTreeSet<String> = [Some(f.path), f.moved_from].into_iter().flatten().collect();
        for path in paths {
            match kind_of(&path) {
                FileKind::Docs | FileKind::Test => {}
                FileKind::Rules => t.rules.push(path.clone()),
                FileKind::Code | FileKind::Settings | FileKind::Generated => t.medium.push(path.clone()),
            }
            t.paths.push(path);
        }
    }
    Ok(t)
}
impl Touched {
    fn risk(&self) -> rule::Risk {
        match (self.high.is_empty() && self.rules.is_empty(), self.medium.is_empty()) {
            (false, _) => rule::Risk::High,
            (true, false) => rule::Risk::Medium,
            (true, true) => rule::Risk::Low,
        }
    }
}

impl From<rule::Risk> for Risk {
    fn from(r: rule::Risk) -> Self {
        match r {
            rule::Risk::Low => Risk::Low,
            rule::Risk::Medium => Risk::Medium,
            rule::Risk::High => Risk::High,
        }
    }
}
/// How careful a look the commits from `from` to `to` need, on their way into a branch at `onto`.
pub(crate) fn weigh(s: &impl Source, onto: Option<Oid>, from: Option<Oid>, to: Oid) -> Result<Option<Weight>, Fault> {
    const FEW: usize = 3;
    let (Some(onto), Some(from)) = (onto, from) else { return Ok(None) };
    let t = touched(s, onto, from, to)?;
    let risk = t.risk().into();
    let rules = t.rules.into_iter().map(|path| Risky { path, reason: None });
    Ok(Some(Weight { risk, because: t.critical.into_iter().chain(rules).take(FEW).collect() }))
}

/// Why a policy does not cover a pull request. It does if there is no reason. Call it as the
/// system.
fn why_not(v: &View, l: &Policy, p: &Pull, t: &Touched, untrusted: bool, about: About) -> Result<Vec<WhyNot>, Fault> {
    let limits = &l.limits;
    let covered = |patterns: &[String], path: &str| patterns.iter().any(|x| names::matches(x, path));
    let outside: Vec<String> = t
        .paths
        .iter()
        .filter(|x| covered(&limits.except, x) || !(limits.paths.is_empty() || covered(&limits.paths, x)))
        .cloned()
        .collect();
    let mut unmet = vec![];
    if !limits.evidence.is_empty() {
        let asks = Rule {
            id: l.id.clone(),
            repo: l.repo.clone(),
            version: l.version,
            rule: serde_json::from_value(json!({ "pattern": limits.pattern, "evidence": limits.evidence }))?,
            set_by: l.set_by.clone(),
            set_at: l.set_at,
            removed: false,
        };
        let found = (others(v)?.evidence)(v, p, std::slice::from_ref(&asks), about)?;
        unmet = found.unmet.get(&l.id).cloned().unwrap_or_default();
    }
    let person = v.get::<Member>(&l.set_by.member)?.is_some_and(|m| m.is_active_person());
    let manages = person && v.level_for(&Actor::member(&l.set_by.member, "policy"), &p.scope())? >= Level::Manage;
    let fell = (others(v)?.outside)(v, l, p)?;
    let change = rule::Change {
        record: fell.is_none(),
        files: t.files,
        lines: t.lines,
        risk: t.risk(),
        paths: outside.is_empty(),
        author: limits.authors.is_empty() || gate::includes(v, &limits.authors, &p.author.member)?,
        evidence: unmet.is_empty(),
        untrusted,
        rules: !t.rules.is_empty() || p.rules_accepted.as_ref().is_some_and(|a| a.head == p.head),
        set_by_manager: manages,
    };
    let at_most = rule::Limits {
        on: limits.mode == Mode::On,
        files: limits.files.map(u64::from),
        lines: limits.lines.map(u64::from),
        risk: limits.risk.into(),
        untrusted: limits.allow_untrusted,
    };
    let allowed = v.policy(&p.scope())?.rule().unattended;
    let few = |all: &[String]| all.iter().take(10).cloned().collect::<Vec<_>>();
    let say = |what, text: &str, about| WhyNot { what, text: text.into(), about };
    let mut all: Vec<WhyNot> = rule::stops(at_most, change)
        .into_iter()
        .flatten()
        .map(|s| match s {
            rule::Stop::Off => say(StoppedBy::Report, "The policy only reports.", vec![]),
            rule::Stop::SetBy => {
                say(StoppedBy::SetBy, "Whoever set the policy does not manage the repository any more.", vec![])
            }
            rule::Stop::Rules => say(
                StoppedBy::Rules,
                "It changes how changes are judged, which never merges without a person.",
                few(&t.rules),
            ),
            rule::Stop::Untrusted => {
                say(StoppedBy::Untrusted, "It has content from someone without write access.", vec![])
            }
            rule::Stop::Author => say(StoppedBy::Author, "The policy does not name its author.", vec![]),
            rule::Stop::Path => say(StoppedBy::Path, "It touches files that the policy leaves out.", few(&outside)),
            rule::Stop::Files => say(StoppedBy::Files, "It touches more files than the policy allows.", vec![]),
            rule::Stop::Lines => say(StoppedBy::Lines, "It changes more lines than the policy allows.", vec![]),
            rule::Stop::Risk => {
                let about = if t.high.is_empty() { &t.medium } else { &t.high };
                say(StoppedBy::Risk, "What it touches is riskier than the policy allows.", few(about))
            }
            rule::Stop::Record => say(StoppedBy::Record, fell.as_deref().unwrap_or_default(), vec![]),
            rule::Stop::Evidence => {
                say(StoppedBy::Evidence, &unmet.iter().map(|u| u.text.as_str()).collect::<Vec<_>>().join(" "), vec![])
            }
        })
        .collect();
    // The organization allows it too, whatever this policy says (ADM-2). What both stop is said once.
    let more = rule::stops(allowed, change).into_iter().flatten().filter_map(|s| match s {
        rule::Stop::Off => Some(say(
            StoppedBy::Organization,
            "The organization does not let anything merge here without a person.",
            vec![],
        )),
        rule::Stop::Files => Some(say(
            StoppedBy::Organization,
            "It touches more files than the organization allows without a person.",
            vec![],
        )),
        rule::Stop::Lines => Some(say(
            StoppedBy::Organization,
            "It changes more lines than the organization allows without a person.",
            vec![],
        )),
        rule::Stop::Risk => {
            let about = if t.high.is_empty() { &t.medium } else { &t.high };
            Some(say(
                StoppedBy::Organization,
                "What it touches is riskier than the organization allows without a person.",
                few(about),
            ))
        }
        _ => None,
    });
    all.extend(more);
    Ok(all)
}
/// The policies of a place that hold for what this member opens. Call it as the system.
pub fn that_name(v: &View, place: &Scope, member: &str) -> Result<Vec<Policy>, Fault> {
    let Some(repo) = place.0.strip_prefix("repo:") else { return Ok(vec![]) };
    let mut out = Vec::new();
    for p in v.list::<Policy>(&(repo,), None, usize::MAX)?.items {
        if !p.removed && (p.limits.authors.is_empty() || gate::includes(v, &p.limits.authors, member)?) {
            out.push(p);
        }
    }
    Ok(out)
}
/// Whether what is in it still needs someone to accept it.
fn untrusted(v: &View, p: &Pull) -> Result<bool, Fault> {
    Ok(!v.is_trusted(&p.scope(), &p.content)?)
}
/// What it touches now, if the two sides go together.
fn of_pull(v: &View, p: &Pull) -> Result<Option<Touched>, Fault> {
    let repo = change::repo(v, &p.repo)?;
    let s = repo.reader(v)?;
    let Some(base) = change::trial(v, p)?.and_then(|t| t.base) else { return Ok(None) };
    let onto = change::tip(v, &repo, &p.into)?.unwrap_or(base);
    touched(&s, onto, base, p.head).map(Some)
}

/// How risky a change was that merged, by what it touched. Call it as the system.
pub fn risk_of(v: &View, p: &Pull) -> Result<Option<Risk>, Fault> {
    let Some(l) = &p.landed else { return Ok(None) };
    let s = change::repo(v, &p.repo)?.reader(v)?;
    Ok(Some(touched(&s, l.before, l.before, l.commit)?.risk().into()))
}

/// The policy that lets this merge by itself, if one does. Call it as the system.
pub(crate) fn that_covers(v: &View, p: &Pull) -> Result<Option<Policy>, Fault> {
    let repo = change::repo(v, &p.repo)?;
    let mut all = policies(v, &repo, &p.into)?;
    all.retain(|l| l.limits.mode == Mode::On);
    if all.is_empty() || p.by_hand {
        return Ok(None);
    }
    let Some(t) = of_pull(v, p)? else { return Ok(None) };
    let untrusted = untrusted(v, p)?;
    for l in all {
        if why_not(v, &l, p, &t, untrusted, About::Merge)?.is_empty() {
            return Ok(Some(l));
        }
    }
    Ok(None)
}
/// The policy under which a pull request is about to merge, as it is now, or why it cannot.
pub(crate) fn still(v: &View, p: &Pull, under: &Under, about: About) -> Result<Result<Policy, String>, Fault> {
    let gone = "The policy that let this merge by itself is gone.".to_owned();
    let Some(l) = v.get::<Policy>(&(p.repo.clone(), under.id.clone()))?.filter(|l| !l.removed) else {
        return Ok(Err(gone));
    };
    if !names::matches(&l.limits.pattern, &p.into) {
        return Ok(Err(gone));
    }
    let Some(t) = of_pull(v, p)? else {
        return Ok(Err("It has nothing in common with its branch, so nobody can say what it changes.".into()));
    };
    let why = why_not(v, &l, p, &t, untrusted(v, p)?, about)?;
    let text: Vec<&str> = why.iter().map(|w| w.text.as_str()).collect();
    Ok(if why.is_empty() { Ok(l) } else { Err(format!("It cannot merge by itself any more. {}", text.join(" "))) })
}

operation!(List: ListIn => Listed, "pulls.unattended", "Merging without a person", "The policies of a repository that let changes merge with no person involved. There are none to begin with.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedListIn")]
pub struct ListIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedPolicies")]
pub struct Listed {
    pub items: Vec<Policy>,
    pub can_manage: bool,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Listed, Fault> {
        let repo = code::ops::find(v, &i.repo)?;
        let mut items = v.list::<Policy>(&(&repo.id,), None, usize::MAX)?.items;
        items.retain(|p| !p.removed);
        Ok(Listed { items, can_manage: v.level(&repo.scope())? >= Level::Manage })
    }
}

/// What a policy would have done with a pull request that people merged.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedPast")]
pub struct Past {
    pub pull: u64,
    /// It would have merged by itself.
    pub would: bool,
    pub why_not: Vec<WhyNot>,
    /// It was taken back later.
    pub reverted: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedTried")]
pub struct Tried {
    /// What this means, in plain words, the most serious first.
    pub consequences: Vec<String>,
    /// The latest pull requests that merged into these branches, latest first.
    pub past: Vec<Past>,
    /// How many of those would have merged by themselves.
    pub would: usize,
    /// How many of those that would have were taken back later.
    pub reverted: usize,
}
const LOOKED_AT: usize = 50;

operation!(Try: TryIn => Tried, "pulls.try_unattended", "Try a policy", "What a policy for merging without a person would have done with the latest pull requests that merged, and what it means to turn it on. It changes nothing.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedTryIn")]
pub struct TryIn {
    pub repo: String,
    pub policy: Limits,
}
impl Query for Try {
    fn run(v: &View, i: TryIn) -> Result<Tried, Fault> {
        let repo = code::ops::find(v, &i.repo)?;
        sensible(&i.policy)?;
        v.as_system("what a policy would do does not depend on who asks", |v| tried(v, &repo, &i.policy))
    }
}
fn tried(v: &View, repo: &Repo, limits: &Limits) -> Result<Tried, Fault> {
    // As if it were on, and set by someone who may.
    let l = Policy {
        id: "tried".into(),
        repo: repo.id.clone(),
        version: 0,
        limits: Limits { mode: Mode::On, ..limits.clone() },
        set_by: Actor::nobody("system").author(),
        set_at: 0,
        removed: false,
    };
    let s = repo.reader(v)?;
    let mut past = Vec::new();
    let all = v.by::<Pull>("repo", &(&repo.id, true), None, 20 * LOOKED_AT)?.items;
    let merged = all.into_iter().filter(|p| names::matches(&limits.pattern, &p.into));
    for (p, landed) in merged.filter_map(|p| p.landed.clone().map(|l| (p, l))).take(LOOKED_AT) {
        let t = touched(&s, landed.before, landed.before, landed.commit)?;
        // Someone may have accepted it since. Then nobody had.
        let mut why_not = why_not(v, &l, &p, &t, p.content.untrusted.is_some(), About::Merge)?;
        why_not.retain(|w| !matches!(w.what, StoppedBy::SetBy | StoppedBy::Record));
        let reverted = !v.by::<Pull>("reverts", &(p.id,), None, usize::MAX)?.items.iter().all(|r| r.landed.is_none());
        past.push(Past { pull: p.id, would: why_not.is_empty(), why_not, reverted });
    }
    let would = past.iter().filter(|p| p.would).count();
    let reverted = past.iter().filter(|p| p.would && p.reverted).count();
    Ok(Tried { consequences: consequences(v, repo, limits)?, past, would, reverted })
}
fn consequences(v: &View, repo: &Repo, l: &Limits) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    // The branch as it is, or the rules for branches of this name if it is a pattern.
    let rules = gate::rules_for(v, repo, &l.pattern)?;
    let on: Vec<_> = rules.iter().filter(|r| !r.rule.report_only).collect();
    if l.allow_untrusted {
        out.push(
            "Changes from people without write access can merge with nobody having read them. They then run with the secrets of this branch.",
        );
    }
    if on.iter().all(|r| r.rule.checks.is_empty()) {
        out.push("These branches require no checks, so a change can merge without any test having passed.");
    }
    if on.iter().all(|r| r.rule.approvals == 0) {
        out.push("These branches require no approval, so a change can merge without anyone having looked at it.");
    }
    if l.paths.is_empty() && l.files.is_none() && l.lines.is_none() {
        out.push("There is no limit on how large a change can be, or on what it touches within this risk.");
    }
    if l.authors.is_empty() {
        out.push("It counts for whoever opens a pull request, agents included.");
    }
    out.push("Open pull requests that it covers merge as soon as nothing is missing, starting now.");
    out.push("Changes to code owners, critical paths and workflows still wait for a person, and so does everything it does not cover.");
    Ok(out.into_iter().map(str::to_owned).collect())
}

operation!(Set: SetIn => Changed, "pulls.set_unattended", "Set policy for merging without a person", "Lets changes merge with no person involved, within limits on what they touch, how large and risky they are, their evidence, and who made them. It takes away nothing that the branch asks for. Try it first: a preview says what it means. Only a person can set it. Anyone else can propose it with `rules.propose`.", DESTRUCTIVE, NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedSetIn")]
pub struct SetIn {
    pub repo: String,
    /// The policy to change. A new one, if left out.
    #[serde(default)]
    pub id: Option<String>,
    pub policy: Limits,
    /// Why, for whoever wonders how a change got in.
    pub reason: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedChanged")]
pub struct Changed {
    pub policy: Policy,
    pub tried: Tried,
}
fn sensible(l: &Limits) -> Result<(), Fault> {
    let bad = |p: &String| p.trim().is_empty() || p.trim() != p || p.len() > 200;
    if bad(&l.pattern) {
        return Err(Fault::invalid(
            "Say which branches the policy is for: a name such as main, or a pattern such as release/*.",
        ));
    }
    if l.paths.iter().chain(&l.except).any(bad) || l.paths.len() + l.except.len() > 100 {
        return Err(Fault::invalid("A policy has at most 100 paths, each a pattern such as docs/**."));
    }
    if l.authors.len() > 100 || l.evidence.len() > 20 {
        return Err(Fault::invalid("A policy names at most 100 authors and 20 kinds of evidence."));
    }
    let r = &l.record;
    let counts = r.reverted.is_some() || r.disliked.is_some();
    if [r.reverted, r.disliked].contains(&Some(0)) || r.days > 365 || (counts && r.days == 0) {
        return Err(Fault::invalid("Say after how many bad results, from 1, within how many days, up to 365."));
    }
    Ok(())
}
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Changed, Fault> {
        let repo = code::ops::to_change(tx, &i.repo, Level::Manage)?;
        sensible(&i.policy)?;
        let old = i.id.map(|id| current(tx, &repo, id)).transpose()?;
        let tried =
            tx.as_system("what a policy would do does not depend on who asks", |tx| tried(tx, &repo, &i.policy))?;
        let policy = save(tx, &repo, old, i.policy, &i.reason, false)?;
        Ok(Changed { policy, tried })
    }
}
fn current(tx: &View, repo: &Repo, id: String) -> Result<Policy, Fault> {
    let found = tx.get::<Policy>(&(repo.id.clone(), id))?.filter(|p| !p.removed);
    found.ok_or_else(|| Fault::not_found("such policy"))
}
fn save(
    tx: &mut Tx,
    repo: &Repo,
    old: Option<Policy>,
    limits: Limits,
    reason: &str,
    removed: bool,
) -> Result<Policy, Fault> {
    let p = Policy {
        id: match &old {
            Some(o) => o.id.clone(),
            None => tx.new_id(),
        },
        repo: repo.id.clone(),
        version: old.map_or(1, |o| o.version + 1),
        limits,
        set_by: tx.actor().author(),
        set_at: tx.now(),
        removed,
    };
    let id = rule_id(&p.id);
    rulebook::saved(tx, rulebook::Saving { id, place: repo.scope(), version: p.version, reason, removed })?;
    tx.put(&p)?;
    tx.put(&PolicyVersion(p.clone()))?;
    let on = !removed && p.limits.mode == Mode::On;
    let e = UnattendedChanged { repo: repo.id.clone(), policy: p.id.clone(), version: p.version, on };
    tx.emit(&repo.scope(), &format!("unattended_policy:{}", p.id), &e)?;
    Ok(p)
}

operation!(Remove: RemoveIn => Removed, "pulls.remove_unattended", "Remove policy for merging without a person", "Ends a policy. What waits to merge because of it waits for a person again. What it said stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.", DESTRUCTIVE, NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedRemoveIn")]
pub struct RemoveIn {
    pub repo: String,
    pub id: String,
    /// Why it is not needed any more.
    pub reason: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedRemoved")]
pub struct Removed {}
impl Command for Remove {
    fn run(tx: &mut Tx, i: RemoveIn) -> Result<Removed, Fault> {
        let repo = code::ops::to_change(tx, &i.repo, Level::Manage)?;
        let old = current(tx, &repo, i.id)?;
        let limits = old.limits.clone();
        save(tx, &repo, Some(old), limits, &i.reason, true)?;
        Ok(Removed {})
    }
}

operation!(Why: WhyIn => WhyOut, "pulls.why_unattended", "Whether it merges by itself", "What each policy for merging without a person says about a pull request, and why it does not cover it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedWhyIn")]
pub struct WhyIn {
    pub pull: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedWhy")]
pub struct WhyOut {
    /// Someone wants a person to merge it, so no policy does.
    pub by_hand: bool,
    pub policies: Vec<Judged>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "UnattendedJudged")]
pub struct Judged {
    pub policy: String,
    pub version: u64,
    pub mode: Mode,
    /// Nothing here but what only reports means that it covers the pull request.
    pub why_not: Vec<WhyNot>,
}
impl Query for Why {
    fn run(v: &View, i: WhyIn) -> Result<WhyOut, Fault> {
        let p = get(v, i.pull)?;
        v.as_system("what a policy says does not depend on who asks", |v| {
            let repo = change::repo(v, &p.repo)?;
            let mut out = Vec::new();
            let all = if p.state.is_finished() { vec![] } else { policies(v, &repo, &p.into)? };
            let t = if all.is_empty() { None } else { of_pull(v, &p)? };
            for l in all {
                let why_not = match &t {
                    Some(t) => why_not(v, &l, &p, t, untrusted(v, &p)?, About::Merge)?,
                    None => vec![],
                };
                out.push(Judged { policy: l.id, version: l.version, mode: l.limits.mode, why_not });
            }
            Ok(WhyOut { by_hand: p.by_hand, policies: out })
        })
    }
}

fn rule_id(id: &str) -> String {
    format!("unattended_policy:{id}")
}
/// These policies, for proposing them and for the page that lists all rules.
pub const RULES: rulebook::Kind = rulebook::Kind {
    name: "unattended_policy",
    ops: &[Set::NAME, Remove::NAME],
    about,
    set,
    now,
    copy: Some(copy),
    also: None,
};

fn read<T: serde::de::DeserializeOwned>(input: &Value) -> Result<T, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("This is not a policy for merging without a person: {e}.")))
}
fn about(v: &View, op: &str, input: &Value) -> Result<rulebook::About, Fault> {
    if op == Remove::NAME {
        let i: RemoveIn = read(input)?;
        let repo = code::ops::find(v, &i.repo)?;
        let old = current(v, &repo, i.id)?;
        let reads = rulebook::Reads { says: vec!["This rule ends.".into()], ..reads(&repo, &old.limits) };
        return Ok(rulebook::About { place: repo.scope(), rule: Some(rule_id(&old.id)), reads });
    }
    let i: SetIn = read(input)?;
    sensible(&i.policy)?;
    let repo = code::ops::find(v, &i.repo)?;
    let old = i.id.map(|id| current(v, &repo, id)).transpose()?;
    Ok(rulebook::About { place: repo.scope(), rule: old.map(|o| rule_id(&o.id)), reads: reads(&repo, &i.policy) })
}
fn set(tx: &mut Tx, op: &str, input: Value) -> Result<String, Fault> {
    if op == Remove::NAME {
        let i: RemoveIn = read(&input)?;
        let id = rule_id(&i.id);
        Remove::run(tx, i)?;
        return Ok(id);
    }
    Ok(rule_id(&Set::run(tx, read(&input)?)?.policy.id))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let (Some(repo), Some((_, id))) = (r.place.0.strip_prefix("repo:"), r.id.split_once(':')) else {
        return Ok(rulebook::Reads::default());
    };
    let Some(repo) = v.get::<Repo>(&repo.to_owned())? else { return Ok(rulebook::Reads::default()) };
    let policy = v.get::<Policy>(&(repo.id.clone(), id.to_owned()))?;
    Ok(policy.map(|p| reads(&repo, &p.limits)).unwrap_or_default())
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let (Some(repo), Some((_, id))) = (r.place.0.strip_prefix("repo:"), r.id.split_once(':')) else { return Ok(None) };
    let policy = v.get::<Policy>(&(repo.to_owned(), id.to_owned()))?;
    Ok(policy.map(|p| json!(SetIn { repo: to.into(), id: None, policy: p.limits, reason: String::new() })))
}
fn reads(repo: &Repo, l: &Limits) -> rulebook::Reads {
    let mut says = vec![match l.mode {
        Mode::On => "Changes within these limits merge with no person involved.".to_owned(),
        Mode::Report => "It only reports what would merge with no person involved.".to_owned(),
    }];
    says.push(match l.risk {
        Risk::Low => "Only changes with a low risk.".into(),
        Risk::Medium => "Only changes with a low or medium risk.".into(),
        Risk::High => "Changes of any risk.".into(),
    });
    says.extend(l.files.map(|n| format!("At most {n} files.")));
    says.extend(l.lines.map(|n| format!("At most {n} lines.")));
    says.extend(l.paths.iter().map(|p| format!("Only within {p}.")));
    says.extend(l.except.iter().map(|p| format!("Nothing in {p}.")));
    if !l.authors.is_empty() {
        says.push("Only pull requests by those it names.".into());
    }
    if !l.evidence.is_empty() {
        says.push("Evidence is needed.".into());
    }
    let days = l.record.days;
    says.extend(
        l.record.reverted.map(|n| format!("Not for an agent that had {n} changes taken back within {days} days.")),
    );
    says.extend(
        l.record.disliked.map(|n| {
            format!("Not for an agent whose work people would not have accepted {n} times within {days} days.")
        }),
    );
    if l.record.changed == ChangedAgent::Holds {
        says.push("It goes on for an agent that changed, until a person has looked at that.".into());
    }
    if l.allow_untrusted {
        says.push("What nobody with write access accepted can merge by itself.".into());
    }
    let title = format!("Merging without a person into {} of {}", l.pattern, repo.name);
    rulebook::Reads { title, says, address: format!("/code/{}/rules", repo.name) }
}
