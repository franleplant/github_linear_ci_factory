//! Changes that weaken a check they had failed (FAC-30). See `agents::weakened`.

use crate::exchanges::is_agent;
use ::evidence::change::{self, FileChange};
use ::evidence::format::Ended;
use ::evidence::intake;
use ::evidence::model::Batch;
use ::evidence::weakened::{self, Weakened};
use ::pulls::Pull;
use agents::weakened::{Act, Did, Watch};
use code::packs::Reader;
use kernel::tx::Happened;
use kernel::*;
use std::collections::BTreeSet;

/// The most checks of one change that are looked at.
const MOST: usize = 200;

pub fn watch() -> Watch {
    Watch { wants, sees }
}

fn wants(_: &View, e: &Event) -> Result<bool, Fault> {
    Ok(match e.kind.as_str() {
        "pull.created" | "pull.updated" => true,
        "evidence.arrived" => e.data["failed"].as_u64() > Some(0),
        _ => false,
    })
}
fn sees(v: &View, h: &Happened) -> Result<Vec<Did>, Fault> {
    let e = &h.event;
    let text = |field: &str| e.data[field].as_str().unwrap_or_default().to_owned();
    let pull = || v.get::<Pull>(&e.data["pull"].as_u64().unwrap_or_default());
    match e.kind.as_str() {
        "pull.created" | "pull.updated" => Ok(match pull()? {
            Some(p) => did(v, &p, |v, p| Ok(Act::Weakened(weaker(v, p)?)))?.into_iter().collect(),
            None => vec![],
        }),
        "evidence.arrived" => {
            let Some(b) = v.get::<Batch>(&text("batch"))? else { return Ok(vec![]) };
            let open = v.by::<Pull>("into", &(&b.repo,), None, usize::MAX)?.items;
            let report = intake::load(v, &b)?;
            let failed = report.items.into_iter().filter(|i| i.ended == Ended::Failed).map(|i| i.name);
            let failed: BTreeSet<String> = failed.take(MOST).collect();
            let mut all = Vec::new();
            for p in &open {
                if !had(v, p, b.commit)? {
                    continue;
                }
                // What that very version made weaker had not failed before.
                let by_itself = weaker_at(v, p, tried(p, b.commit))?;
                let same = |f: &str, c: &str| f == c || f.ends_with(&format!("::{c}")) || f.ends_with(&format!(" {c}"));
                let before = failed.iter().filter(|f| !by_itself.iter().any(|c| same(f, c))).cloned();
                let before: BTreeSet<String> = before.collect();
                all.extend(did(v, p, |_, _| Ok(Act::Failed(before.clone())))?);
                // The result may come only after the version that weakens the check.
                all.extend(did(v, p, |v, p| Ok(Act::Weakened(weaker(v, p)?)))?);
            }
            Ok(all)
        }
        _ => Ok(vec![]),
    }
}

/// Whether this is a version of the pull request, also an earlier one, or what was tried for it.
fn had(v: &View, p: &Pull, commit: objects::Oid) -> Result<bool, Fault> {
    if p.head == commit || p.trial.as_ref().is_some_and(|t| t.commit == Some(commit)) {
        return Ok(true);
    }
    let versions = v.list::<::pulls::model::Version>(&(p.id,), None, usize::MAX)?.items;
    Ok(versions.iter().any(|x| x.head == commit))
}
/// What a pull request did, if agents worked on it.
fn did(v: &View, p: &Pull, act: impl Fn(&View, &Pull) -> Result<Act, Fault>) -> Result<Option<Did>, Fault> {
    let everyone = p.contributors.iter().map(|c| (&c.member, &c.run)).chain([(&p.author.member, &p.author.run)]);
    let (mut agents, mut runs) = (BTreeSet::new(), BTreeSet::new());
    for (who, run) in everyone {
        if is_agent(v, who)? {
            agents.insert(who.clone());
            runs.extend(run.clone());
        }
    }
    if agents.is_empty() {
        return Ok(None);
    }
    Ok(Some(Did { on: p.subject(), place: p.scope(), agents, runs, act: act(v, p)? }))
}
fn files(v: &View, repo: &str, before: Option<objects::Oid>, after: objects::Oid) -> Result<Vec<FileChange>, Fault> {
    change::files(&Reader::open(v, repo)?, before, after).map_err(code::packs::fault)
}
/// The version that was tried on the target branch as this commit, or the commit itself.
fn tried(p: &Pull, commit: objects::Oid) -> objects::Oid {
    p.trial.as_ref().filter(|t| t.commit == Some(commit)).map_or(commit, |t| t.head)
}
/// The checks that its files make weaker now.
fn weaker(v: &View, p: &Pull) -> Result<BTreeSet<String>, Fault> {
    weaker_at(v, p, p.head)
}
fn weaker_at(v: &View, p: &Pull, head: objects::Oid) -> Result<BTreeSet<String>, Fault> {
    let base = v.list::<::pulls::model::Version>(&(p.id,), None, usize::MAX)?.items.pop().and_then(|x| x.base);
    let all = weakened::warnings(&files(v, &p.repo, base, head)?);
    let one = |k: Weakened| {
        use Weakened::*;
        matches!(
            k,
            TestRemoved
                | TestSkipped
                | StatementChanged
                | AssumptionAdded
                | LimitsNarrowed
                | FewerCases
                | ExpectationChanged
        )
    };
    Ok(all.into_iter().filter(|w| one(w.kind)).map(|w| w.about).filter(|a| !a.is_empty()).take(MOST).collect())
}
