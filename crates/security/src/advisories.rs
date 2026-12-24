//! What is said in public about a vulnerability: written beside the report, and published by a
//! person who manages the repository, now or in the moment in which the fix merges (CODE-20).

use crate::model::*;
use crate::ops::{ReportView, Which, find, operation, save, show};
use code::Repo;
use code::advice::{self, Advice, AdviceText, Affected, Withdrawn};
use kernel::tx::Page;
use kernel::*;
use packages::advisory::Severity;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Write>().command::<Publish>().command::<Hold>().command::<Withdraw>().query::<All>().query::<One>()
}
const LONGEST: usize = 50_000;

/// The advisory of a report as it is now, made public. `by` agreed to exactly the draft.
fn publish(tx: &mut Tx, mut r: Report, by: Author) -> Result<Report, Fault> {
    let Some(d) = r.draft.take() else { return Ok(r) };
    let old = match &r.advisory {
        Some(id) => tx.as_system("only to correct it", |tx| tx.get::<Advice>(id))?,
        None => None,
    };
    let now = tx.now();
    let mut commits: Vec<String> = r.fixed.iter().map(|f| f.commit.clone()).collect();
    commits.dedup();
    let a = Advice {
        id: old.as_ref().map_or_else(|| tx.new_id(), |o| o.id.clone()),
        repo: r.repo.clone(),
        text: d.text,
        by,
        at: old.as_ref().map_or(now, |o| o.at),
        changed_at: old.is_some().then_some(now),
        credit: r.credit.clone(),
        commits,
        withdrawn: None,
    };
    advice::publish(tx, &a)?;
    r.advisory = Some(a.id.clone());
    save(tx, &r)?;
    let place = Scope::repo(&a.repo);
    tx.emit(&place, &a.subject(), &AdvisoryPublished { repo: a.repo.clone(), advisory: a.id.clone() })?;
    tx.emit(&r.scope(), &r.subject(), &ReportPublished { report: r.id.clone(), advisory: a.id })?;
    Ok(r)
}
/// The fix has just merged, so what a person agreed to is said in the same moment.
pub(crate) fn with_the_fix(tx: &mut Tx, r: Report) -> Result<(), Fault> {
    let Some(by) = r.draft.as_ref().and_then(|d| d.agreed.clone()) else { return Ok(()) };
    publish(tx, r, by).map(drop)
}
/// Whoever reported it changed their mind about being named.
pub(crate) fn credit(tx: &mut Tx, r: &Report) -> Result<(), Fault> {
    let Some(id) = &r.advisory else { return Ok(()) };
    tx.as_system("whoever reported it decides whether they are named", |tx| match tx.get::<Advice>(id)? {
        Some(a) => tx.put(&Advice { credit: r.credit.clone(), ..a }),
        None => Ok(()),
    })
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WriteAdvisoryIn")]
pub struct WriteIn {
    pub report: String,
    /// What is wrong, in a few words.
    pub title: String,
    /// Markdown: what someone could do with it, and what to do until the fixed version is in use.
    pub details: String,
    pub severity: Severity,
    /// Which versions have it, and which version fixes it. At least one.
    pub affected: Vec<Affected>,
}
operation!(Write: WriteIn => ReportView, "security.write_advisory", "Write advisory", "Writes what will be said in public about a vulnerability. Those who can work on the fix can do this. Nothing is public until a person who manages the repository publishes it, and a change after they agreed needs them again.");
impl Command for Write {
    fn run(tx: &mut Tx, i: WriteIn) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.require(&r.scope(), Level::Write)?;
        if r.closed.is_some() {
            return Err(Fault::conflict("This report is closed without a fix. Open it again first."));
        }
        let line = |t: &str, most: usize| {
            let t = t.trim().to_owned();
            (!t.is_empty() && t.chars().count() <= most && !t.contains('\n')).then_some(t)
        };
        let title = line(&i.title, 200).ok_or_else(|| Fault::invalid("Give it a title of at most 200 characters."))?;
        if i.details.trim().is_empty() || i.details.len() > LONGEST {
            return Err(Fault::invalid("Say what someone could do with it, in at most 50,000 bytes."));
        }
        if !matches!(i.severity, Severity::Low | Severity::Medium | Severity::High | Severity::Critical) {
            return Err(Fault::invalid("Say how bad it is: low, medium, high or critical."));
        }
        if i.affected.is_empty() || i.affected.len() > 50 {
            return Err(Fault::invalid("Say what is affected, and which version fixes it. At most 50 packages."));
        }
        let mut affected = Vec::new();
        for a in i.affected {
            let bad = || Fault::invalid("Each package needs its name and the version that fixes it, both in one line.");
            let name = line(&a.name, 200).ok_or_else(bad)?;
            let fixed = line(&a.fixed, 100).ok_or_else(bad)?;
            let from = a.from.as_deref().map(str::trim).filter(|f| !f.is_empty());
            let from = from.map(|f| line(f, 100).ok_or_else(bad)).transpose()?;
            if let Some(e) = a.ecosystem {
                let known = |v: &str| packages::version::compare(e, v, v).is_some();
                if !known(&fixed) || !from.as_deref().is_none_or(known) {
                    return Err(Fault::invalid(format!("{} does not write versions like that.", e.name())));
                }
                if let Some(f) = &from
                    && packages::version::compare(e, f, &fixed) != Some(std::cmp::Ordering::Less)
                {
                    return Err(Fault::invalid(
                        "The version that fixes it has to be later than the first that has it.",
                    ));
                }
            }
            affected.push(Affected { ecosystem: a.ecosystem, name, from, fixed });
        }
        let old = r.draft.take();
        let origin = tx.origin(&r.scope(), &[&title, &i.details], old.as_ref().map(|o| &o.text.origin))?;
        let text = AdviceText { title, details: i.details, severity: i.severity, affected, origin };
        let version = old.map_or(0, |o| o.version) + 1;
        // Another version than before, also after one was published.
        let version = version.max(tx.now());
        r.draft = Some(Draft { version, text, by: tx.actor().author(), at: tx.now(), agreed: None });
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &AdvisoryDrafted { report: r.id.clone() })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PublishAdvisoryIn")]
pub struct PublishIn {
    pub report: String,
    /// The version of the draft that you read. Refused if someone changed it since.
    pub version: u64,
    /// Not now, but in the moment in which the fix merges into the default branch.
    #[serde(default)]
    pub with_fix: bool,
}
operation!(Publish: PublishIn => ReportView, "security.publish_advisory", "Publish advisory", "Says in public what is affected, how badly, and which version fixes it, now or in the moment in which the fix merges. Everyone who can read the repository can read it, and repositories that use the package are told, also those whose people cannot read this one. Only a person who manages the repository can do this.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Publish {
    fn run(tx: &mut Tx, i: PublishIn) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.require(&r.scope(), Level::Manage)?;
        tx.require(&Scope::repo(&r.repo), Level::Manage)?;
        let on_main = {
            let repo = tx.get::<Repo>(&r.repo)?.ok_or_else(|| Fault::not_found("such repository"))?;
            r.fixed.iter().any(|f| f.branch == repo.default_branch)
        };
        let by = tx.actor().author();
        let Some(d) = &mut r.draft else {
            return Err(Fault::conflict("Nothing is written yet that could be published. Write the advisory first."));
        };
        if d.version != i.version {
            return Err(Fault::conflict("Someone changed the advisory since. Read it again."));
        }
        if !i.with_fix {
            let r = publish(tx, r, by)?;
            return show(tx, r);
        }
        if on_main {
            return Err(Fault::conflict("The fix is merged already, so publish the advisory now."));
        }
        if r.fix.is_none() {
            return Err(Fault::conflict(
                "The fix has not started here, so nothing says when it merges. Start it first.",
            ));
        }
        d.agreed = Some(by);
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &AdvisoryAgreed { report: r.id.clone(), agreed: true })?;
        show(tx, r)
    }
}
operation!(Hold: Which => ReportView, "security.hold_advisory", "Do not publish by itself", "Takes back that an advisory is published in the moment in which the fix merges. What is written stays.");
impl Command for Hold {
    fn run(tx: &mut Tx, i: Which) -> Result<ReportView, Fault> {
        let mut r = find(tx, &i.report)?;
        tx.require(&r.scope(), Level::Write)?;
        if r.draft.as_mut().and_then(|d| d.agreed.take()).is_none() {
            return Err(Fault::conflict("This advisory is not going to be published by itself."));
        }
        save(tx, &r)?;
        tx.emit(&r.scope(), &r.subject(), &AdvisoryAgreed { report: r.id.clone(), agreed: false })?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WithdrawAdvisoryIn")]
pub struct WithdrawIn {
    pub advisory: String,
    /// Such as that it turned out to do no harm. Everyone who can read the advisory reads it.
    pub reason: String,
}
operation!(Withdraw: WithdrawIn => AdvisoryView, "security.withdraw_advisory", "Withdraw advisory", "Says that an advisory was a mistake, with the reason. It stays readable, and no repository is told to change anything because of it any more. Only a person who manages the repository can do this.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Withdraw {
    fn run(tx: &mut Tx, i: WithdrawIn) -> Result<AdvisoryView, Fault> {
        let mut a = tx.get::<Advice>(&i.advisory)?.ok_or_else(|| Fault::not_found("such advisory"))?;
        tx.require(&a.scope(), Level::Manage)?;
        if a.withdrawn.is_some() {
            return Err(Fault::conflict("This advisory is withdrawn already."));
        }
        let reason = i.reason.trim().to_owned();
        if reason.is_empty() || reason.chars().count() > 2000 {
            return Err(Fault::invalid("Say why it was a mistake, in at most 2,000 characters."));
        }
        a.withdrawn = Some(Withdrawn { by: tx.actor().author(), at: tx.now(), reason });
        advice::publish(tx, &a)?;
        tx.emit(&a.scope(), &a.subject(), &AdvisoryWithdrawn { repo: a.repo.clone(), advisory: a.id.clone() })?;
        view(tx, a)
    }
}

/// An advisory, and what you can do with it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RepositoryAdvisoryView")]
pub struct AdvisoryView {
    #[serde(flatten)]
    pub advisory: Advice,
    pub repo_name: String,
    /// The private report it came from, if you can see that.
    pub report: Option<String>,
}
fn view(v: &View, advisory: Advice) -> Result<AdvisoryView, Fault> {
    let all = [false, true].map(|done| v.by::<Report>("repo", &(&advisory.repo, done), None, usize::MAX));
    let mut report = None;
    for page in all {
        let found = page?.items.into_iter().find(|r| r.advisory.as_ref() == Some(&advisory.id));
        report = report.or(found.map(|r| r.id));
    }
    let repo_name = v.get::<Repo>(&advisory.repo)?.map(|r| r.name).unwrap_or_default();
    Ok(AdvisoryView { advisory, repo_name, report })
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "AdvisoriesIn")]
pub struct AllIn {
    /// The repository, by name or identifier.
    pub repo: String,
    #[serde(default)]
    pub after: Option<String>,
}
operation!(All: AllIn => Page<AdvisoryView>, "security.advisories", "Advisories", "What a repository published about its own vulnerabilities, newest first.");
impl Query for All {
    fn run(v: &View, i: AllIn) -> Result<Page<AdvisoryView>, Fault> {
        let repo = code::ops::find(v, &i.repo)?;
        let page = v.by::<Advice>("repo", &(&repo.id,), i.after.as_deref(), 50)?;
        let items = page.items.into_iter().map(|a| view(v, a)).collect::<Result<_, _>>()?;
        Ok(Page { items, next: page.next })
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichAdvisory")]
pub struct WhichAdvisory {
    pub advisory: String,
}
operation!(One: WhichAdvisory => AdvisoryView, "security.advisory", "Advisory", "One advisory of a repository: what is affected, how badly, and which version fixes it.");
impl Query for One {
    fn run(v: &View, i: WhichAdvisory) -> Result<AdvisoryView, Fault> {
        let a = v.get::<Advice>(&i.advisory)?.ok_or_else(|| Fault::not_found("such advisory"))?;
        view(v, a)
    }
}
