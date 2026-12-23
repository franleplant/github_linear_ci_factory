//! Results of checks, by the exact contents they ran on (G1).

use crate::model::{BranchRule, CheckReported, Repo};
use kernel::{Fault, Record, Scope, Tx, View};
use objects::Oid;
use rules::branch::{AS_CHANGED, Source, result_counts};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What a check says about one exact version of all the files. It counts for every commit that has
/// those files, and for no other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckResult {
    pub repo: String,
    /// The identifier of the folder with everything in it: a commit's `tree`.
    pub tree: Oid,
    pub check: String,
    pub passed: bool,
    /// The run it comes from.
    pub run: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for CheckResult {
    const TABLE: &'static str = "check_result";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.tree.to_string(), self.check.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Records how a check that Plumbline ran has settled, replacing what it said about the same
/// contents before. The caller has applied the retry limit (MQ-5), and only calls this for runs of
/// its own: a result someone sends in goes to [`reported`].
pub fn report(tx: &mut Tx, repo: &Repo, tree: Oid, check: &str, passed: bool, run: &str) -> Result<(), Fault> {
    let r = CheckResult { repo: repo.id.clone(), tree, check: check.into(), passed, run: run.into(), at: tx.now() };
    tx.as_system("the run reports, and not a member", |tx| tx.put(&r))?;
    let e = CheckReported { repo: repo.id.clone(), check: check.into(), tree, passed };
    tx.emit(&repo.scope(), &format!("check:{}/{tree}/{check}", repo.id), &e)
}

/// What another service says about one exact version of all the files (CI-19). Kept apart from the
/// results of our own runs, and by who says it, so that nobody can speak for another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReportedResult {
    pub repo: String,
    pub tree: Oid,
    pub check: String,
    /// The member that the service signs in as.
    pub by: String,
    pub passed: bool,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for ReportedResult {
    const TABLE: &'static str = "reported_result";
    type Key = (String, String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.tree.to_string(), self.check.clone(), self.by.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
/// Records what the actor says about these contents, in place of what they said before.
pub fn reported(tx: &mut Tx, repo: &Repo, tree: Oid, check: &str, passed: bool) -> Result<(), Fault> {
    let by = tx.actor().member.clone();
    let r = ReportedResult { repo: repo.id.clone(), tree, check: check.into(), by, passed, at: tx.now() };
    tx.put(&r)?;
    // Under a name that says so, for those who only listen for names.
    let check = labelled(check);
    let e = CheckReported { repo: repo.id.clone(), check: check.clone(), tree, passed };
    tx.emit(&repo.scope(), &format!("check:{}/{tree}/{check}", repo.id), &e)
}
/// How a check that another service reports is named wherever its reporter is not shown.
pub fn labelled(check: &str) -> String {
    format!("{check}{REPORTED}")
}
const REPORTED: &str = " (reported)";
/// The name that the other service gave it, if it is one of those.
pub fn unlabelled(check: &str) -> Option<&str> {
    check.strip_suffix(REPORTED)
}
/// What the services that these rules name say about a labelled check on these contents.
pub fn said(
    v: &View,
    repo: &str,
    tree: Oid,
    rules: &[crate::model::Rule],
    check: &str,
) -> Result<Vec<Option<bool>>, Fault> {
    let named = rules.iter().flat_map(|r| &r.rule.reported).filter(|c| Some(&*c.check) == unlabelled(check));
    let mut all = Vec::new();
    for c in named {
        let r = v.get::<ReportedResult>(&(repo.to_owned(), tree.to_string(), c.check.clone(), c.by.clone()))?;
        all.push(r.map(|r| r.passed));
    }
    Ok(all)
}

/// The result that satisfies a check on exactly these contents. Where a person `accepted` that the
/// change defines it anew, what the new definition found will do (CODE-17).
pub fn passing(v: &View, repo: &Repo, tree: Oid, check: &str, accepted: bool) -> Result<Option<CheckResult>, Fault> {
    for (name, source) in
        [(check.to_owned(), Source::Run), (format!("{check}{AS_CHANGED}"), Source::Edited { accepted })]
    {
        let r = v.get::<CheckResult>(&(repo.id.clone(), tree.to_string(), name))?;
        if let Some(r) = r.filter(|r| result_counts(r.passed, source)) {
            return Ok(Some(r));
        }
    }
    Ok(None)
}
/// Which checks that a rule requires have not passed on exactly these contents. `accepted` as for
/// [`passing`].
pub fn not_passed(v: &View, repo: &Repo, tree: Oid, rule: &BranchRule, accepted: bool) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    for c in &rule.checks {
        if passing(v, repo, tree, c, accepted)?.is_none() {
            out.push(c.clone());
        }
    }
    for c in &rule.reported {
        let key = (repo.id.clone(), tree.to_string(), c.check.clone(), c.by.clone());
        let r = v.get::<ReportedResult>(&key)?;
        if !r.is_some_and(|r| result_counts(r.passed, Source::Reported { named: r.by == c.by })) {
            out.push(labelled(&c.check));
        }
    }
    Ok(out)
}
