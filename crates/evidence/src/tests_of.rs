//! The tests that a change brings along, by what they said on its version. Whoever made the change
//! need not have linked them to a claim, and often nobody has.

use crate::change::{FileChange, Piece, pieces};
use crate::critical::{is_check, last, may_be_check};
use crate::format::{Ended, Item, Kind};
use crate::intake::check_name;
use crate::model::*;
use crate::source::{What, is_test_file};
use crate::standing::{Judged, Loaded, Pool};
use crate::without::Without;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// The most that are listed.
const MOST: usize = 100;

/// A test that a change adds or alters, and what it said (EV-13, EV-19).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChangeTest {
    /// Its result, as evidence by its identifier.
    pub evidence: String,
    /// The tool and what it calls the test, for linking it to a claim.
    pub check: String,
    /// What it is called in the code. Absent if the program named only the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    pub ended: Ended,
    /// The change adds it. Otherwise it alters it.
    pub new: bool,
    /// What it says on the code from before the change, if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub without: Option<Without>,
    /// The claims it is linked to.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub claims: Vec<String>,
}

/// Whether a result that names no test is about this file: by its path, or for Go by its folder.
fn is_file(check: &str, path: &str) -> bool {
    let folder = path.rsplit_once('/').map(|(f, _)| f);
    check == path || (path.ends_with("_test.go") && folder.is_some_and(|f| check.ends_with(&format!("/{f}"))))
}

/// Each test of a change with the result that says how it ended. It is of this version, and from us or
/// from someone whose word counts here.
fn found<'a>(pool: &'a Pool, files: &[FileChange]) -> Vec<(&'a Loaded, usize, &'a Item, Piece, bool)> {
    let counts = |l: &&Loaded| l.current && (l.batch.ours() || pool.policy.trusts(&l.batch));
    let is_test = |k| matches!(k, Kind::Test | Kind::PropertyTest | Kind::ModelBasedTest | Kind::Simulation);
    let ran: Vec<(&Loaded, usize, &Item)> = pool
        .batches
        .iter()
        .filter(counts)
        .flat_map(|l| l.report.items.iter().enumerate().map(move |(n, i)| (l, n, i)))
        .filter(|(_, _, i)| is_test(i.kind) && i.recording.is_none())
        .collect();
    let mut out = Vec::new();
    for f in files.iter().filter(|f| f.stays) {
        let mut some = false;
        let here = pieces(f);
        for p in here.iter().filter(|p| p.what == Some(What::Test)) {
            // The newest result comes last.
            let sure = ran.iter().rev().find(|(_, _, i)| is_check(p, &i.name));
            // Without a file in its name, it is this one only if no other test is called the same.
            let only = || {
                let alike = |i: &Item| p.name.as_deref() == Some(last(&i.name));
                let it = ran.iter().rev().find(|(_, _, i)| may_be_check(p, &i.name))?;
                ran.iter().all(|(_, _, i)| i.name == it.2.name || !alike(i)).then_some(it)
            };
            if let Some((l, n, i)) = sure.or_else(only) {
                some = true;
                out.push((*l, *n, *i, p.clone(), true));
            }
        }
        if !some
            && is_test_file(&f.path)
            && let Some((l, n, i)) = ran.iter().rev().find(|(_, _, i)| is_file(&i.name, &f.path))
            && let Some(p) = here.first()
        {
            out.push((*l, *n, *i, p.clone(), false));
        }
    }
    out
}

pub(crate) fn change(pool: &Pool, files: &[FileChange], claims: &[Judged]) -> Result<Vec<ChangeTest>, Fault> {
    let mut out = Vec::new();
    for (l, n, i, p, named) in found(pool, files) {
        let check = check_name(&l.report, &i.name);
        let of_file = files.iter().find(|f| f.path == p.path);
        let whole = p.removed == 0 && p.added > p.to.saturating_sub(p.from);
        out.push(ChangeTest {
            evidence: format!("{}.{n}", l.batch.id),
            without: pool.before.of(&*pool.code, &check, i, l.batch.tree)?,
            claims: claims
                .iter()
                .filter(|c| c.support.iter().any(|s| s.link.check == check))
                .map(|c| c.claim.id.clone())
                .collect(),
            check,
            path: p.path.clone(),
            line: named.then_some(p.from),
            new: if named { whole } else { of_file.is_some_and(|f| f.before.is_none()) },
            name: p.name.filter(|_| named),
            ended: i.ended,
        });
    }
    out.sort_by_key(|t| (t.ended == Ended::Passed, t.ended == Ended::Undecided, t.path.clone(), t.line));
    out.dedup_by(|a, b| a.check == b.check && a.path == b.path);
    out.truncate(MOST);
    Ok(out)
}

/// The steps of our runs that ran tests of this change, for trying them without it.
pub(crate) fn steps(pool: &Pool, files: &[FileChange]) -> Result<BTreeSet<(bool, String, String)>, Fault> {
    let mut out = BTreeSet::new();
    // Tests that stand between the code go with the code.
    for (l, _, i, ..) in found(pool, files).into_iter().filter(|(.., p, _)| is_test_file(&p.path)) {
        if let Provenance::Run(m) = &l.batch.source {
            let known = pool.before.of(&*pool.code, &check_name(&l.report, &i.name), i, l.batch.tree)?.is_some();
            out.insert((known, m.run.clone(), m.step.clone()));
        }
    }
    Ok(out)
}
