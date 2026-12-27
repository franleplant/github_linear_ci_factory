//! Workflows that live in a repository, in `.forge/workflows/` (WF-5). What the default branch says is
//! what runs, but a change that widens what a workflow can do waits until a person who manages the
//! repository accepts exactly that change (CODE-18). For events about another branch, that branch's own
//! text runs if it widens nothing, next to the default branch's if both decide a check (CODE-17).
//!
//! `crates/app` reads the files and calls [`settle`] and [`on_branch`].

use crate::authors::{self, Could};
use crate::components;
use crate::definition::{Definition, Step};
use crate::engine::version;
use crate::explain;
use crate::model::*;
use crate::ops::{listens, operation, sound, workflow};
use crate::triggers;
use kernel::op::RefusalCode;
use kernel::record::index;
use kernel::*;
use rules::access::Level;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

/// Where they are kept. The name carries no product name on purpose.
pub const FOLDER: &str = ".forge/workflows";

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Accept>().command::<Decline>().query::<Kept>()
}

/// One file in [`FOLDER`].
#[derive(Clone, Debug)]
pub struct CodeFile {
    pub path: String,
    pub text: String,
    /// The people who manage the repository and already accepted exactly this text for it, in any order.
    pub accepted_by: Vec<String>,
    /// What the pull requests that brought it said, if that is not the same because it was put together
    /// with something else.
    pub written: Vec<String>,
}

