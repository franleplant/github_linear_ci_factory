//! How claims stand on one version, from everything known about them (EV-2 to EV-11, EV-26). The
//! judgement is the rule in `rules::evidence`; this collects what it needs.

use crate::claims::{self, Known};
use crate::format::{Item, Kind, Report};
use crate::intake::{check_name, damaged, inputs_hash, links, load, sha};
use crate::links::{Change, Stage};
use crate::model::*;
use crate::statement::{self, Statement};
use crate::without::{Before, Without};
use kernel::*;
use objects::{Oid, Source};
use rules::evidence::{self as rule, Outcome, Settled, Standing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One result of a check, as it is shown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckShown")]
pub struct Shot {
    /// `batch.number`, which stays the same.
    pub id: String,
    pub check: String,
    pub tool: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(flatten)]
    pub item: Item,
    /// What this kind of check and its result can establish. It may still not count, see `why_not`.
    pub strength: Strength,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub says: Option<Statement>,
    pub source: Provenance,
    pub by: Author,
    pub at: u64,
    pub commit: Oid,
    /// It was made from the exact version shown, or from inputs shown to be the same (G6).
    pub current: bool,
    /// Current because its inputs are the same, though it ran on another version.
    pub same_inputs: bool,
    /// It was made from the files as they would be once this change is merged.
    pub together: bool,
    /// It describes the change's own version, and counts for the one the merge queue tested,
    /// because a run does not repeat it (MQ-2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carried: bool,
    /// It failed on these contents, and a retry within the limit passed.
    pub after_retry: bool,
    /// The same contents gave different results.
    pub inconsistent: bool,
    /// Every result on these contents, oldest first, when there were several.
    pub repeats: Vec<Repeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kept_for: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckRepeat")]
pub struct Repeat {
    pub id: String,
    pub ended: crate::format::Ended,
    pub retry: bool,
    pub at: u64,
}

/// Why evidence does not raise what is said about a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "WhyNotCounted")]
pub enum WhyNot {
    /// It describes another version.
    OutOfDate,
    Failed,
    Undecided,
    Inconsistent,
    /// Policy does not count a pass that took a retry.
    Retried,
    /// It was sent in, and policy does not name its source.
    Reported,
    /// Nothing ties the model to the code.
    ModelOnly,
    /// It is a review by someone who worked on the change.
    ByProducer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "MatchState")]
pub enum MatchState {
    Proposed,
    Accepted,
    /// It was accepted, and then the claim, the check or its reading changed.
    Reset,
}
/// A check that is linked to a claim, with its result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimSupport")]
pub struct Support {
    pub link: Match,
    pub state: MatchState,
    /// The accepted match comes from an earlier change.
    pub carried: bool,
    /// Absent when the check has given no result yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Shot>,
    /// It is about a model.
    pub model: bool,
    /// Something that ran ties the model to the code.
    pub tied: bool,
    pub counts: bool,
    /// Someone accepted this report against the claim.
    pub against: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not: Option<WhyNot>,
    /// What it says about the code as it was before the change. Absent as long as nobody knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub without: Option<Without>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ClaimExamined")]
pub struct Examined {
    #[serde(flatten)]
    pub vouch: Vouch,
    pub counts: bool,
    /// It describes the change's own version, and counts for the one the merge queue tested (MQ-2).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub carried: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not: Option<WhyNot>,
}

/// A claim with everything known about it on this version.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "JudgedClaim")]
pub struct Judged {
    pub claim: Known,
    pub state: State,
    pub standing: Shown,
    pub support: Vec<Support>,
    pub reviews: Vec<Examined>,
    /// Someone who worked on the change says that nothing shows it here, and why (FAC-12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_shown: Option<crate::model::Said>,
    /// All that supports it says the same without the change, and nobody accepted that this is enough.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub idle: bool,
    /// Its tests are being tried without the change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trying: bool,
    #[serde(skip)]
    pub(crate) rule: Kept,
}
/// The rule's own answer, for asking whether a policy is met.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Kept(pub Standing);

/// Everything on one version: what was run there and what is known from before.
pub struct Pool<'a> {
    pub change: &'a Change,
    pub tree: Oid,
    /// The files as they would be once merged.
    together: Option<Oid>,
    pub code: Box<dyn Source>,
    pub policy: Policy,
    pub batches: Vec<Loaded>,
    by_check: BTreeMap<String, Vec<(usize, usize)>>,
    /// Checks that the merge queue has done again. Only looked up for a change about to enter it.
    lasting: BTreeSet<String>,
    /// Only what lasts until the merge queue lands it counts.
    pub(crate) only_lasting: bool,
    /// What is known about the version before the change.
    pub(crate) before: Before,
}
pub struct Loaded {
    pub batch: Batch,
    pub report: Report,
    /// It describes the version shown in some way. [`Pool::is_current`] says it for each result.
    pub current: bool,
    /// It is about the change's own version.
    own: bool,
    /// It was made for this change or for its version, and not only by a check of the same name.
    pub mine: bool,
    /// It is about what the merge queue tests, or about inputs that are the same there.
    combined: bool,
}

