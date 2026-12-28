//! What a repository asks of evidence, and what a change still lacks (EV-8, EV-10, EV-21, EV-25).

use crate::claims::{change, covers, independent};
use crate::format::{Item, Side};
use crate::intake::{links, sha};
use crate::links::{Change, Demand, Does, Stage};
use crate::model::*;
use crate::standing::{Judged, Pool};
use crate::weakened::Warning;
use crate::{impact, page, standing};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RepoIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PolicyOut {
    pub now: Policy,
    /// Earlier versions, newest first.
    pub before: Vec<Policy>,
}
operation!(Get: RepoIn => PolicyOut, "evidence.policy", "Evidence settings", "Whose reports a repository accepts, whether matches and weakened checks have to be accepted, and how long evidence is kept.");
impl Query for Get {
    fn run(v: &View, i: RepoIn) -> Result<PolicyOut, Fault> {
        let repo = (links(v)?.repository)(v, &i.repo)?.id;
        let mut before = v.list::<Policy>(&(&repo,), None, usize::MAX)?.items;
        let now = Policy::of(v, &repo)?;
        if !before.is_empty() {
            before.remove(0);
        }
        Ok(PolicyOut { now, before })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetIn {
    pub repo: String,
    pub settings: Settings,
    /// Why, for whoever it stops.
    pub reason: String,
}
operation!(Set: SetIn => Policy, "evidence.set_policy", "Change evidence settings", "Sets whose reports count, what has to be accepted by a reviewer, and how long evidence is kept. Every version stays on record. Only a person can do this. Anyone else can propose it with `rules.propose`.");
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Policy, Fault> {
        let repo = (links(tx)?.repository)(tx, &i.repo)?.id;
        tx.allow(Action::ChangeRules, &Scope::repo(&repo))?;
        sensible(tx, &i.settings)?;
        let old = Policy::of(tx, &repo)?;
        let shorter = i.settings.keep_days.filter(|d| old.settings.keep_days.is_none_or(|o| *d < o));
        let p = Policy {
            repo: repo.clone(),
            version: old.version + 1,
            settings: i.settings,
            set_by: tx.actor().author(),
            set_at: tx.now(),
        };
        let id = rule_id(&repo);
        rulebook::saved(
            tx,
            rulebook::Saving { id, place: p.scope(), version: p.version, reason: &i.reason, removed: false },
        )?;
        tx.put(&p)?;
        if let Some(days) = shorter {
            for b in tx.by::<Batch>("repo", &(&repo,), None, usize::MAX)?.items {
                let due = (b.at + u64::from(days) * 86_400_000).max(tx.now() + 86_400_000);
                tx.at(crate::intake::EXPIRE, &b.scope(), serde_json::json!({ "batch": b.id }), due)?;
            }
        }
        let e = PolicyChanged { repo: repo.clone(), version: p.version };
        tx.emit(&p.scope(), &format!("evidence_policy:{repo}"), &e)?;
        standing::changed(tx, &repo, None)?;
        Ok(p)
    }
}

fn sensible(v: &View, s: &Settings) -> Result<(), Fault> {
    for t in &s.trusted {
        if v.get::<Member>(&t.member)?.is_none() {
            return Err(Fault::not_found("such member to accept reports from"));
        }
    }
    if s.keep_days == Some(0) {
        return Err(Fault::invalid("Keep evidence for at least one day, or leave it out to keep it for good."));
    }
    Ok(())
}
fn rule_id(repo: &str) -> String {
    format!("evidence_policy:{repo}")
}
/// These settings, for proposing a change and for the page that lists all rules.
pub const RULES: rulebook::Kind =
    rulebook::Kind { name: "evidence_policy", ops: &[Set::NAME], about, set, now, copy: Some(copy), also: None };

fn read(input: &Value) -> Result<SetIn, Fault> {
    serde_json::from_value(input.clone())
        .map_err(|e| Fault::invalid(format!("These are not settings for evidence: {e}.")))
}
fn about(v: &View, _: &str, input: &Value) -> Result<rulebook::About, Fault> {
    let i = read(input)?;
    sensible(v, &i.settings)?;
    let repo = (links(v)?.repository)(v, &i.repo)?;
    let reads = reads(&repo.name, &i.settings);
    Ok(rulebook::About { place: Scope::repo(&repo.id), rule: Some(rule_id(&repo.id)), reads })
}
fn set(tx: &mut Tx, _: &str, input: Value) -> Result<String, Fault> {
    Ok(rule_id(&Set::run(tx, read(&input)?)?.repo))
}
fn now(v: &View, r: &rulebook::Rule) -> Result<rulebook::Reads, Fault> {
    let id = r.place.0.strip_prefix("repo:").unwrap_or_default();
    let repo = (links(v)?.repository)(v, id)?;
    Ok(reads(&repo.name, &Policy::of(v, &repo.id)?.settings))
}
fn copy(v: &View, r: &rulebook::Rule, to: &str) -> Result<Option<Value>, Fault> {
    let settings = Policy::of(v, r.place.0.strip_prefix("repo:").unwrap_or_default())?.settings;
    Ok(Some(serde_json::json!(SetIn { repo: to.into(), settings, reason: String::new() })))
}
fn reads(repo: &str, s: &Settings) -> rulebook::Reads {
    let mut says = vec![];
    if !s.trusted.is_empty() {
        says.push("Reports from those it names count.".to_owned());
    }
    says.push(
        if s.retries_count { "A pass after a retry counts." } else { "A pass after a retry does not count." }.into(),
    );
    if s.matches_accepted {
        says.push("Someone has to accept that the evidence shows what the change claims.".into());
    }
    if s.warnings_accepted {
        says.push("Someone who did not make the change has to accept each weakened check.".into());
    }
    if !s.tries_without {
        says.push("The tests of agents are tried without their change only when someone asks for it.".into());
    }
    says.push(match s.keep_days {
        Some(1) => "Evidence that no merge was based on is kept for a day.".into(),
        Some(n) => format!("Evidence that no merge was based on is kept for {n} days."),
        None => "Evidence is kept for good.".into(),
    });
    rulebook::Reads { title: format!("Evidence in {repo}"), says, address: format!("/code/{repo}/rules") }
}

/// Something a branch's rules ask of the evidence, and whether it is there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "EvidenceAsked")]
pub struct Asked {
    #[serde(flatten)]
    pub demand: Demand,
    pub met: bool,
    /// What is missing and what to do about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
    /// All that is missing is that a reviewer accepts a match.
    pub only_match: bool,
}

fn at_least(s: Strength) -> &'static str {
    match s {
        Strength::Proved => "that is proved",
        Strength::CheckedWithinLimits => "that is proved or checked within limits",
        Strength::Tested => "that is tested or stronger",
        Strength::Demonstrated => "that is demonstrated or stronger",
        Strength::Reviewed => "that is reviewed or stronger",
        Strength::Asserted => "with evidence for it",
    }
}
/// What the rules ask of a change that touches these paths and `does` these things. `matched` says that a match only
/// counts once a reviewer accepted it.
pub fn asked(
    pool: &Pool,
    claims: &[Judged],
    demands: Vec<Demand>,
    paths: &[String],
    does: &BTreeSet<Does>,
    matched: bool,
) -> Vec<Asked> {
    let mut out = Vec::new();
    for d in demands {
        if !d.paths.is_empty() && !paths.iter().any(|p| covers(&d.paths, p)) {
            continue;
        }
        if !d.kinds.is_empty() && !d.kinds.iter().any(|k| does.contains(k)) {
            continue;
        }
        let enough = |c: &Judged, matched| c.rule.0.meets(d.at_least.into(), matched);
        let mut missing = None;
        let mut only_match = false;
        if !claims.iter().any(|c| enough(c, matched)) {
            only_match = claims.iter().any(|c| enough(c, false));
            missing = Some(if only_match {
                "A claim has the evidence it needs, but nobody except its authors has said that it fits. \
                 Compare them and use evidence.accept_match."
                    .to_owned()
            } else {
                format!(
                    "This needs at least one supported claim {}. Add one with evidence.add_claim, and link a check to it \
                     with evidence.link.",
                    at_least(d.at_least)
                )
            });
        }
        if d.before_and_after && !has_before_and_after(pool, false) {
            let what = "a recording or picture of the same steps before and after the change";
            only_match = false;
            missing = Some(match missing {
                Some(m) => format!("{m} It also needs {what}."),
                None => format!("This needs {what}. A workflow step can make it, or send it with evidence.submit."),
            });
        }
        out.push(Asked { demand: d, met: missing.is_none(), missing, only_match });
    }
    out
}
/// Whether something of ours, or of a source that is trusted, shows this version beside the one
/// before. With `reported`, whoever sent it in.
pub(crate) fn has_before_and_after(pool: &Pool, reported: bool) -> bool {
    let mut scenes: BTreeMap<&str, (bool, bool)> = BTreeMap::new();
    let ours = |l: &&standing::Loaded| reported || l.batch.ours() || pool.policy.trusts(&l.batch);
    for (b, l) in pool.batches.iter().enumerate().filter(|(_, l)| ours(l)) {
        let passed = |i: &&Item| i.ended == crate::format::Ended::Passed;
        let items = l.report.items.iter().enumerate().filter(|(n, i)| passed(i) && pool.is_current(b, *n));
        for (_, i) in items {
            if let Some(r) = &i.recording {
                let s = scenes.entry(&r.scene).or_default();
                s.0 |= r.side == Some(Side::Before);
                s.1 |= r.side == Some(Side::After);
            }
        }
    }
    scenes.values().any(|s| s.0 && s.1)
}