/// What workflows need to know about code.
pub trait Code: Send + Sync {
    /// Whether this exact version can be relied on (ACC-14).
    fn is_trusted(&self, v: &View, repo: &str, commit: &str) -> Result<bool, Fault>;
    /// Whether an event that counted as from outside was only about a version of code, and that very
    /// version can be relied on by now, because someone accepted it (ACC-14).
    fn was_accepted(&self, v: &View, event: &serde_json::Value) -> Result<bool, Fault>;
    /// Stands for the names and contents of all files that fit one of these patterns. None if they
    /// cannot be compared.
    fn fingerprint(&self, v: &View, repo: &str, commit: &str, patterns: &[String]) -> Result<Option<String>, Fault>;
    /// Whether this version is on a branch with one of these names, which can have a `*`.
    fn is_on(&self, v: &View, repo: &str, commit: &str, branches: &[String]) -> Result<bool, Fault>;
    /// The newest version of the default branch. None while the repository is empty.
    fn newest(&self, v: &View, repo: &str) -> Result<Option<String>, Fault>;
    /// The name of this branch, or of the default one, and the id that no other branch ever has.
    fn branch(&self, _: &View, _repo: &str, name: Option<&str>) -> Result<(String, Option<String>), Fault> {
        Ok((name.unwrap_or_default().to_owned(), None))
    }
    /// The newest version of this branch.
    fn tip(&self, _: &View, _repo: &str, _branch: &str) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    /// The commits that `commit` has and `old` does not, newest first. At most a few hundred.
    fn between(&self, v: &View, repo: &str, old: Option<&str>, commit: &str) -> Result<Vec<String>, Fault>;
    /// The files that differ from `base`, or from the version before if there is none.
    fn changed(&self, v: &View, repo: &str, base: Option<&str>, commit: &str) -> Result<Vec<String>, Fault>;
    /// The paths of all files, of those nearest to the top if there are very many.
    fn files(&self, v: &View, repo: &str, commit: &str) -> Result<Vec<String>, Fault>;
    /// What a file says. None if there is none, or if it is not a short text.
    fn text(&self, v: &View, repo: &str, commit: &str, path: &str) -> Result<Option<String>, Fault>;
    /// Whether nothing starts in this place for now, because it is an archived repository.
    fn is_at_rest(&self, v: &View, place: &Scope) -> Result<bool, Fault>;
    /// Whether an event starts nothing here, because this is a private copy of a repository (CODE-20).
    /// Only what `checks` runs there, and not again for what happened in the original.
    fn is_kept_out(&self, _: &View, _place: &Scope, _event: &serde_json::Value, _checks: bool) -> Result<bool, Fault> {
        Ok(false)
    }
    /// Private copies of the repository in this place, for which its own machines work too.
    fn private_copies(&self, _: &View, _place: &Scope) -> Result<Vec<Scope>, Fault> {
        Ok(Vec::new())
    }
    /// The repository that the one in this place is a private copy of.
    fn private_copy_of(&self, _: &View, _place: &Scope) -> Result<Option<Scope>, Fault> {
        Ok(None)
    }
    /// What failed before in this workflow and has to pass on this version, because a merge queue
    /// tests a pull request that it failed for (MQ-5).
    fn cases(&self, _: &View, _workflow: &str, _: &Contents) -> Result<Vec<FailedCase>, Fault> {
        Ok(Vec::new())
    }
    /// The files in [`FOLDER`] that count for this version as it has them, because a merge queue
    /// tests it and every change to them was accepted (CODE-17).
    fn agreed(&self, _: &View, _repo: &str, _commit: &str) -> Result<Vec<CodeFile>, Fault> {
        Ok(Vec::new())
    }
    /// The pull requests that these commits came from, with the tickets each closed.
    fn brought(&self, _: &View, _repo: &str, _commits: &[String]) -> Result<Vec<Brought>, Fault> {
        Ok(Vec::new())
    }
    /// Whether what came with these commits waits for a person who has to look at it first (FAC-30).
    fn is_held(&self, _: &View, _repo: &str, _commits: &[String]) -> Result<bool, Fault> {
        Ok(false)
    }
}
/// A pull request that a version contains, named as events name it. Only what the reader can see.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentPull")]
pub struct Brought {
    pub pull: String,
    /// The tickets that it closed.
    pub tickets: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    /// Whoever wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<Author>,
    /// It touches code that the repository marks as critical, or that decides what runs by itself.
    #[serde(default)]
    pub is_risky: bool,
    /// What it touches there, and why that is critical if the repository says so.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub because: Vec<Touched>,
    /// How many customers asked for what it does.
    #[serde(default)]
    pub wanted: u64,
}
/// A critical file that a pull request touches.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "DeploymentTouches")]
pub struct Touched {
    pub path: String,
    /// In the words of the repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}
#[derive(Clone)]
pub struct Repositories(pub Arc<dyn Code>);
impl Repositories {
    /// The newest version on the default branch, if there is one.
    pub fn newest(v: &View, repo: &str) -> Result<Option<Contents>, Fault> {
        let Ok(code) = v.service::<Repositories>() else { return Ok(None) };
        Ok(code.0.newest(v, repo)?.map(|commit| Contents { repo: repo.to_owned(), commit }))
    }
    /// The name of this branch, or of the default one, and its id if it has one.
    pub fn branch(v: &View, repo: &str, name: Option<&str>) -> Result<(String, Option<String>), Fault> {
        v.service::<Repositories>()?.0.branch(v, repo, name)
    }
}

/// A file of the default branch, or one that only other branches have so far.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowInCode")]
pub struct InCode {
    pub repo: String,
    pub path: String,
    pub workflow: String,
    /// Why the text on the default branch cannot be used, if so. The earlier version stays in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
    /// A version that waits until someone accepts what it widens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<Waits>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowWaits")]
pub struct Waits {
    pub version: u64,
    /// What it could do that the version in force cannot, in words.
    pub widens: Vec<String>,
    /// What it allows, or allowed before, and whoever changed it may not do (CODE-18).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beyond: Vec<String>,
    /// It was changed by a run that had read something from outside.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    /// Those who accepted it so far, each for what they may do. It needs others for the rest.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accepted: Vec<String>,
    /// Who changed it, or brought it to the default branch.
    pub by: Author,
}
impl Record for InCode {
    const TABLE: &'static str = "workflow_in_code";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("workflow", (&self.workflow,))]
    }
}

/// What one branch says instead of the default branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowOnBranch")]
pub struct OnBranch {
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub workflow: String,
    pub version: u64,
    /// If not empty, it does not run on the branch either, and these are the reasons.
    pub widens: Vec<String>,
    /// Who moved the branch.
    pub by: Author,
}
impl Record for OnBranch {
    const TABLE: &'static str = "workflow_on_branch";
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.branch.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// Whether a step is given a secret or a proof of who it is, or the answer of a call that is.
pub(crate) fn has_secret(s: &Step) -> bool {
    !s.secrets.is_empty()
        || !s.prove.is_empty()
        || s.call.as_ref().is_some_and(|c| json!(c).to_string().contains("secrets."))
}

/// What `new` could do that `old` could not, in words. A workflow that only reads its own
/// repository and is given no secrets widens nothing, even if it is new.
pub fn widens(old: Option<&Definition>, new: &Definition, own: &Scope) -> Vec<String> {
    let mut all = Vec::new();
    let nothing = Definition::default();
    let before = old.unwrap_or(&nothing);
    let had = before.caps(own).places;
    for (at, level) in new.caps(own).places {
        if had.get(&at).copied().unwrap_or(Level::None) < level {
            let what = match level {
                Level::Manage => "manage",
                Level::Write => "change things in",
                _ => "read",
            };
            all.push(format!("It could {what} {}.", at.0));
        }
    }
    let covered = |host: &String| authors::covers(&before.may.reach, host);
    all.extend(new.may.reach.iter().filter(|h| !covered(h)).map(|h| format!("It could reach {h}.")));
    let secret = |s: &&String| !before.may.secrets.contains(s);
    all.extend(new.may.secrets.iter().filter(secret).map(|s| format!("It could use the secret {s}.")));
    let service = |s: &&String| !before.may.prove.contains(s);
    all.extend(new.may.prove.iter().filter(service).map(|s| format!("It could prove to {s} which workflow it is.")));
    let on = |k: &String| {
        format!(
            "It could run commands directly on {k} machines, where they can reach anything, and nothing shuts them in."
        )
    };
    all.extend(new.may.directly.iter().filter(|k| !before.may.directly.contains(k)).map(on));
    let target = |t: &&String| !before.may.deploy.contains(t);
    all.extend(new.may.deploy.iter().filter(target).map(|t| format!("It could deploy to {t}.")));
    for s in &new.steps {
        let same = before.step(&s.id);
        if s.agent.is_some() && same.is_none_or(|b| b.agent.is_none()) {
            all.push(format!("The step {} runs an agent.", s.title()));
        }
        if has_secret(s) && same != Some(s) {
            all.push(format!("The step {} is given a secret, and it is new or changed.", s.title()));
        }
    }
    if let Some(old) = old {
        for t in new.on.iter().filter(|t| !old.on.contains(t)) {
            let what = [&t.event, &t.schedule, &t.request].into_iter().flatten().next().map_or("another way", |s| s);
            all.push(format!("It would start in a new or changed way: {what}."));
        }
        if new.when != old.when && old.when.is_some() {
            all.push("The condition for starting it is changed or gone.".into());
        }
    } else if new.on.iter().any(|t| t.lends_access || t.everywhere || t.place.as_ref().is_some_and(|p| p != own)) {
        all.push("It would start because of something outside this repository, or lend its access.".into());
    }
    all
}

/// Which workflow a file is, made as a draft the first time any branch has it.
fn known(tx: &mut Tx, repo: &str, path: &str) -> Result<(InCode, Workflow), Fault> {
    let at = (repo.to_owned(), path.to_owned());
    if let Some(c) = tx.get::<InCode>(&at)?
        && let Some(w) = tx.get::<Workflow>(&c.workflow)?
    {
        return Ok((c, w));
    }
    let me = tx.actor().author();
    let w = Workflow {
        of_agent: None,
        id: tx.new_id(),
        place: Scope::repo(repo),
        owner: me.member.clone(),
        name: path.rsplit('/').next().unwrap_or(path).trim_end_matches(".toml").to_owned(),
        about: String::new(),
        status: Status::Draft,
        version: 0,
        latest: 0,
        reviewed: false,
        waits: None,
        path: Some(path.to_owned()),
        listens: Vec::new(),
        everywhere: Vec::new(),
        uses: Vec::new(),
        shared: false,
        repairs: false,
        held: false,
        paused_by: None,
        missed: 0,
        created_at: tx.now(),
        created_by: me,
    };
    let c = InCode { repo: at.0, path: at.1, workflow: w.id.clone(), problem: None, waits: None };
    tx.put(&w)?;
    tx.put(&c)?;
    Ok((c, w))
}
pub(crate) fn save(tx: &mut Tx, w: &mut Workflow, text: &str, d: &Definition) -> Result<u64, Fault> {
    crate::proofs::ready(tx, &w.place, d)?;
    w.latest = w.latest.max(w.version) + 1;
    let v = Version {
        workflow: w.id.clone(),
        number: w.latest,
        place: w.place.clone(),
        text: text.to_owned(),
        definition: d.clone(),
        by: tx.actor().author(),
        at: tx.now(),
    };
    tx.put(&v)?;
    tx.put(w)?;
    tx.emit(&w.place, &subject(&w.id), &Saved { workflow: w.id.clone(), version: w.latest })?;
    Ok(w.latest)
}
fn in_force(v: &View, w: &Workflow) -> Result<Option<Version>, Fault> {
    // One that was removed and comes back is as new as any other.
    let runs = matches!(w.status, Status::On | Status::Paused);
    if !runs { Ok(None) } else { version(v, &w.id, w.version).map(Some) }
}
/// Who is accountable for the workflow that a file of this repository is, if exactly this text of it
/// is in force. In a private copy, the same text needs nobody to accept it again.
pub fn vouched(v: &View, repo: &str, path: &str, text: &str) -> Result<Option<String>, Fault> {
    let Some(c) = v.get::<InCode>(&(repo.to_owned(), path.to_owned()))? else { return Ok(None) };
    let Some(w) = v.get::<Workflow>(&c.workflow)? else { return Ok(None) };
    Ok(in_force(v, &w)?.filter(|f| f.text == text).map(|_| w.owner))
}
/// Makes a saved version the one that runs.
fn put_in_force(tx: &mut Tx, w: &mut Workflow, number: u64, owner: Option<&str>) -> Result<(), Fault> {
    let d = version(tx, &w.id, number)?.definition;
    let first = w.status == Status::Draft || w.status == Status::Removed;
    w.version = number;
    w.name = d.name.trim().to_owned();
    w.about.clone_from(&d.about);
    (w.listens, w.everywhere) = listens(&w.place, &d);
    (w.uses, w.shared) = (components::used(&d), components::is_component(&d));
    w.repairs = explain::repairs(&d);
    if first {
        w.status = Status::On;
    }
    if let Some(o) = owner {
        w.owner = o.to_owned();
    }
    tx.put(w)?;
    triggers::arm(tx, w, &d)?;
    if first {
        tx.emit(&w.place, &subject(&w.id), &TurnedOn { workflow: w.id.clone(), version: number })?;
    }
    Ok(())
}
const WHY: &str = "what the repository says decides, by the rules for changing workflows";

/// The default branch now has these files. Runs as a consequence of whoever moved it.
pub fn settle(tx: &mut Tx, repo: &str, files: &[CodeFile]) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        for f in files {
            let (mut c, mut w) = known(tx, repo, &f.path)?;
            let force = in_force(tx, &w)?;
            c.problem = None;
            if force.as_ref().is_some_and(|v| v.text == f.text) && w.status != Status::Removed {
                c.waits = None;
                tx.put(&c)?;
                continue;
            }
            let same = c.waits.as_ref().map(|q| version(tx, &w.id, q.version)).transpose()?;
            if same.is_some_and(|v| v.text == f.text) && f.accepted_by.is_empty() {
                tx.put(&c)?;
                continue;
            }
            c.waits = None;
            match sound(tx, &f.text) {
                Err(Fault::Refused(r)) => c.problem = Some(r.message),
                Err(e) => return Err(e),
                Ok(d) => {
                    let number = save(tx, &mut w, &f.text, &d)?;
                    let widens = widens(force.as_ref().map(|v| &v.definition), &d, &w.place);
                    let by = tx.actor().author();
                    let new = version(tx, &w.id, number)?;
                    let each = authors::landed(tx, &w, &new, &f.written)?;
                    let needs = authors::needed(tx, &w, &d)?;
                    let mut beyond: Vec<String> = each.iter().flat_map(|c| needs.beyond(c)).collect();
                    beyond.sort();
                    beyond.dedup();
                    let outside = tx.in_untrusted_run();
                    if widens.is_empty() && beyond.is_empty() && !outside {
                        let owner = authors::owner(tx, &by.member)?;
                        // Whoever is accountable stays so, unless there is nobody yet.
                        put_in_force(tx, &mut w, number, force.is_none().then_some(owner.as_str()))?;
                        authors::in_force(tx, &w)?;
                        crate::ops::tell_owner(tx, &w, force.is_none())?;
                    } else {
                        let mut q = Some(Waits { version: number, widens, beyond, outside, accepted: Vec::new(), by });
                        for person in &f.accepted_by {
                            if let Some(waits) = q.take() {
                                let could = authors::person(tx, person, &d)?;
                                q = accept(tx, &mut w, waits, person, could)?.0;
                            }
                        }
                        if q.is_some() {
                            let e = Waiting { workflow: w.id.clone(), version: number };
                            tx.emit(&w.place, &subject(&w.id), &e)?;
                        }
                        c.waits = q;
                    }
                }
            }
            tx.put(&c)?;
        }
        for c in tx.list::<InCode>(&(repo,), None, usize::MAX)?.items {
            if files.iter().all(|f| f.path != c.path)
                && let Some(mut w) = tx.get::<Workflow>(&c.workflow)?
                && matches!(w.status, Status::On | Status::Paused)
            {
                // Runs that have started go on: they are about versions that had it.
                w.status = Status::Removed;
                tx.put(&w)?;
                tx.put(&InCode { problem: None, waits: None, ..c })?;
                tx.emit(&w.place, &subject(&w.id), &Removed { workflow: w.id.clone() })?;
            }
        }
        Ok(())
    })
}

