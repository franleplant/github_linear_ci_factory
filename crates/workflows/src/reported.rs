//! Checks that another service runs, and reports here (CI-19). They are kept next to our own and never in
//! their place. Whether one counts for a branch is for the rules of that branch, which name who may report it.

use crate::in_code::Repositories;
use crate::model::*;
use crate::ops::operation;
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Report>()
}

/// The most results of one check that are kept, of the newest.
const RESULTS: usize = 50;

operation!(Report: ReportIn => Check, "checks.report", "Report a check", "For another service: says how its check went on one exact version. It is always shown as reported, and is required for a branch only if the branch's rules name it and you.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CheckReportIn")]
pub struct ReportIn {
    pub repo: String,
    /// The whole identifier of the commit that was checked.
    pub commit: String,
    /// What the check is called, such as `licenses`.
    pub name: String,
    pub state: Reported,
    /// Where to read more.
    #[serde(default)]
    pub link: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CheckReportState")]
pub enum Reported {
    Running,
    Passed,
    Failed,
}
impl Command for Report {
    fn run(tx: &mut Tx, i: ReportIn) -> Result<Check, Fault> {
        let place = Scope::repo(&i.repo);
        tx.require(&place, Level::Write)?;
        if tx.actor().run.is_some() {
            return Err(Fault::invalid(
                "A step of a workflow is a check of its own. Give it a name with `check` in the workflow.",
            ));
        }
        let name = i.name.trim();
        if name.is_empty() || name.len() > 100 || name.chars().any(char::is_control) {
            return Err(Fault::invalid("A check needs a name, of at most 100 characters."));
        }
        if i.link.as_ref().is_some_and(|l| l.len() > 2000 || !(l.starts_with("https://") || l.starts_with("http://"))) {
            return Err(Fault::invalid("The link has to start with https:// or http://."));
        }
        let code = tx.service::<Repositories>()?.0.clone();
        if code.between(tx, &i.repo, None, &i.commit)?.is_empty() {
            return Err(Fault::not_found("such version. Give the whole identifier of a commit that was pushed"));
        }
        let by = tx.actor().member.clone();
        let contents = Contents { repo: i.repo.clone(), commit: i.commit.clone() };
        let mut c = Check {
            contents,
            name: name.to_owned(),
            state: CheckState::Running,
            results: Vec::new(),
            workflow: None,
            run: None,
            reported_by: Some(by.clone()),
            link: i.link,
        };
        if let Some(before) = tx.get::<Check>(&c.key())? {
            c.results = before.results;
        }
        let passed = match i.state {
            Reported::Running => None,
            Reported::Passed => Some(true),
            Reported::Failed => Some(false),
        };
        if let Some(passed) = passed {
            c.state = if passed { CheckState::Passed } else { CheckState::Failed };
            let attempt = c.results.last().map_or(1, |r| r.attempt + 1);
            c.results.push(CheckResult { run: None, attempt, passed, at: tx.now() });
            let many = c.results.len().saturating_sub(RESULTS);
            c.results.drain(..many);
        }
        tx.put(&c)?;
        let e = CheckReceived { repo: i.repo, commit: i.commit, name: c.name.clone(), by, passed };
        tx.emit(&place, &format!("check:{}/{}/{} (reported)", e.repo, e.commit, e.name), &e)?;
        Ok(c)
    }
}