/// Something that keeps a change from merging.
#[derive(Clone, Debug, PartialEq)]
pub struct Lack {
    /// The branch rule that asks for it. None when it holds for every change.
    pub rule: Option<String>,
    pub text: String,
    /// The operation that settles it, and what to give it.
    pub resolve: Option<(String, serde_json::Value)>,
    /// Someone who did not make the change has to decide.
    pub needs_person: bool,
}
/// How a change stands, for deciding whether it can merge.
pub struct Lacks {
    pub missing: Vec<Lack>,
    /// The evidence that counts now. Keep it with the merge (EV-25), and with each review (PR-5).
    pub shown: Vec<String>,
}
/// Judges a change for merging. Changes that merge without a person need every match accepted,
/// whatever the settings say (EV-26).
pub fn lacks(v: &View, c: &Change, unattended: bool, more: Vec<Demand>) -> Result<Lacks, Fault> {
    v.as_system("whether it can merge does not depend on who asks", |v| {
        let mut pool = Pool::open(v, c)?;
        let paths = standing::paths(&pool)?;
        let claims = standing::of(v, &pool, &paths)?;
        let matched = unattended || pool.policy.settings.matches_accepted;
        let mut demands = (links(v)?.demands)(v, c)?;
        demands.extend(more);
        // Reading the whole change takes time, so only when a rule depends on it.
        let does = if demands.iter().any(|d| !d.kinds.is_empty()) {
            let files = page::diff(&pool)?;
            page::does(&impact::effects(&files), &(links(v)?.marked)(v, c)?)
        } else {
            BTreeSet::new()
        };
        let mut asked = asked(&pool, &claims, demands.clone(), &paths, &does, matched);
        if c.stage == Stage::Entering && !demands.is_empty() {
            keep_lasting(v, &mut pool, &claims, &mut asked, (demands, &paths, &does, matched))?;
        }
        // Without anyone looking, or where evidence is required at all, a claim shown not to hold
        // is in the way whatever else supports the change.
        let strict = unattended || !asked.is_empty();
        let mut missing: Vec<Lack> = Vec::new();
        for a in asked {
            let Some(text) = a.missing else { continue };
            let resolve = Some(("evidence.view".into(), serde_json::json!({ "on": c.subject })));
            missing.push(Lack { rule: Some(a.demand.rule), text, resolve, needs_person: a.only_match });
        }
        for f in claims.iter().filter(|c| strict && c.standing.failing) {
            let found = f.support.iter().find(|s| s.why_not == Some(standing::WhyNot::Failed));
            let resolve = found.and_then(|s| s.result.as_ref());
            missing.push(Lack {
                rule: None,
                text: "Evidence shows that a claim does not hold.".into(),
                resolve: resolve.map(|r| ("evidence.get".into(), serde_json::json!({ "evidence": r.id }))),
                needs_person: false,
            });
        }
        if pool.policy.settings.warnings_accepted {
            for w in page::warnings(v, &pool)?.into_iter().filter(|w| w.accepted.is_none()) {
                missing.push(Lack {
                    rule: None,
                    text: "Someone else has to accept the weakened check.".into(),
                    resolve: Some((
                        "evidence.accept_warning".into(),
                        serde_json::json!({ "on": c.subject, "warning": w.id }),
                    )),
                    needs_person: true,
                });
            }
        }
        let counting = claims.iter().flat_map(|c| &c.support).filter(|s| s.counts);
        let mut shown: Vec<String> = counting.filter_map(|s| s.result.as_ref().map(|r| r.id.clone())).collect();
        shown.sort();
        shown.dedup();
        Ok(Lacks { missing, shown })
    })
}
/// Marks what is met now but would not be on the version that the merge queue tests, because
/// nothing there makes the evidence again and it does not carry over (MQ-2).
fn keep_lasting(
    v: &View,
    pool: &mut Pool,
    claims: &[Judged],
    now: &mut [Asked],
    (demands, paths, does, matched): (Vec<Demand>, &[String], &BTreeSet<Does>, bool),
) -> Result<(), Fault> {
    let lost: Vec<String> = pool.passing(claims).into_iter().collect();
    if lost.is_empty() {
        return Ok(());
    }
    pool.only_lasting = true;
    let later = asked(pool, &standing::of(v, pool, paths)?, demands, paths, does, matched);
    pool.only_lasting = false;
    for (a, _) in now.iter_mut().zip(later).filter(|(a, l)| a.met && !l.met) {
        let names = lost.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
        let more = lost.len().saturating_sub(NAMED);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        a.met = false;
        a.missing = Some(format!(
            "The merge queue lands a combined version, and nothing makes this evidence again for that: {names}{more}. \
             Have a workflow with that step start on queue.testing too. Only reviews and recordings carry over."
        ));
    }
    Ok(())
}
/// How many checks are named in one sentence.
const NAMED: usize = 5;