/// How many earlier commits of a change are searched for evidence that is now out of date.
const COMMITS: usize = 50;
/// How many earlier results of one check are looked at.
const EARLIER: usize = 20;

impl<'a> Pool<'a> {
    pub fn open(v: &View, change: &'a Change) -> Result<Self, Fault> {
        let code = (links(v)?.code)(v, &change.repo)?;
        let tree = code.commit(change.head).map_err(damaged)?.tree;
        let policy = Policy::in_force(v, &change.repo)?;
        let mut found: BTreeMap<String, Batch> = BTreeMap::new();
        let together = change.together.map(|c| code.commit(c).map(|c| c.tree)).transpose().map_err(damaged)?;
        let together = together.filter(|t| *t != tree);
        for t in std::iter::once(tree).chain(together) {
            for b in v.by::<Batch>("tree", &(&change.repo, t.to_string()), None, usize::MAX)?.items {
                found.insert(b.id.clone(), b);
            }
        }
        let hidden: Vec<Oid> = change.base.into_iter().collect();
        for (c, _) in objects::walk::log(&&*code, &[change.head], &hidden, 0, COMMITS).map_err(damaged)? {
            for b in v.by::<Batch>("commit", &(&change.repo, c.to_string()), None, usize::MAX)?.items {
                found.insert(b.id.clone(), b);
            }
        }
        let mine: BTreeSet<String> = found.keys().cloned().collect();
        let mut checks = BTreeSet::new();
        for m in v.list::<Match>(&(&change.repo,), None, usize::MAX)?.items {
            checks.extend(m.tied_by);
            checks.insert(m.check);
        }
        for c in &checks {
            for s in v.list::<Seen>(&(&change.repo, c), None, EARLIER)?.items {
                if !found.contains_key(&s.batch)
                    && let Some(b) = v.get::<Batch>(&s.batch)?
                {
                    found.insert(b.id.clone(), b);
                }
            }
        }
        let before = Before::load(v, change, &*code, tree)?;
        let mut pool = Pool {
            before,
            change,
            tree,
            together,
            code,
            policy,
            batches: vec![],
            by_check: BTreeMap::new(),
            lasting: BTreeSet::new(),
            only_lasting: false,
        };
        let mut hashes: BTreeMap<(Oid, Vec<String>), String> = BTreeMap::new();
        for batch in found.into_values() {
            let mut about = |tree: Oid| -> Result<bool, Fault> {
                let same = batch.tree == tree;
                let now = match &batch.inputs {
                    Some(i) if !same => {
                        let of = (tree, i.paths.clone());
                        Some(match hashes.get(&of) {
                            Some(h) => h.clone(),
                            None => {
                                let h = inputs_hash(&&*pool.code, tree, &i.paths).map_err(damaged)?;
                                hashes.insert(of, h.clone());
                                h
                            }
                        })
                    }
                    _ => None,
                };
                let number = |h: &str| u64::from_str_radix(h.get(..16).unwrap_or(h), 16).ok();
                // The rule compares 64 bits, and all of them have to be the same besides.
                let then =
                    batch.inputs.as_ref().filter(|i| Some(&i.hash) == now.as_ref()).and_then(|i| number(&i.hash));
                Ok(rule::is_current(same, then, now.as_deref().and_then(number)))
            };
            let own = about(tree)?;
            // While it is proposed, only what ran on the merged files says something about them.
            let combined = match (change.stage, together) {
                (Stage::Tested, Some(t)) => about(t)?,
                (_, t) => own || Some(batch.tree) == t,
            };
            let report = load(v, &batch)?;
            let mine = mine.contains(&batch.id);
            pool.batches.push(Loaded { mine, batch, report, current: own || combined, own, combined });
        }
        pool.batches.sort_by_key(|l| l.batch.seq);
        for (b, l) in pool.batches.iter().enumerate() {
            for (n, i) in l.report.items.iter().enumerate() {
                pool.by_check.entry(check_name(&l.report, &i.name)).or_default().push((b, n));
            }
        }
        if change.stage == Stage::Entering {
            // A check lasts if any step known to give it is one that the queue has done.
            let mut known: BTreeMap<(&str, &str), bool> = BTreeMap::new();
            for l in &pool.batches {
                let Provenance::Run(m) = &l.batch.source else { continue };
                let lasts = match known.get(&(m.run.as_str(), m.step.as_str())) {
                    Some(k) => *k,
                    None => {
                        let k = (links(v)?.repeats_in_queue)(v, &m.run, &m.step)?;
                        known.insert((&m.run, &m.step), k);
                        k
                    }
                };
                if lasts {
                    pool.lasting.extend(l.report.items.iter().map(|i| check_name(&l.report, &i.name)));
                }
            }
        }
        Ok(pool)
    }
    /// A recording, or a picture, of the change's own version. It carries over into the merge queue.
    fn carries(&self, b: usize, n: usize) -> bool {
        let l = &self.batches[b];
        l.own && l.report.items[n].recording.is_some()
    }
    /// Whether one result describes what is being judged (G6, EV-9, MQ-2).
    pub fn is_current(&self, b: usize, n: usize) -> bool {
        let l = &self.batches[b];
        match self.change.stage {
            Stage::Tested => rule::current_in_queue(!self.carries(b, n), l.own, l.combined),
            _ if self.only_lasting && !self.carries(b, n) => {
                l.current && self.lasting.contains(&check_name(&l.report, &l.report.items[n].name))
            }
            _ => l.current,
        }
    }
    /// Checks of these claims that support them now and will not once the merge queue tests the
    /// change.
    pub(crate) fn passing(&self, claims: &[Judged]) -> BTreeSet<String> {
        let all = claims.iter().flat_map(|c| &c.support).filter(|s| s.counts).filter_map(|s| s.result.as_ref());
        all.filter(|r| r.item.recording.is_none() && !self.lasting.contains(&r.check))
            .map(|r| r.check.clone())
            .collect()
    }
    /// What is judged is a version that the merge queue tested, with other files than the change has.
    fn is_combined(&self) -> bool {
        self.change.stage == Stage::Tested && self.together.is_some()
    }
    pub fn checks(&self) -> impl Iterator<Item = &String> {
        self.by_check.keys()
    }