/// Another branch now has these files. None if the branch is gone.
pub fn on_branch(tx: &mut Tx, repo: &str, branch: &str, files: &[CodeFile]) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let before = tx.list::<OnBranch>(&(repo, branch), None, usize::MAX)?.items;
        for f in files {
            let (_, mut w) = known(tx, repo, &f.path)?;
            let force = in_force(tx, &w)?;
            if force.as_ref().is_some_and(|v| v.text == f.text) {
                continue;
            }
            let old = before.iter().find(|b| b.path == f.path);
            if let Some(o) = old
                && version(tx, &w.id, o.version)?.text == f.text
            {
                // The default branch may have moved since.
                let d = version(tx, &w.id, o.version)?.definition;
                let widens = widens(force.as_ref().map(|v| &v.definition), &d, &w.place);
                tx.put(&OnBranch { widens, ..o.clone() })?;
                continue;
            }
            // Mistakes are for whoever looks at the branch, and the default branch's version runs.
            let Ok(d) = sound(tx, &f.text) else { continue };
            let number = save(tx, &mut w, &f.text, &d)?;
            let base = old.map_or(w.version, |o| o.version);
            authors::changed_on_branch(tx, &w, number, &d, base)?;
            let b = OnBranch {
                repo: repo.into(),
                branch: branch.into(),
                path: f.path.clone(),
                workflow: w.id.clone(),
                version: number,
                widens: widens(force.as_ref().map(|v| &v.definition), &d, &w.place),
                by: tx.actor().author(),
            };
            tx.put(&b)?;
        }
        for b in before {
            let still = files.iter().find(|f| f.path == b.path);
            let force = tx.get::<Workflow>(&b.workflow)?.map(|w| in_force(tx, &w)).transpose()?.flatten();
            if still.is_none_or(|f| force.is_some_and(|v| v.text == f.text)) {
                tx.remove(&b)?;
            }
        }
        Ok(())
    })
}

