//! The evidence view of a change, in the order of EV-1.

use crate::change::{self, FileChange, Piece};
use crate::claims::change;
use crate::critical::{self, Reason};
use crate::format::{Ended, Kind, Side};
use crate::impact::{self, Effect};
use crate::intake::{check_name, damaged, links};
use crate::links::{Affected, Change, Does, Marked};
use crate::measure::{self, Difference, Spread};
use crate::model::*;
use crate::policy::{self, Asked};
use crate::position::{Position, Stands, position};
use crate::revert::{self, Obstacle, Revert};
use crate::standing::{self, Judged, Pool};
use crate::tests_of::ChangeTest;
use crate::weakened::{self, Warning, Weakened};
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ViewIn {
    /// A pull request such as `pull:12`, `repo:NAME` for what is on its main branch, or
    /// `compare:REPOSITORY:BASE...HEAD` for any two versions.
    pub on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckWarning")]
pub struct WarningShown {
    pub id: String,
    #[serde(flatten)]
    pub warning: Warning,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted: Option<Said>,
}

/// The same thing before the change and after it (EV-14).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "BeforeAfter")]
pub struct Scene {
    pub name: String,
    pub kind: Kind,
    /// Evidence by its identifier. [`Page::captures`] holds what it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Capture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<Capture>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CapturedSide")]
pub struct Capture {
    pub evidence: String,
    /// The tool, and what it calls the recording. For linking it to a claim.
    pub check: String,
    pub recording: crate::format::Recording,
    pub commit: Oid,
    pub current: bool,
    pub reported: bool,
    pub at: u64,
}
/// A measurement against the base version (EV-17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Measurement {
    pub evidence: String,
    pub check: String,
    pub name: String,
    pub unit: String,
    pub more_is_better: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Spread>,
    pub after: Spread,
    pub difference: Difference,
    /// The middle of the new one over the middle of the old one, less one, in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub percent: Option<f64>,
    /// So that every repeat can be drawn.
    pub samples: Vec<f64>,
    pub base: Vec<f64>,
}

/// A piece of code that changed (EV-12, EV-13).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangedCode")]
pub struct Code {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its lines now. If it is gone, its lines before.
    pub from: u32,
    pub to: u32,
    pub changed: Vec<(u32, u32)>,
    pub added: u32,
    pub removed: u32,
    pub gone: bool,
    /// Why it is worth reading.
    pub reasons: Vec<Reason>,
    /// Checks that ran its changed lines, where the tool says which, and otherwise the name of the
    /// tool that measured it.
    pub ran_by: Vec<String>,
    /// The claims those checks are evidence for.
    pub claims: Vec<String>,
    /// Nothing says whether anything runs it.
    pub unknown: bool,
    /// The check that this piece itself is, if it ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
}
/// A piece to read here, with its text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CriticalPiece")]
pub struct Excerpt {
    #[serde(flatten)]
    pub code: Code,
    /// The old and new lines, one stretch after the other.
    pub lines: Vec<Line>,
    /// It is longer than what is shown.
    pub cut: bool,
    /// Who added it here, if a reader did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_by: Option<Said>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CodeLine")]
pub struct Line {
    /// Its number before the change. Absent for a new line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<u32>,
    pub text: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CriticalPart")]
pub struct Critical {
    pub shown: Vec<Excerpt>,
    pub lines_not_shown: u32,
    pub files_not_shown: u32,
    /// All other pieces, for adding one.
    pub others: Vec<Code>,
    /// What readers took away.
    pub hidden: Vec<Pick>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ChangeImpact")]
pub struct Impact {
    pub effects: Vec<Effect>,
    /// What stands in the way of taking it back: stored data, what was sent outside, and later
    /// changes, each found, not found, or not known. None of it says that taking it back is safe.
    pub obstacles: Vec<Obstacle>,
    /// The same in one word. `obstacles` says more.
    pub revert: Revert,
    /// Repositories, services and teams it is likely to affect.
    pub affected: Vec<Affected>,
}
/// Evidence that is linked to no claim, in one line each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "OtherEvidence")]
pub struct Other {
    pub id: String,
    pub check: String,
    pub kind: Kind,
    pub ended: Ended,
    pub strength: Strength,
    pub current: bool,
    pub reported: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Page {
    pub change: Change,
    /// One sentence about all of it, worked out from the evidence.
    pub summary: String,
    /// The same in numbers, and in fewer words.
    pub position: Position,
    pub warnings: Vec<WarningShown>,
    pub claims: Vec<Judged>,
    /// Claims of tickets that you cannot see. They count all the same.
    pub claims_not_shown: u32,
    pub scenes: Vec<Scene>,
    /// Why there is no recording from before and after, if someone who worked on it said so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub no_scenes: Option<Said>,
    pub measurements: Vec<Measurement>,
    pub critical: Critical,
    pub impact: Impact,
    /// What the branch's rules ask of the evidence.
    pub asked: Vec<Asked>,
    /// Tests that the change adds or alters, and that ran on this version, whether or not anyone
    /// linked them to a claim. Those that failed come first, and at most 100.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tests: Vec<ChangeTest>,
    /// Tests of this version are being tried on the code from before the change.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub trying: bool,
    /// Failed ones first, and at most 300.
    pub other: Vec<Other>,
    pub other_count: u32,
    pub files: u32,
    pub added: u32,
    pub removed: u32,
}
operation!(Show: ViewIn => Page, "evidence.view", "Evidence", "What a change claims and what shows that it holds: warnings, claims with their evidence, before and after, the code most worth reading, and what else it may affect.");
impl Query for Show {
    fn run(v: &View, i: ViewIn) -> Result<Page, Fault> {
        let c = change(v, &i.on)?;
        let pool = Pool::open(v, &c)?;
        let files = diff(&pool)?;
        let paths = standing::paths(&pool)?;
        let claims = standing::of(v, &pool, &paths)?;
        let hidden = standing::hidden(v, &c, &paths)?;
        let l = links(v)?;
        let effects = impact::effects(&files);
        let affected = {
            let mut a = (l.owners)(v, &c, &paths)?;
            a.extend((l.services)(v, &c, &paths)?);
            a.extend(crate::uses::affected(v, &c, &effects)?);
            a.sort();
            a.dedup();
            a
        };
        let linked: BTreeSet<&str> = claims.iter().flat_map(|c| &c.support).map(|s| s.link.check.as_str()).collect();
        let mut other = others(&pool, &linked);
        let other_count = other.len() as u32;
        other.truncate(300);
        let demands = (l.demands)(v, &c)?;
        let marked = (l.marked)(v, &c)?;
        let matched = pool.policy.settings.matches_accepted;
        let (added, removed) = files.iter().map(FileChange::size).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
        let warnings = warnings_of(v, &pool, &files)?;
        let open = warnings.iter().filter(|w| w.accepted.is_none()).count() as u32;
        let stands: Vec<Stands> = claims.iter().map(Stands::from).collect();
        Ok(Page {
            summary: standing::summary(&claims, hidden),
            position: position(&stands, hidden, open),
            warnings,
            scenes: scenes(&pool, &before(v, &pool)?, &linked),
            no_scenes: crate::owed::not_shown(v, &c.subject, "")?,
            measurements: measurements(v, &pool)?,
            critical: critical_code(v, &pool, &files, &marked, &claims)?,
            asked: policy::asked(&pool, &claims, demands, &paths, &does(&effects, &marked), matched),
            impact: Impact {
                obstacles: revert::obstacles(v, &pool, &files, &effects)?,
                revert: revert::in_a_word(&effects),
                effects,
                affected,
            },
            tests: crate::tests_of::change(&pool, &files, &claims)?,
            trying: pool.before.going,
            claims_not_shown: hidden,
            claims,
            other,
            other_count,
            files: files.len() as u32,
            added,
            removed,
            change: c,
        })
    }
}

pub fn diff(pool: &Pool) -> Result<Vec<FileChange>, Fault> {
    if pool.change.base == Some(pool.change.head) {
        return Ok(vec![]);
    }
    change::files(&&*pool.code, pool.change.base, pool.change.head).map_err(damaged)
}
pub fn warnings(v: &View, pool: &Pool) -> Result<Vec<WarningShown>, Fault> {
    warnings_of(v, pool, &diff(pool)?)
}
/// Evidence on the version before, for comparing.
fn before(v: &View, pool: &Pool) -> Result<Vec<(Batch, crate::format::Report)>, Fault> {
    let Some(base) = pool.change.base.filter(|b| *b != pool.change.head) else { return Ok(vec![]) };
    let tree = pool.code.commit(base).map_err(damaged)?.tree;
    let all = v.by::<Batch>("tree", &(&pool.change.repo, tree.to_string()), None, usize::MAX)?.items;
    all.into_iter().map(|b| Ok((b.clone(), crate::intake::load(v, &b)?))).collect()
}
fn warnings_of(v: &View, pool: &Pool, files: &[FileChange]) -> Result<Vec<WarningShown>, Fault> {
    let mut all = weakened::warnings(files);
    let said: Vec<String> = all.iter().map(|w| w.about.clone()).collect();
    all.extend(stopped(v, pool, &said.iter().map(String::as_str).collect::<Vec<_>>())?);
    let mut out = Vec::new();
    for warning in all {
        let id = policy::identity(&warning);
        let key = (pool.change.repo.clone(), pool.change.subject.clone(), id.clone());
        out.push(WarningShown { accepted: v.get::<WarningAccepted>(&key)?.map(|a| a.said), id, warning });
    }
    // Somebody already answered for these when setting them aside, so they are only shown.
    for (about, said) in (links(v)?.set_aside)(v, &pool.change.repo)? {
        let warning =
            Warning { kind: Weakened::TestSetAside, path: String::new(), line: None, about, before: None, after: None };
        out.push(WarningShown { id: policy::identity(&warning), warning, accepted: Some(said) });
    }
    Ok(out)
}
/// Checks that passed on the version before and no longer run, though their tool did. `said` is what
/// the code already shows as removed or skipped, which is not said twice.
pub(crate) fn stopped(v: &View, pool: &Pool, said: &[&str]) -> Result<Vec<Warning>, Fault> {
    // A check of ours that gave a result before and gives none now, though its tool ran.
    let ours = |l: &&standing::Loaded| l.current && l.batch.ours();
    let now: BTreeSet<&str> = pool
        .batches
        .iter()
        .filter(ours)
        .flat_map(|l| l.report.items.iter().filter(|i| i.ended != Ended::Undecided).map(|i| i.name.as_str()))
        .collect();
    let step = |b: &Batch| match &b.source {
        Provenance::Run(m) => Some((b.tool.clone(), m.step.clone())),
        Provenance::Reported { .. } => None,
    };
    let ran: BTreeSet<_> = pool.batches.iter().filter(ours).filter_map(|l| step(&l.batch)).collect();
    let mut gone = BTreeMap::new();
    for (b, r) in before(v, pool)? {
        if step(&b).is_some_and(|s| ran.contains(&s)) {
            for i in r.items.iter().filter(|i| i.ended == Ended::Passed && !now.contains(i.name.as_str())) {
                gone.insert(i.name.clone(), b.tool.clone());
            }
        }
    }
    gone.retain(|name, _| !said.iter().any(|s| !s.is_empty() && name.ends_with(s)));
    let missing = |about: String, before: String| Warning {
        kind: Weakened::CheckMissing,
        path: String::new(),
        line: None,
        about,
        before: Some(before),
        after: None,
    };
    if gone.len() > 10 {
        let names: Vec<&str> = gone.keys().map(String::as_str).collect();
        return Ok(vec![missing(format!("{} checks", gone.len()), names.join("\n"))]);
    }
    Ok(gone.into_iter().map(|(name, tool)| missing(name, tool)).collect())
}

/// Recordings of both sides. What this version was not filmed for, the version before it may have
/// been: there, the scene shows how things were. What a claim rests on comes first.
fn scenes(pool: &Pool, base: &[(Batch, crate::format::Report)], linked: &BTreeSet<&str>) -> Vec<Scene> {
    let mut by: BTreeMap<(String, String), Scene> = BTreeMap::new();
    for l in &pool.batches {
        for (n, i) in l.report.items.iter().enumerate() {
            let Some(r) = &i.recording else { continue };
            // What was filmed for another change says nothing about this one, unless a claim here rests on it.
            if !l.mine && !l.current && !linked.contains(check_name(&l.report, &i.name).as_str()) {
                continue;
            }
            let kind = serde_json::to_string(&i.kind).unwrap_or_default();
            let s = by.entry((r.scene.clone(), kind)).or_insert_with(|| Scene {
                name: r.scene.clone(),
                kind: i.kind,
                before: None,
                after: None,
            });
            let side = if r.side == Some(Side::Before) { &mut s.before } else { &mut s.after };
            let new = Capture {
                evidence: format!("{}.{n}", l.batch.id),
                check: crate::intake::check_name(&l.report, &i.name),
                recording: r.clone(),
                commit: l.batch.commit,
                current: l.current,
                reported: !l.batch.ours(),
                at: l.batch.at,
            };
            // Batches come oldest first. One of this version is better than a later one of another.
            if side.as_ref().is_none_or(|old| new.current || !old.current) {
                *side = Some(new);
            }
        }
    }
    for (b, r) in base {
        for (n, i) in r.items.iter().enumerate() {
            let Some(rec) = &i.recording else { continue };
            let kind = serde_json::to_string(&i.kind).unwrap_or_default();
            let Some(s) = by.get_mut(&(rec.scene.clone(), kind)) else { continue };
            if s.before.as_ref().is_none_or(|old| old.commit == b.commit) {
                s.before = Some(Capture {
                    evidence: format!("{}.{n}", b.id),
                    check: crate::intake::check_name(r, &i.name),
                    recording: rec.clone(),
                    commit: b.commit,
                    current: true,
                    reported: !b.ours(),
                    at: b.at,
                });
            }
        }
    }
    let mut all: Vec<Scene> = by.into_values().collect();
    all.sort_by_key(|s| {
        let rests = [&s.before, &s.after].into_iter().flatten().any(|c| linked.contains(c.check.as_str()));
        (!rests, s.before.is_none() || s.after.is_none(), s.name.clone())
    });
    all
}
fn measurements(v: &View, pool: &Pool) -> Result<Vec<Measurement>, Fault> {
    let mut old: BTreeMap<(String, String), Vec<f64>> = BTreeMap::new();
    for (_, r) in before(v, pool)? {
        for i in &r.items {
            for m in &i.measured {
                old.entry((crate::intake::check_name(&r, &i.name), m.name.clone())).or_default().extend(&m.samples);
            }
        }
    }
    let mut out: BTreeMap<(String, String), Measurement> = BTreeMap::new();
    for l in pool.batches.iter().filter(|l| l.current) {
        for (n, i) in l.report.items.iter().enumerate() {
            for m in &i.measured {
                let key = (crate::intake::check_name(&l.report, &i.name), m.name.clone());
                let base = if m.base.is_empty() { old.get(&key).cloned().unwrap_or_default() } else { m.base.clone() };
                let Some(after) = measure::spread(&m.samples) else { continue };
                let before = measure::spread(&base);
                out.insert(
                    key.clone(),
                    Measurement {
                        evidence: format!("{}.{n}", l.batch.id),
                        check: key.0,
                        name: m.name.clone(),
                        unit: m.unit.clone(),
                        more_is_better: m.more_is_better,
                        difference: measure::compare(&base, &m.samples, m.more_is_better),
                        percent: before.filter(|b| b.middle != 0.0).map(|b| (after.middle / b.middle - 1.0) * 100.0),
                        before,
                        after,
                        samples: m.samples.iter().copied().take(200).collect(),
                        base: base.into_iter().take(200).collect(),
                    },
                );
            }
        }
    }
    Ok(out.into_values().collect())
}

/// How many lines of one piece are shown at first.
const LINES: usize = 120;

/// What a change does, for rules that ask for evidence of some changes only (EV-21).
pub fn does(effects: &[impact::Effect], marked: &[Marked]) -> BTreeSet<Does> {
    let critical = (!marked.is_empty()).then_some(Does::CriticalCode);
    let all = effects.iter().map(|e| match e.affects {
        impact::Affects::PublicInterface => Does::PublicInterface,
        impact::Affects::StoredData => Does::StoredData,
        impact::Affects::Permissions => Does::Permissions,
        impact::Affects::Dependencies => Does::Dependencies,
        impact::Affects::Configuration => Does::Configuration,
        impact::Affects::Cost => Does::Cost,
    });
    all.chain(critical).collect()
}

fn critical_code(
    v: &View,
    pool: &Pool,
    files: &[FileChange],
    marked: &[Marked],
    claims: &[Judged],
) -> Result<Critical, Fault> {
    // What anyone could have sent in does not make code look covered.
    let current = || pool.batches.iter().filter(|l| l.current && (l.batch.ours() || pool.policy.trusts(&l.batch)));
    let covered: Vec<crate::format::Covered> = current()
        .flat_map(|l| {
            let tool = &l.report.tool;
            l.report.covered.iter().map(move |c| crate::format::Covered {
                test: Some(c.test.clone().unwrap_or_else(|| tool.clone())),
                ..c.clone()
            })
        })
        .collect();
    let by = critical::lines_run(&covered);
    // A proof or a test that ran is evidence itself, whether or not a tool measured its lines.
    let mut checks: BTreeMap<&str, Vec<(&crate::format::Report, &str)>> = BTreeMap::new();
    for l in current() {
        for i in l.report.items.iter().filter(|i| i.ended != Ended::Undecided) {
            checks.entry(critical::last(&i.name)).or_default().push((&l.report, &i.name));
        }
    }
    let is_check = |p: &Piece| {
        let named = checks.get(p.name.as_deref()?)?;
        named.iter().find(|(_, name)| critical::is_check(p, name)).map(|(r, name)| check_name(r, name))
    };
    let judged = critical::judge(
        files,
        marked,
        crate::usual::tenth(v, &pool.change.repo)?,
        &|p| match critical::ran_by(&by, p) {
            Some(r) if r.is_empty() && is_check(p).is_some() => None,
            r => r.map(|r| !r.is_empty()),
        },
    );
    let picks = v.list::<Pick>(&(&pool.change.repo, &pool.change.subject), None, usize::MAX)?.items;
    let pick = |p: &Piece| picks.iter().find(|x| x.path == p.path && x.name == p.name);
    let few: Vec<&Piece> = critical::few(&judged).into_iter().map(|j| &j.piece).collect();
    let mut out = Critical::default();
    let mut unseen = BTreeSet::new();
    for j in &judged {
        let p = &j.piece;
        let (ran, check) = (critical::ran_by(&by, p), is_check(p));
        let supports = |c: &&Judged| {
            c.support.iter().any(|s| {
                let name = s.link.check.split_once('/').map_or("", |x| x.1);
                check.as_ref() == Some(&s.link.check) || ran.iter().flatten().any(|r| r == name || *r == s.link.check)
            })
        };
        let mut code = Code {
            path: p.path.clone(),
            name: p.name.clone(),
            from: p.from,
            to: p.to,
            changed: p.changed.clone(),
            added: p.added,
            removed: p.removed,
            gone: p.gone,
            reasons: j.reasons.clone(),
            claims: claims.iter().filter(supports).map(|c| c.claim.id.clone()).collect(),
            unknown: ran.is_none(),
            ran_by: ran.unwrap_or_default().into_iter().collect(),
            check,
        };
        let picked = pick(p);
        if picked.map_or_else(|| few.contains(&p), |x| x.shown) {
            let added_by = picked.map(|x| x.said.clone());
            if let Some(s) = &added_by {
                code.reasons.push(Reason::Added(s.why.clone()));
            }
            let f = files.iter().find(|f| f.path == p.path);
            let (lines, cut) = f.map(|f| excerpt(f, p)).unwrap_or_default();
            out.shown.push(Excerpt { code, lines, cut, added_by });
        } else {
            out.lines_not_shown += p.added + p.removed;
            unseen.insert(p.path.clone());
            out.others.push(code);
        }
    }
    out.files_not_shown = unseen.len() as u32;
    out.hidden = picks.into_iter().filter(|p| !p.shown).collect();
    out.others.sort_by(|a, b| (&a.path, a.from).cmp(&(&b.path, b.from)));
    Ok(out)
}
/// A piece with what it was before, line by line.
fn excerpt(f: &FileChange, p: &Piece) -> (Vec<Line>, bool) {
    let old: Vec<&str> = f.before.as_deref().unwrap_or_default().lines().collect();
    let new: Vec<&str> = f.after.as_deref().unwrap_or_default().lines().collect();
    let line = |side: &[&str], n: u32| side.get(n as usize).copied().unwrap_or_default().to_owned();
    let mut out = Vec::new();
    if p.gone {
        for n in p.from.saturating_sub(1)..p.to {
            out.push(Line { before: Some(n + 1), after: None, text: line(&old, n) });
        }
    } else {
        let (from, to) = (p.from.saturating_sub(1), p.to);
        // How far the old numbers are from the new ones at this point.
        let mut shift: i64 = 0;
        let mut at = from;
        for h in &f.hunks {
            if h.after.end < from || (h.after.end == from && !h.after.is_empty()) {
                shift = i64::from(h.before.end) - i64::from(h.after.end);
                continue;
            }
            if h.after.start > to {
                break;
            }
            for n in at..h.after.start.max(at).min(to) {
                out.push(Line {
                    before: u32::try_from(i64::from(n) + shift + 1).ok(),
                    after: Some(n + 1),
                    text: line(&new, n),
                });
            }
            for n in h.before.clone() {
                out.push(Line { before: Some(n + 1), after: None, text: line(&old, n) });
            }
            for n in h.after.start.max(from)..h.after.end.min(to) {
                out.push(Line { before: None, after: Some(n + 1), text: line(&new, n) });
            }
            at = h.after.end.max(at);
            shift = i64::from(h.before.end) - i64::from(h.after.end);
        }
        for n in at..to {
            out.push(Line {
                before: u32::try_from(i64::from(n) + shift + 1).ok(),
                after: Some(n + 1),
                text: line(&new, n),
            });
        }
    }
    // The start says what it is. Then the changes, with a little around them.
    let cut = out.len() > LINES;
    if cut {
        let changed = |l: &Line| l.before.is_none() || l.after.is_none();
        let keep: Vec<bool> = (0..out.len())
            .map(|i| i < 3 || out[i.saturating_sub(3)..(i + 4).min(out.len())].iter().any(changed))
            .collect();
        let mut kept = keep.into_iter();
        out.retain(|_| kept.next() == Some(true));
        out.truncate(LINES);
    }
    (out, cut)
}
pub fn brief(b: &Batch, r: &crate::format::Report, n: usize, current: bool) -> Other {
    let i = &r.items[n];
    Other {
        id: format!("{}.{n}", b.id),
        check: crate::intake::check_name(r, &i.name),
        kind: i.kind,
        ended: i.ended,
        strength: i.established(r.recognised).0.into(),
        current,
        reported: !b.ours(),
    }
}
fn others(pool: &Pool, linked: &BTreeSet<&str>) -> Vec<Other> {
    let mut last: BTreeMap<(String, bool), Other> = BTreeMap::new();
    // What ran for another change says nothing about this one, and a failure there is not one here.
    for l in pool.batches.iter().filter(|l| l.mine || l.current) {
        for (n, i) in l.report.items.iter().enumerate() {
            let check = crate::intake::check_name(&l.report, &i.name);
            if linked.contains(check.as_str()) || i.recording.is_some() {
                continue;
            }
            let new = brief(&l.batch, &l.report, n, l.current);
            let old = last.get(&(check.clone(), new.reported));
            if old.is_none_or(|o| new.current || !o.current) {
                last.insert((check, new.reported), new);
            }
        }
    }
    let mut out: Vec<Other> = last.into_values().collect();
    out.sort_by_key(|o| (!o.current, o.ended == Ended::Passed, std::cmp::Reverse(o.strength)));
    out
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PickIn {
    pub on: String,
    pub path: String,
    #[serde(default)]
    pub name: Option<String>,
    /// False takes it away from the critical code.
    pub shown: bool,
    #[serde(default)]
    pub why: String,
}
operation!(PickCode: PickIn => Pick, "evidence.pick_code", "Add or remove critical code", "Adds a piece of a change to the code most worth reading, or takes one away. Everyone sees who did it and why.");
impl Command for PickCode {
    fn run(tx: &mut Tx, i: PickIn) -> Result<Pick, Fault> {
        let c = change(tx, &i.on)?;
        let scope = Scope::repo(&c.repo);
        tx.require(&scope, Level::Write)?;
        let pool = Pool::open(tx, &c)?;
        let pieces: Vec<Piece> = diff(&pool)?.iter().flat_map(change::pieces).collect();
        if !pieces.iter().any(|p| p.path == i.path && p.name == i.name) {
            return Err(Fault::not_found("such piece of changed code"));
        }
        let why = i.why.trim();
        if why.len() > 2000 {
            return Err(Fault::invalid("Give the reason in at most 2,000 bytes."));
        }
        let origin = tx.origin(&scope, &[why], None)?;
        let said = Said { by: tx.actor().author(), at: tx.now(), why: why.into(), origin };
        let p = Pick { repo: c.repo.clone(), on: c.subject.clone(), path: i.path, name: i.name, shown: i.shown, said };
        tx.put(&p)?;
        tx.emit(&scope, &c.subject, &Picked { repo: c.repo, on: c.subject.clone(), shown: i.shown })?;
        Ok(p)
    }
}