    /// What a check says about the version shown, or said last. What we ran and what each sender
    /// reports are apart, so that nobody outside can spoil or repair a result of ours. So is what was
    /// said about the change as it would be once merged, which is not a repeat on the same contents.
    pub fn results(&self, check: &str) -> objects::Result<Vec<Result1>> {
        type Said<'a> = (bool, &'a str, bool);
        let mut groups: BTreeMap<Said<'_>, Vec<(usize, usize)>> = BTreeMap::new();
        for (b, n) in self.by_check.get(check).into_iter().flatten() {
            let batch = &self.batches[*b].batch;
            let sender = if batch.ours() { "" } else { batch.by.member.as_str() };
            groups.entry((!batch.ours(), sender, Some(batch.tree) == self.together)).or_default().push((*b, *n));
        }
        let mut out = Vec::new();
        for all in groups.into_values() {
            let current: Vec<_> = all.iter().copied().filter(|(b, n)| self.is_current(*b, *n)).collect();
            // With nothing current, the last one is shown for what it is.
            let same = if current.is_empty() {
                let last = all.last().map(|(b, _)| self.batches[*b].batch.tree);
                all.into_iter().filter(|(b, _)| Some(self.batches[*b].batch.tree) == last).collect()
            } else {
                current
            };
            out.extend(self.settle(check, &same)?);
        }
        Ok(out)
    }
    /// One result as it is shown, settled with others on its own contents.
    pub fn shot(&self, batch: &str, id: &str, check: &str) -> Result<Option<Shot>, Fault> {
        let Some(at) = self.batches.iter().position(|l| l.batch.id == batch) else { return Ok(None) };
        let (ours, by) = (self.batches[at].batch.ours(), &self.batches[at].batch.by.member);
        let tree = self.batches[at].batch.tree;
        let alike = |b: &Batch| b.tree == tree && b.ours() == ours && (ours || b.by.member == *by);
        let all: Vec<(usize, usize)> = self.by_check.get(check).into_iter().flatten().copied().collect();
        let same: Vec<_> = all.iter().copied().filter(|(b, _)| alike(&self.batches[*b].batch)).collect();
        let Some(mut settled) = self.settle(check, &same).map_err(damaged)? else { return Ok(None) };
        if settled.shot.id != id {
            // This very result, with what the others make of it.
            let this: Vec<_> =
                same.into_iter().filter(|(b, n)| format!("{}.{n}", self.batches[*b].batch.id) == id).collect();
            let Some(own) = self.settle(check, &this).map_err(damaged)? else { return Ok(None) };
            let of = settled.shot;
            settled.shot =
                Shot { after_retry: of.after_retry, inconsistent: of.inconsistent, repeats: of.repeats, ..own.shot };
        }
        Ok(Some(settled.shot))
    }
    fn settle(&self, check: &str, same: &[(usize, usize)]) -> objects::Result<Option<Result1>> {
        let mut settled = Settled::Open;
        let mut shown = None;
        let mut repeats = Vec::new();
        for (b, n) in same {
            let l = &self.batches[*b];
            let i = &l.report.items[*n];
            let (level, outcome) = i.established(l.report.recognised);
            settled = settled.then(outcome, l.batch.retry());
            repeats.push(Repeat {
                id: format!("{}.{n}", l.batch.id),
                ended: i.ended,
                retry: l.batch.retry(),
                at: l.batch.at,
            });
            // The last that says something, or else the last.
            if outcome != Outcome::Undecided || shown.is_none_or(|(_, _, o)| o == Outcome::Undecided) {
                shown = Some(((*b, *n), level, outcome));
            }
        }
        let Some(((b, n), level, _)) = shown else { return Ok(None) };
        let l = &self.batches[b];
        let item = &l.report.items[n];
        let current = self.is_current(b, n);
        let elsewhere = Some(l.batch.tree) != self.together;
        if repeats.len() < 2 {
            repeats.clear();
        }
        let shot = Shot {
            id: format!("{}.{n}", l.batch.id),
            check: check.to_owned(),
            tool: l.report.tool.clone(),
            version: l.report.version.clone(),
            item: item.clone(),
            strength: level.into(),
            says: statement::of(&&*self.code, l.batch.tree, item)?,
            source: l.batch.source.clone(),
            by: l.batch.by.clone(),
            at: l.batch.at,
            commit: l.batch.commit,
            current,
            same_inputs: current && l.batch.tree != self.tree && elsewhere,
            together: !elsewhere,
            carried: self.is_combined() && current && l.batch.tree == self.tree,
            after_retry: settled == Settled::PassedAfterRetry,
            inconsistent: settled == Settled::Inconsistent,
            repeats,
            kept_for: l.batch.kept_for.clone(),
        };
        let outcome = settled.outcome(self.policy.settings.retries_count);
        let trusted = self.policy.trusts(&l.batch);
        Ok(Some(Result1 { shot, level, outcome, settled, tree: l.batch.tree, batch: l.batch.id.clone(), trusted }))
    }
}
/// A check's settled result, with what the rule wants to know.
pub struct Result1 {
    pub shot: Shot,
    pub level: rule::Level,
    pub outcome: Outcome,
    settled: Settled,
    tree: Oid,
    batch: String,
    trusted: bool,
}
impl Result1 {
    fn ours(&self) -> bool {
        matches!(self.shot.source, Provenance::Run(_))
    }
}