/// The versions that a branch has of its own.
pub fn of_branch(v: &View, repo: &str, branch: &str) -> Result<Vec<OnBranch>, Fault> {
    Ok(v.list::<OnBranch>(&(repo, branch), None, usize::MAX)?.items)
}

/// The workflows that a version which a merge queue tests has of its own, and their versions. They
/// take the place of those in force, unless they widen something that nobody accepted (CODE-18).
pub(crate) fn agreed(tx: &mut Tx, repo: &str, commit: &str) -> Result<Vec<(String, u64)>, Fault> {
    let Ok(code) = tx.service::<Repositories>() else { return Ok(Vec::new()) };
    tx.as_system(WHY, |tx| {
        let mut all = Vec::new();
        for f in code.0.agreed(tx, repo, commit)? {
            let (_, mut w) = known(tx, repo, &f.path)?;
            let force = in_force(tx, &w)?;
            if force.as_ref().is_some_and(|v| v.text == f.text) {
                continue;
            }
            let Ok(d) = sound(tx, &f.text) else { continue };
            let widens = widens(force.as_ref().map(|v| &v.definition), &d, &w.place);
            let mut people = Vec::new();
            for person in &f.accepted_by {
                people.push(authors::person(tx, person, &d)?);
            }
            let needs = authors::needed(tx, &w, &d)?;
            let accepted = people.into_iter().reduce(|x, y| x.or(&y)).is_some_and(|all| needs.beyond(&all).is_empty());
            if !widens.is_empty() && !accepted {
                continue;
            }
            let saved = tx.list::<Version>(&(&w.id,), None, usize::MAX)?.items;
            let (number, each) = match saved.iter().rev().find(|v| v.text == f.text) {
                Some(v) => (v.number, authors::of(tx, &w.id, v.number)?.on_branch),
                None => {
                    let number = save(tx, &mut w, &f.text, &d)?;
                    let new = version(tx, &w.id, number)?;
                    (number, authors::landed(tx, &w, &new, &f.written)?)
                }
            };
            if !accepted && each.iter().any(|c| !needs.beyond(c).is_empty()) {
                continue;
            }
            all.push((w.id, number));
        }
        Ok(all)
    })
}

