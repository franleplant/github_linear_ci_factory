//! Results of checks, by the exact contents they ran on (G1).

use crate::model::{CheckReported, Repo};
use kernel::{Fault, Record, Scope, Tx, View};
use objects::Oid;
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
/// its own: a result someone sends in is evidence and not a check.
pub fn report(tx: &mut Tx, repo: &Repo, tree: Oid, check: &str, passed: bool, run: &str) -> Result<(), Fault> {
    let r = CheckResult { repo: repo.id.clone(), tree, check: check.into(), passed, run: run.into(), at: tx.now() };
    tx.as_system("the run reports, and not a member", |tx| tx.put(&r))?;
    let e = CheckReported { repo: repo.id.clone(), check: check.into(), tree, passed };
    tx.emit(&repo.scope(), &format!("check:{}/{tree}/{check}", repo.id), &e)
}

/// Which of these checks have not passed on exactly these contents.
pub fn not_passed(v: &View, repo: &Repo, tree: Oid, checks: &[String]) -> Result<Vec<String>, Fault> {
    let mut out = Vec::new();
    for c in checks {
        let r = v.get::<CheckResult>(&(repo.id.clone(), tree.to_string(), c.clone()))?;
        if !r.is_some_and(|r| r.passed) {
            out.push(c.clone());
        }
    }
    Ok(out)
}