/// What a reviewer accepts about a match, as a hash: change any part of it, and it is no longer
/// accepted. A check whose statement cannot be found is only accepted for the version it ran on.
pub fn accepts(claim: &str, m: &Match, r: Option<(&Shot, Oid)>) -> String {
    let says = match r {
        Some((Shot { says: Some(s), .. }, _)) => format!("says {}", s.text),
        Some((_, tree)) => format!("on {tree}"),
        None => "nothing".into(),
    };
    let ties = m.tied_by.join("\n");
    sha(&[claim, &m.check, &says, &m.reading, if m.model { "model" } else { "code" }, &ties])
}
/// The same for a match and what its check says now.
pub fn accepts_now(pool: &Pool, claim: &str, m: &Match) -> Result<(String, Option<Shot>), Fault> {
    let results = pool.results(&m.check).map_err(damaged)?;
    let r = results.into_iter().next();
    Ok((accepts(claim, m, r.as_ref().map(|r| (&r.shot, r.tree))), r.map(|r| r.shot)))
}

/// Languages in which one writes a model. A result about it is about the code itself only once a
/// reviewer has agreed. A run that says so itself settles it.
fn is_about_a_model(m: &Match, shot: &Shot, accepted: bool) -> bool {
    let prover = shot.item.kind == Kind::TheoremProver || m.check.starts_with("TLC/");
    let says = matches!(&shot.source, Provenance::Run(made) if made.model);
    m.model || says || (prover && !accepted)
}