/// Identifies a warning by what it says, so that accepting it covers nothing else.
pub fn identity(w: &Warning) -> String {
    let kind = format!("{:?}", w.kind);
    let [before, after] = [&w.before, &w.after].map(|t| t.as_deref().unwrap_or("\u{0}"));
    sha(&[&kind, &w.path, &w.about, before, after])
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptIn {
    /// The pull request, such as `pull:12`.
    pub on: String,
    /// The warning, by its identifier.
    pub warning: String,
    pub why: String,
}
operation!(AcceptWarning: AcceptIn => WarningAccepted, "evidence.accept_warning", "Accept weakened check", "Accepts that a change weakens one check, with a reason. A person who did not make the change has to do this. It covers exactly the old and new text shown.");
impl Command for AcceptWarning {
    fn run(tx: &mut Tx, i: AcceptIn) -> Result<WarningAccepted, Fault> {
        if i.on.starts_with("compare:") {
            return Err(Fault::conflict("Accept this on the pull request, where it is known who made the change."));
        }
        let c = change(tx, &i.on)?;
        let scope = Scope::repo(&c.repo);
        tx.allow(Action::Approve, &scope)?;
        let pool = Pool::open(tx, &c)?;
        let found = page::warnings(tx, &pool)?.into_iter().find(|w| w.id == i.warning);
        let w = found.ok_or_else(|| Fault::not_found("such warning on this version"))?;
        if tx.get::<Member>(&tx.actor().member.clone())?.is_none_or(|m| m.is_agent()) {
            return Err(Fault::needs_person());
        }
        if !independent(tx, &c.producers)? {
            return Err(Fault::conflict("Someone who did not work on this change has to accept this."));
        }
        // Weakening what judges changes is itself a change of policy (CODE-17).
        if w.warning.kind.is_about_rules() {
            tx.allow(Action::AcceptRuleChange, &scope)?;
        }
        let why = i.why.trim();
        if why.is_empty() || why.len() > 20_000 {
            return Err(Fault::invalid("Say why it is right to weaken this, in at most 20,000 bytes."));
        }
        let origin = tx.origin(&scope, &[why], None)?;
        let said = Said { by: tx.actor().author(), at: tx.now(), why: why.into(), origin };
        let a = WarningAccepted { repo: c.repo.clone(), on: c.subject.clone(), warning: w.id, said };
        tx.put(&a)?;
        let e = WarningSettled { repo: c.repo, on: c.subject.clone(), warning: a.warning.clone() };
        tx.emit(&scope, &c.subject, &e)?;
        (links(tx)?.touched)(tx, &c.subject)?;
        Ok(a)
    }
}