operation!(Accept: AcceptIn => Workflow, "workflows.accept", "Accept workflow", "Accepts a change to a workflow that waits, and until then the earlier version runs. Where nothing waits, it accepts the version in force as it stands: the agents and people who made it no longer limit it, and what you may do at this moment does.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowAcceptIn")]
pub struct AcceptIn {
    pub workflow: String,
    /// Exactly the version you looked at.
    pub version: u64,
}
impl Command for Accept {
    fn run(tx: &mut Tx, i: AcceptIn) -> Result<Workflow, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.allow(Action::AcceptRuleChange, &w.place)?;
        let me = tx.actor().clone();
        if let Some(q) = w.waits.take() {
            if q.version != i.version {
                return Err(Fault::conflict("Another version waits by now. Look at the workflow again."));
            }
            if w.reviewed && q.by.member == me.member {
                let why = "You made this change, so someone else has to accept it.";
                return Err(Fault::refuse(RefusalCode::Forbidden, why));
            }
            let d = version(tx, &w.id, i.version)?.definition;
            let could = authors::who(tx, &[&d])?.could;
            let (left, helped) = accept(tx, &mut w, q, &me.member, could)?;
            if !helped {
                return Err(no_help());
            }
            w.waits = left;
            tx.put(&w)?;
            return Ok(w);
        }
        let kept = tx.by::<InCode>("workflow", &(&w.id,), None, 1)?.items.pop();
        let Some(mut c) = kept.filter(|c| c.waits.as_ref().is_some_and(|q| q.version == i.version)) else {
            if i.version != w.version || !matches!(w.status, Status::On | Status::Paused) {
                return Err(Fault::conflict("This version does not wait to be accepted. Look at the workflow again."));
            }
            // As it stands, for what they may do at this moment.
            let d = version(tx, &w.id, i.version)?.definition;
            let who = authors::who(tx, &[&d])?;
            authors::accepted(tx, &w, i.version, who.could)?;
            crate::ops::go_on(&mut w);
            tx.put(&w)?;
            tx.emit(&w.place, &subject(&w.id), &Accepted { workflow: w.id.clone(), version: i.version })?;
            crate::ops::runs_go_on(tx, &w)?;
            return Ok(w);
        };
        let d = version(tx, &w.id, i.version)?.definition;
        let could = authors::who(tx, &[&d])?.could;
        if let Some(q) = c.waits.take() {
            let (left, helped) = accept(tx, &mut w, q, &me.member, could)?;
            if !helped {
                return Err(no_help());
            }
            c.waits = left;
        }
        tx.put(&c)?;
        Ok(w)
    }
}
fn no_help() -> Fault {
    let why = "You may do nothing yourself of what this change still waits for, so someone else has to accept it.";
    Fault::refuse(RefusalCode::Forbidden, why)
}
/// Someone accepts a version that waits, for what they may do. Gives what it still waits for, if
/// anything, and whether this brought it any further.
fn accept(tx: &mut Tx, w: &mut Workflow, q: Waits, by: &str, mine: Could) -> Result<(Option<Waits>, bool), Fault> {
    let d = version(tx, &w.id, q.version)?.definition;
    let needs = authors::needed(tx, w, &d)?;
    let mut a = authors::of(tx, &w.id, q.version)?;
    let had = a.accepted.iter().filter(|(m, _)| m != by).map(|(_, c)| c.clone()).reduce(|x, y| x.or(&y));
    let all = had.as_ref().map_or(mine.clone(), |h| h.or(&mine));
    let missing = needs.beyond(&all);
    if missing.is_empty() {
        // Whoever lets it do more answers for it, if they can do all of it themselves.
        let answers = !q.widens.is_empty() && needs.beyond(&mine).is_empty();
        put_in_force(tx, w, q.version, answers.then_some(by))?;
        authors::accepted_change(tx, w, q.version, all)?;
        crate::ops::go_on(w);
        tx.put(w)?;
        tx.emit(&w.place, &subject(&w.id), &Accepted { workflow: w.id.clone(), version: q.version })?;
        crate::ops::runs_go_on(tx, w)?;
        return Ok((None, true));
    }
    let helped = missing.len() < had.map_or_else(|| needs.beyond_nothing(), |h| needs.beyond(&h).len());
    if !helped {
        return Ok((Some(q), false));
    }
    a.accepted.retain(|(m, _)| m != by);
    a.accepted.push((by.to_owned(), mine));
    let accepted = a.accepted.iter().map(|(m, _)| m.clone()).collect();
    authors::keep(tx, &a)?;
    Ok((Some(Waits { accepted, beyond: missing, ..q }), true))
}