/// How one claim stands.
pub fn judge(v: &View, pool: &Pool, claim: Known) -> Result<Judged, Fault> {
    let repo = &pool.change.repo;
    let state = claims::state(v, repo, &claim.id)?;
    let producers = &pool.change.producers;
    let mut all = Standing::default();
    let mut support = Vec::new();
    let matches = v.list::<Match>(&(repo, &claim.id), None, usize::MAX)?.items;
    let mut found = Vec::new();
    for m in matches {
        let results = pool.results(&m.check).map_err(damaged)?;
        found.push((m, results));
    }
    let passes =
        |rs: &[Result1]| rs.iter().any(|r| r.shot.current && (r.ours() || r.trusted) && r.outcome == Outcome::Pass);
    let ran_against_model =
        found.iter().any(|(_, rs)| passes(rs) && rs.iter().any(|r| r.shot.item.kind == Kind::ModelBasedTest));
    let against: BTreeSet<String> =
        v.list::<Against>(&(repo, &claim.id), None, usize::MAX)?.items.into_iter().map(|a| a.batch).collect();
    for (m, results) in found {
        let mut tied = ran_against_model;
        for t in &m.tied_by {
            tied |= passes(&pool.results(t).map_err(damaged)?);
        }
        let same_change = |a: &Accepted| a.on.as_deref() == Some(pool.change.subject.as_str());
        // Whoever joins in after accepting, makes or changes an agent that did, or sponsors it, is no longer
        // independent of this change.
        let lapsed = match m.accepted.as_ref().filter(|a| same_change(a)) {
            Some(a) => producers.contains(&a.by.member) || claims::related(v, &a.by.member, producers)?,
            None => false,
        };
        // Something that always holds in the repository has to pass before as well.
        let of_change = !matches!(claim.from, Basis::Repository { .. });
        let mut one = |r: Option<Result1>| -> Result<(), Fault> {
            let without = match &r {
                Some(r) if of_change && r.shot.current && r.shot.item.recording.is_none() => {
                    pool.before.of(&*pool.code, &m.check, &r.shot.item, r.tree)?
                }
                _ => None,
            };
            let now = accepts(&claim.text, &m, r.as_ref().map(|r| (&r.shot, r.tree)));
            // Whoever accepted a match did so on the change's own version, and that is a review.
            let own = pool.is_combined().then(|| accepts(&claim.text, &m, r.as_ref().map(|r| (&r.shot, pool.tree))));
            let holds = |a: &&Accepted| !lapsed && (a.of == now || Some(&a.of) == own.as_ref());
            let accepted = m.accepted.as_ref().filter(holds);
            let model = r.as_ref().map_or(m.model, |r| is_about_a_model(&m, &r.shot, accepted.is_some()));
            // Naming a source as accepted accepts what it says against a claim as well (EV-5). Otherwise
            // its passes would count and its failures would not.
            let is_against = r.as_ref().is_some_and(|r| {
                against.contains(&r.batch) || (r.trusted && r.shot.current && r.outcome == Outcome::Fail)
            });
            let e = r.as_ref().map(|r| rule::Evidence {
                level: r.level,
                outcome: r.outcome,
                current: r.shot.current,
                ours: r.ours(),
                source_accepted: r.trusted,
                model,
                tied,
                by_producer: false,
                matched: accepted.is_some(),
                against: is_against,
            });
            if let Some(e) = e {
                all = all.and(e);
            }
            support.push(Support {
                state: match (&m.accepted, accepted) {
                    (_, Some(_)) => MatchState::Accepted,
                    (Some(_), None) => MatchState::Reset,
                    _ => MatchState::Proposed,
                },
                carried: accepted.is_some_and(|a| !same_change(a)),
                model,
                tied,
                counts: e.is_some_and(rule::Evidence::counts),
                against: is_against,
                why_not: r.as_ref().and_then(|r| why_not(e, r.settled)),
                result: r.map(|r| r.shot),
                link: m.clone(),
                without,
            });
            Ok(())
        };
        if results.is_empty() {
            one(None)?;
        }
        for r in results {
            one(Some(r))?;
        }
    }
    let words = sha(&[&claim.text]);
    let mut vouches = v.list::<Vouch>(&(repo, &claim.id), None, usize::MAX)?.items;
    vouches.sort_by_key(|x| x.said.at);
    // What someone said last is what they say.
    let last: BTreeMap<String, Vouch> = vouches.into_iter().map(|x| (x.said.by.member.clone(), x)).collect();
    let mut reviews = Vec::new();
    for vouch in last.into_values() {
        let by_producer = producers.contains(&vouch.said.by.member);
        let e = rule::Evidence {
            level: rule::Level::Reviewed,
            outcome: if vouch.holds { Outcome::Pass } else { Outcome::Fail },
            current: rule::is_current(vouch.tree == pool.tree, None, None) && vouch.of == words,
            ours: true,
            source_accepted: false,
            model: false,
            tied: false,
            by_producer,
            matched: !by_producer,
            against: false,
        };
        all = all.and(e);
        let why_not = if by_producer { Some(WhyNot::ByProducer) } else { why_not(Some(e), Settled::Open) };
        let carried = pool.is_combined() && e.current;
        reviews.push(Examined { counts: e.supports(), carried, why_not, vouch });
    }
    // The strongest that counts first, then what speaks against it, then the rest.
    support.sort_by_key(|s| {
        let strength = s.result.as_ref().map(|r| r.strength);
        let failed = s.why_not == Some(WhyNot::Failed);
        (std::cmp::Reverse((failed, s.counts, strength)), s.link.check.clone())
    });
    let not_shown = crate::owed::not_shown(v, &pool.change.subject, &claim.id)?;
    let standing: Shown = all.into();
    let mut rests = support.iter().filter(|s| s.counts).peekable();
    let idle = standing.supported
        && !standing.matched
        && rests.peek().is_some()
        && rests.all(|s| s.without == Some(Without::Passes))
        && !reviews.iter().any(|r: &Examined| r.counts);
    let trying = pool.before.going && support.iter().any(|s| s.counts && s.without.is_none());
    Ok(Judged { claim, state, standing, support, reviews, not_shown, idle, trying, rule: Kept(all) })
}
fn why_not(e: Option<rule::Evidence>, settled: Settled) -> Option<WhyNot> {
    let e = e?;
    if e.counts() {
        return None;
    }
    Some(match (settled, e.outcome) {
        _ if !e.current => WhyNot::OutOfDate,
        (Settled::Inconsistent, _) => WhyNot::Inconsistent,
        (Settled::PassedAfterRetry, Outcome::Undecided) => WhyNot::Retried,
        (_, Outcome::Fail) => WhyNot::Failed,
        (_, Outcome::Undecided) => WhyNot::Undecided,
        _ if !e.ours && !e.source_accepted => WhyNot::Reported,
        _ => WhyNot::ModelOnly,
    })
}

/// How many claims of a change come from tickets that the reader may not see. Only the number is told.
pub fn hidden(v: &View, c: &Change, paths: &[String]) -> Result<u32, Fault> {
    let count = |v: &View| -> Result<usize, Fault> {
        let mut n = 0;
        for k in claims::of_change(v, c, paths)? {
            n += usize::from(claims::state(v, &c.repo, &k.id)?.withdrawn.is_none());
        }
        Ok(n)
    };
    let all = v.as_system("only how many there are is shown", |v| count(v))?;
    Ok(all.saturating_sub(count(v)?) as u32)
}

/// Where a change stands, in a sentence or a few (EV-2). `hidden` is how many more claims it has that
/// the reader may not see.
pub fn summary(claims: &[Judged], hidden: u32) -> String {
    let said = |c: &Judged| Said {
        failing: c.standing.failing,
        supported: c.standing.supported,
        matched: c.standing.matched,
        disputed: c.state.disputed.is_some(),
        idle: c.idle,
    };
    let said = claims.iter().map(said).collect::<Vec<_>>();
    match (said.len(), hidden) {
        (_, 0) => sentence(&said),
        (0, n) => beyond(n),
        (_, n) => format!("{} {}", sentence(&said), beyond(n)),
    }
}
fn beyond(hidden: u32) -> String {
    match hidden {
        1 => "1 claim comes from a ticket that you cannot see, so ask someone who can how it stands.".into(),
        n => format!("{n} claims come from tickets that you cannot see, so ask someone who can how they stand."),
    }
}
/// What the sentence needs to know of a claim.
#[derive(Clone, Copy, Debug)]
struct Said {
    failing: bool,
    supported: bool,
    matched: bool,
    disputed: bool,
    idle: bool,
}
fn sentence(claims: &[Said]) -> String {
    let n = claims.len();
    if n == 0 {
        return "This change makes no claims, so nothing says what it should do or whether it does.".into();
    }
    let count = |f: &dyn Fn(&Said) -> bool| claims.iter().filter(|c| f(c)).count();
    let failing = count(&|c| c.failing);
    let supported = count(&|c| c.supported);
    let unmatched = count(&|c| c.supported && !c.matched);
    let asserted = n - supported - failing;
    let is = |k: usize| if k == 1 { "is" } else { "are" };
    let noun = if n == 1 { "claim" } else { "claims" };
    let mut out = String::new();
    if failing > 0 {
        out += &format!("{failing} of {n} {noun} {} failing on this version. ", is(failing));
    }
    match supported {
        0 if failing == n => {}
        0 if n == 1 => out += "The claim is not supported on this version. ",
        0 if failing == 0 => out += &format!("None of the {n} {noun} is supported on this version. "),
        0 => {}
        _ => {
            out += &match (supported == n, n) {
                (true, 1) => "The claim is supported on this version".to_owned(),
                (true, _) => format!("All {n} claims are supported on this version"),
                _ => format!("{supported} of {n} {noun} {} supported on this version", is(supported)),
            };
            out += &match unmatched {
                0 => ". ".to_owned(),
                k if k == supported && k == 1 => ", with a match not yet reviewed. ".into(),
                k if k == supported => ", with matches not yet reviewed. ".into(),
                1 => ", 1 of them with a match not yet reviewed. ".into(),
                k => format!(", {k} of them with matches not yet reviewed. "),
            };
        }
    }
    let idle = count(&|c| c.idle);
    if idle > 0 {
        out += &format!("{idle} {} shown only by what passes without the change too. ", is(idle));
    }
    if asserted > 0 && (supported > 0 || failing > 0) {
        out += &format!("{asserted} {} only asserted. ", is(asserted));
    }
    let disputed = count(&|c| c.disputed);
    if disputed > 0 {
        out += &format!("{disputed} {} disputed. ", is(disputed));
    }
    out.trim_end().to_owned()
}