operation!(Decline: AcceptIn => Workflow, "workflows.decline", "Decline change", "Turns down a change to a workflow that waits. The version in force stays, and the text of the change can still be read among the versions.");
impl Command for Decline {
    fn run(tx: &mut Tx, i: AcceptIn) -> Result<Workflow, Fault> {
        let mut w = workflow(tx, &i.workflow)?;
        tx.require(&w.place, Level::Manage)?;
        if w.waits.take().is_none_or(|q| q.version != i.version) {
            return Err(Fault::conflict("This version does not wait to be accepted. Look at the workflow again."));
        }
        tx.put(&w)?;
        tx.emit(&w.place, &subject(&w.id), &Declined { workflow: w.id.clone(), version: i.version })?;
        Ok(w)
    }
}

operation!(Kept: KeptQuery => KeptOut, "workflows.in_code", "Workflows in code", "The workflows that a repository keeps in its code: which wait to be accepted, which cannot be used and why, and what a branch says differently.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowsInCodeIn")]
pub struct KeptQuery {
    pub repo: String,
    /// Also what this branch says differently.
    #[serde(default)]
    pub branch: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowsInCode")]
pub struct KeptOut {
    pub files: Vec<InCode>,
    pub on_branch: Vec<OnBranch>,
}
impl Query for Kept {
    fn run(v: &View, i: KeptQuery) -> Result<KeptOut, Fault> {
        v.require(&Scope::repo(&i.repo), Level::Read)?;
        let on_branch = i.branch.map(|b| of_branch(v, &i.repo, &b)).transpose()?.unwrap_or_default();
        Ok(KeptOut { files: v.list::<InCode>(&(&i.repo,), None, usize::MAX)?.items, on_branch })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::read;
    use proptest::prelude::*;

    fn d(text: &str) -> Definition {
        read(&format!("name = 'W'\n{text}")).unwrap()
    }
    fn wider(old: &str, new: &str) -> Vec<String> {
        widens(Some(&d(old)), &d(new), &Scope::repo("r"))
    }

    #[test]
    fn each_way_to_widen_a_workflow_is_noticed_and_nothing_else_is() {
        let own = Scope::repo("r");
        let plain = "on = [{ event = 'branch.moved' }]\n[[steps]]\nid = 'a'\nrun = 'true'\n";
        assert!(widens(None, &d(plain), &own).is_empty());
        assert!(wider(plain, &plain.replace("true", "false")).is_empty());
        assert!(wider(&format!("may = {{ reach = ['a.example'] }}\n{plain}"), plain).is_empty());
        for (what, new) in [
            ("change things in", format!("may = {{ write = ['repo:r'] }}\n{plain}")),
            ("read team:x", format!("may = {{ read = ['team:x'] }}\n{plain}")),
            ("reach a.example", format!("may = {{ reach = ['a.example'] }}\n{plain}")),
            ("secret S", format!("may = {{ secrets = ['S'] }}\n{plain}")),
            ("runs an agent", format!("{plain}[[steps]]\nid = 'b'\nagent = {{ agent = 'x', task = 'y' }}\n")),
        ] {
            for old in [None, Some(d(plain))] {
                let all = widens(old.as_ref(), &d(&new), &own);
                assert!(all.len() == 1 && all[0].contains(what), "{what}: {all:?}");
            }
        }
        assert_eq!(wider(plain, &plain.replace("branch.moved", "tag.moved")).len(), 1);
        assert_eq!(wider(&format!("when = 'false'\n{plain}"), plain).len(), 1);
        // Permissions as before, and another command that gets the secret.
        let secret = "may = { secrets = ['S'] }\n[[steps]]\nid = 'a'\nrun = 'true'\nsecrets = ['S']\n";
        assert!(wider(secret, secret).is_empty());
        assert_eq!(wider(secret, &secret.replace("true", "cat")).len(), 1);
        // A pattern covers what is inside it, and not the other way round.
        let reach = |r: &str| format!("may = {{ reach = ['{r}'] }}\n{plain}");
        assert!(wider(&reach("*.example"), &reach("a.example")).is_empty());
        assert!(wider(&reach("*.example"), &reach("*.a.example")).is_empty());
        assert_eq!(wider(&reach("a.example"), &reach("*.example")).len(), 1);
        assert_eq!(wider(&reach("a.example"), &reach("*.a.example")).len(), 1);
    }

    fn some() -> impl Strategy<Value = Definition> {
        let names = |all: &'static [&'static str]| proptest::sample::subsequence(all, 0..=all.len());
        let places = || names(&["team:x", "repo:r", "org"]);
        let step = (0..3usize, names(&["S", "T"]), any::<bool>());
        (places(), places(), names(&["*.e.example", "a.e.example", "b.example"]), names(&["S", "T"]), step).prop_map(
            |(read, write, reach, secrets, (command, given, agent))| {
                let mut new = Definition::default();
                let scopes = |all: Vec<&str>| all.into_iter().map(|p| Scope(p.into())).collect();
                (new.may.read, new.may.write) = (scopes(read), scopes(write));
                new.may.reach = reach.into_iter().map(str::to_owned).collect();
                new.may.secrets = secrets.into_iter().map(str::to_owned).collect();
                let mut s = Step { id: "a".into(), run: Some(command.to_string()), ..Step::default() };
                s.secrets = given.into_iter().map(str::to_owned).collect();
                if agent {
                    (s.run, s.agent) = (None, Some(Default::default()));
                }
                new.steps = vec![s];
                new
            },
        )
    }
    proptest! {
        /// CODE-18: what is let through without a person can do nothing that was not possible before.
        #[test]
        fn what_widens_nothing_can_do_no_more(old in proptest::option::of(some()), new in some()) {
            let own = Scope::repo("r");
            if widens(old.as_ref(), &new, &own).is_empty() {
                let before = old.unwrap_or_default();
                let had = before.caps(&own).places;
                for (at, level) in new.caps(&own).places {
                    prop_assert!(had.get(&at).is_some_and(|l| *l >= level), "{at:?}");
                }
                for host in ["x.e.example", "a.e.example", "b.example", "e.example"] {
                    let can = |d: &Definition| d.may.reach.iter().any(|r| crate::definition::reaches(r, host));
                    prop_assert!(!can(&new) || can(&before), "{host}");
                }
                prop_assert!(new.may.secrets.iter().all(|s| before.may.secrets.contains(s)));
                for s in new.steps.iter().filter(|s| !s.secrets.is_empty() || s.agent.is_some()) {
                    let was = before.step(&s.id);
                    prop_assert!(was.is_some_and(|b| s.secrets.is_empty() || b == s));
                    prop_assert!(was.is_some_and(|b| s.agent.is_none() || b.agent.is_some()));
                }
            }
        }
    }
}