/// How the claims of a change stand, the ones that need attention first.
pub fn of(v: &View, pool: &Pool, paths: &[String]) -> Result<Vec<Judged>, Fault> {
    let mut out = Vec::new();
    for c in claims::of_change(v, pool.change, paths)? {
        let j = judge(v, pool, c)?;
        if j.state.withdrawn.is_none() {
            out.push(j);
        }
    }
    out.sort_by_key(|j| (std::cmp::Reverse(j.standing.failing), j.standing.supported));
    Ok(out)
}
/// The paths a change touches.
pub fn paths(pool: &Pool) -> Result<Vec<String>, Fault> {
    let base = pool.change.base.map(|b| pool.code.commit(b).map(|c| c.tree)).transpose().map_err(damaged)?;
    let all = objects::diff::trees(&&*pool.code, base, Some(pool.tree)).map_err(damaged)?;
    Ok(all.into_iter().map(|c| c.path).collect())
}

/// Evidence or claims changed. Tells the pull requests and tickets that depend on them, and notes
/// how the claims stand on the main branch. With a `tree`, only what may concern that version.
pub fn changed(tx: &mut Tx, repo: &str, tree: Option<Oid>) -> Result<(), Fault> {
    tx.as_system("consequences for work the actor may not see", |tx| {
        let l = links(tx)?;
        let open = (l.open)(tx, repo)?;
        let mut tickets = BTreeSet::new();
        for on in &open {
            tickets.extend((l.criteria)(tx, on)?.into_iter().map(|c| c.ticket));
        }
        let merged = tx.list::<Unfinished>(&(repo,), None, usize::MAX)?.items;
        tickets.extend(merged.iter().flat_map(|u| u.tickets.iter().cloned()));
        tell_tickets(tx, tickets)?;
        for u in merged {
            let mut finished = true;
            for t in &u.tickets {
                finished &= (l.counting)(tx, t)?.is_none_or(|c| !c.changes.contains(&u.on));
            }
            if finished {
                tx.remove(&u)?;
            }
        }
        claims::settle_supplied(tx, repo)?;
        for on in open {
            (l.touched)(tx, &on)?;
        }
        let r = (l.repository)(tx, repo)?;
        let on_main = match (r.head, tree) {
            (Some(head), Some(t)) => (l.code)(tx, repo)?.commit(head).map_err(damaged)?.tree == t,
            (head, None) => head.is_some(),
            _ => false,
        };
        // Other versions matter for a check that names its inputs, so follow those too.
        let named = match tree {
            Some(t) if !on_main => tx
                .by::<Batch>("tree", &(repo, t.to_string()), None, usize::MAX)?
                .items
                .iter()
                .any(|b| b.inputs.is_some()),
            _ => false,
        };
        if on_main || named { main_moved(tx, repo) } else { Ok(()) }
    })
}
/// The pull request `on` changed. `tickets` are those it closes and those it closed before.
pub fn moved(tx: &mut Tx, repo: &str, on: &str, merged: bool, tickets: BTreeSet<String>) -> Result<(), Fault> {
    let left = tell_tickets(tx, tickets)?;
    if merged && !left.is_empty() {
        tx.put(&Unfinished { repo: repo.into(), on: on.into(), tickets: left })?;
    }
    Ok(())
}
/// What was shown before a ticket was reopened no longer counts for it.
pub fn reopened(tx: &mut Tx, ticket: String) -> Result<(), Fault> {
    tell_tickets(tx, BTreeSet::from([ticket])).map(|_| ())
}
/// Tells tickets which of their criteria are supported. One pull request that shows it is enough,
/// whatever the others that close the same ticket say. Returns the tickets that are not finished.
fn tell_tickets(tx: &mut Tx, tickets: BTreeSet<String>) -> Result<Vec<String>, Fault> {
    let l = links(tx)?;
    let mut left = Vec::new();
    let mut said: BTreeMap<(String, String), (bool, bool)> = BTreeMap::new();
    let mut asked: BTreeMap<String, Vec<Known>> = BTreeMap::new();
    for ticket in tickets {
        let Some(c) = (l.counting)(tx, &ticket)? else { continue };
        for c in &c.criteria {
            said.insert((ticket.clone(), c.id.clone()), (false, false));
        }
        if !c.criteria.is_empty() {
            for on in c.changes {
                let claims = c.criteria.iter().map(|c| claims::of_ticket(&c.ticket, &c.id, c.text.clone()));
                asked.entry(on).or_default().extend(claims);
            }
        }
        left.push(ticket);
    }
    for (on, claims) in asked {
        let Some(change) = (l.change)(tx, &on)? else { continue };
        let pool = Pool::open(tx, &change)?;
        for c in claims {
            let Basis::Ticket { ticket, criterion } = c.from.clone() else { continue };
            let s = judge(tx, &pool, c)?.standing;
            let one = said.entry((ticket, criterion)).or_default();
            *one = (one.0 || s.supported, one.1 || (s.supported && s.matched));
        }
    }
    for ((ticket, criterion), (supported, accepted)) in said {
        (l.supported)(tx, &ticket, &criterion, supported, accepted)?;
    }
    Ok(left)
}
/// The version of the main branch as something to look at by itself.
pub fn main(v: &View, repo: &str) -> Result<Option<Change>, Fault> {
    let r = (links(v)?.repository)(v, repo)?;
    Ok(r.head.map(|head| Change {
        subject: format!("repo:{}", r.id),
        repo: r.id,
        base: Some(head),
        head,
        target: Some(head),
        together: None,
        stage: crate::links::Stage::Proposed,
        producers: vec![],
        open: false,
    }))
}
/// Notes how each of the repository's claims stands on the main branch, if that changed (EV-23).
pub fn main_moved(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    let Some(change) = main(tx, repo)? else { return Ok(()) };
    let standing: Vec<Claim> = tx.list::<Claim>(&(repo,), None, usize::MAX)?.items;
    if standing.iter().all(|c| c.on().is_some()) {
        return Ok(());
    }
    let pool = Pool::open(tx, &change)?;
    let mut judged = Vec::new();
    for c in standing.into_iter().filter(|c| c.on().is_none()) {
        let j = judge(tx, &pool, Known::from(c))?;
        if j.state.withdrawn.is_none() {
            judged.push(j);
        }
    }
    for (claim, now) in judged.iter().map(|j| (j.claim.id.clone(), j.standing)) {
        let last = tx.list::<Point>(&(repo, &claim), None, 1)?.items.into_iter().next();
        let before = last.map(|p| p.standing);
        if before == Some(now) {
            continue;
        }
        let p = Point {
            repo: repo.into(),
            claim: claim.clone(),
            seq: tx.seq(),
            at: tx.now(),
            commit: change.head,
            standing: now,
        };
        tx.put(&p)?;
        let weaker = before.is_some_and(|b| {
            (now.failing && !b.failing) || (b.supported && !now.supported) || now.strength < b.strength
        });
        let e = StandingChanged { repo: repo.into(), claim: claim.clone(), before, after: now, weaker };
        tx.emit(&Scope::repo(repo), &format!("claim:{claim}"), &e)?;
    }
    crate::overview::note(tx, repo, &judged)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The number that the sentence gives for something, or none if it does not speak of it.
    fn told(s: &str, of: &str, all: usize) -> usize {
        let Some(part) = s.split(". ").find(|p| p.contains(of) && !p.contains("not supported")) else { return 0 };
        match part.split(' ').next().unwrap() {
            "None" => 0,
            "The" | "All" => all,
            n => n.parse().unwrap(),
        }
    }

    /// Every way for up to four claims to stand.
    #[test]
    fn the_sentence_counts_every_claim_once() {
        let kinds = [(true, false, false), (false, true, true), (false, true, false), (false, false, false)];
        for n in 1..=4_u32 {
            for code in 0..8_usize.pow(n) {
                let claims: Vec<Said> = (0..n)
                    .map(|i| code / 8_usize.pow(i) % 8)
                    .map(|k| (kinds[k % 4], k >= 4))
                    .map(|((failing, supported, matched), disputed)| Said {
                        failing,
                        supported,
                        matched,
                        disputed,
                        idle: supported && !matched && disputed,
                    })
                    .collect();
                let s = sentence(&claims);
                let n = claims.len();
                let count = |f: fn(&Said) -> bool| claims.iter().filter(|c| f(c)).count();
                let (failing, supported) = (count(|c| c.failing), count(|c| c.supported));
                assert_eq!(told(&s, "failing", n), failing, "{s}");
                assert_eq!(told(&s, "supported", n), supported, "{s}");
                let asserted = n - failing - supported;
                // When all of them are only asserted, it says that none is supported instead.
                assert_eq!(told(&s, "only asserted", n), if asserted == n { 0 } else { asserted }, "{s}");
                assert_eq!(told(&s, "disputed", n), count(|c| c.disputed), "{s}");
                assert_eq!(told(&s, "without the change", n), count(|c| c.idle), "{s}");
                assert_eq!(s.contains("not yet reviewed"), count(|c| c.supported && !c.matched) > 0, "{s}");
                assert_ne!(s, "", "{claims:?}");
            }
        }
        assert!(sentence(&[]).contains("no claims"));
        let bare = Said { failing: false, supported: false, matched: false, disputed: false, idle: false };
        assert_eq!(sentence(&[bare]), "The claim is not supported on this version.");
    }
}
