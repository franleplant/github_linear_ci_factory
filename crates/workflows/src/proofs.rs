//! Lets a step prove to another service which workflow it is part of, so that nobody has to store a
//! key for that service (CI-21). A proof is a short text that this Plumbline signs, in the form that
//! OpenID Connect describes, and it is handled like a secret everywhere (WF-17, G14).

use crate::definition::{Definition, Kind};
use crate::deploy::Target;
use crate::engine::{Attempt, Doing};
use crate::in_code::Repositories;
use crate::model::*;
use crate::ops::operation;
use kernel::access::{Organization, Place};
use kernel::log::sha256_hex;
use kernel::*;
use rules::proofs::{Began, Facts, Names, names, valid};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Signs, with a key whose public half other services can fetch. The server fills it in.
pub trait Prover: Send + Sync {
    /// Where services look up the keys for proofs of this organization.
    fn issuer(&self, organization: &str) -> String;
    fn sign(&self, claims: &Value) -> Result<String, String>;
    /// How everything it ever signed begins, by which it is recognised in what a step writes.
    fn beginnings(&self) -> Vec<String>;
    /// The public halves of its keys, as a JSON Web Key Set.
    fn published(&self) -> Result<Value, String>;
}
#[derive(Clone)]
pub struct Proofs(pub Arc<dyn Prover>);

pub(crate) fn register(r: Registry) -> Registry {
    r.event::<ProofGiven>().query::<Asked>()
}

#[derive(Serialize, JsonSchema)]
pub struct ProofGiven {
    pub run: String,
    pub workflow: String,
    pub step: String,
    /// The one service that it is for.
    pub service: String,
}
impl EventType for ProofGiven {
    const KIND: &'static str = "proof.given";
    const ABOUT: &'static str =
        "A step of a run was given a proof of who it is, for one service. It is renewed while the step runs.";
}

const WHY: &str = "what a proof says about its run";

/// The run that the ones leading to this began with. What a workflow starts is for the same thing, and
/// so is a run that repeats another, whoever asked for that.
fn first(v: &View, run: &Run) -> Result<Run, Fault> {
    let mut run = run.clone();
    // Each is older than the one before, so this ends. The limit is for damaged records.
    for _ in 0..100 {
        let by = run.cause.run.clone().filter(|_| run.cause.by == StartedBy::Workflow);
        let Some(by) = run.cause.repeats.clone().or(by) else { break };
        let Some(r) = v.get::<Run>(&by)? else { break };
        run = r;
    }
    Ok(run)
}
fn began(first: &Run, place: &Scope) -> Began {
    let event = &first.cause.event;
    let kind = event["kind"].as_str().unwrap_or_default();
    match first.cause.by {
        StartedBy::Schedule => Began::Schedule,
        StartedBy::Request => Began::Request,
        StartedBy::Hand => Began::ByHand,
        _ if kind.starts_with("pull.") => Began::PullRequest,
        _ if kind.starts_with("queue.") => Began::MergeQueue,
        // Without an id it is from before branches had one.
        StartedBy::Event if kind == "branch.moved" && event["data"]["id"].is_string() => {
            Began::Pushed { own: event["data"]["repo"].as_str().is_some_and(|r| Scope::repo(r) == *place) }
        }
        _ => Began::Event,
    }
}
/// What stands at the end of the subject for this, if it is not the id of something.
pub(crate) fn word(n: Names) -> &'static str {
    match n {
        Names::Target => "target",
        Names::Branch => "branch",
        Names::PullRequest => "pull_request",
        Names::MergeQueue => "merge_queue",
        Names::Schedule => "schedule",
        Names::ByHand => "by_hand",
        Names::Request => "request",
        Names::Event => "event",
        Names::Test => "test",
    }
}
/// By which a service recognises whom to let in. Names can change hands, so it consists of ids.
pub(crate) fn subject(place: &Scope, workflow: &str, names: Names, id: Option<&str>) -> String {
    let what = id.map_or_else(|| word(names).to_owned(), |id| format!("{}:{id}", word(names)));
    format!("{}:workflow:{workflow}:{what}", place.0)
}

fn organization(v: &View) -> Result<Organization, Fault> {
    v.get(&())?.ok_or_else(|| Fault::Broken("this organization has no record".into()))
}

/// What the proofs of this step say, but for the service and the time, or why it can have none. `had`
/// says that it was given them when it began.
fn says(v: &View, doing: &Doing, i: usize, had: bool) -> Result<Result<Value, String>, Fault> {
    let run = &doing.run;
    let first = first(v, run)?;
    let target = crate::deploy::may_use(v, run)?;
    let facts = Facts {
        began: began(&first, &run.place),
        test: run.trial.is_some() || run.rehearsal || first.trial.is_some(),
        deploys: target.is_some(),
        // What a command loads itself cannot take away what it holds, and using a proof is a
        // connection. An agent reads what it finds, and decides by it what to do next.
        untrusted: !(had && doing.step(i)?.kind() != Kind::Agent) && (run.untrusted || v.is_untrusted_run(&run.id)?),
    };
    let Some(n) = names(facts) else {
        return Ok(Err(
            "It was given no proof of who it is, because this run has worked with content from outside that \
                       nobody accepted, or an earlier step was connected to an address outside. Do what needs the \
                       proof earlier, or have someone with write access accept that content and run all of it again."
                .into(),
        ));
    };
    let o = organization(v)?;
    let event = &first.cause.event["data"];
    let id = match n {
        Names::Target => target.as_ref().map(|t| t.id.as_str()),
        Names::Branch => event["id"].as_str(),
        _ => None,
    };
    let mut all = json!({
        "sub": subject(&run.place, &run.workflow, n, id),
        "organization": o.name,
        "organization_id": o.id,
        "workflow": run.name,
        "workflow_id": run.workflow,
        "workflow_version": run.version,
        "place": run.place.0,
        "run": run.id,
        "step": doing.steps[i].id,
        "for": word(n),
    });
    if let Some(repo) = run.place.0.strip_prefix("repo:") {
        all["repository_id"] = repo.into();
        all["repository"] = place_name(v, &run.place)?.into();
    } else if run.place.0.starts_with("team:") {
        all["team"] = place_name(v, &run.place)?.into();
    }
    if n == Names::Branch {
        (all["branch"], all["branch_id"]) = (event["branch"].clone(), event["id"].clone());
    }
    if let Some(t) = target.filter(|_| n == Names::Target) {
        (all["target"], all["target_id"]) = (t.name.into(), t.id.into());
    }
    if let Some(c) = &run.contents {
        all["commit"] = c.commit.clone().into();
    }
    Ok(Ok(all))
}
fn place_name(v: &View, place: &Scope) -> Result<Option<String>, Fault> {
    Ok(v.get::<Place>(&place.0)?.map(|p| p.name))
}

/// What a proof names has an id from now on, where it is from before there were ids.
fn name_all(tx: &mut Tx, targets: Vec<Target>) -> Result<(), Fault> {
    tx.as_system(WHY, |tx| {
        let o = organization(tx)?;
        if o.id.is_empty() {
            let id = tx.new_id();
            tx.put(&Organization { id, ..o })?;
        }
        for t in targets.into_iter().filter(|t| t.id.is_empty()) {
            let id = tx.new_id();
            tx.put(&Target { id, ..t })?;
        }
        Ok(())
    })
}
/// The targets that a workflow may deploy to: its place's own, or else the organization's.
fn targets(v: &View, place: &Scope, d: &Definition) -> Result<Vec<Target>, Fault> {
    let mut all = Vec::new();
    for name in &d.may.deploy {
        for at in [place.clone(), Scope::org()] {
            if let Some(t) = v.get::<Target>(&(at.0, name.clone()))? {
                all.push(t);
                break;
            }
        }
    }
    Ok(all)
}
/// Makes sure that everything has an id by which a service can be told whom to trust, before the first
/// proof is given.
pub(crate) fn ready(tx: &mut Tx, place: &Scope, d: &Definition) -> Result<(), Fault> {
    if d.may.prove.is_empty() {
        return Ok(());
    }
    let all = targets(tx, place, d)?;
    name_all(tx, all)
}

/// Records that a step is given its proofs, or says why it is not.
pub(crate) fn give(tx: &mut Tx, doing: &Doing, i: usize) -> Result<Result<(), String>, Fault> {
    let services = doing.step(i)?.prove.clone();
    if services.is_empty() {
        return Ok(Ok(()));
    }
    if tx.service::<Proofs>().is_err() {
        return Ok(Err("Steps can prove who they are only on a server of Plumbline, and not here.".into()));
    }
    let target = crate::deploy::may_use(tx, &doing.run)?;
    name_all(tx, target.into_iter().collect())?;
    if let Err(why) = says(tx, doing, i, false)? {
        return Ok(Err(why));
    }
    let run = &doing.run;
    for service in services.into_values() {
        let step = doing.steps[i].id.clone();
        let e = ProofGiven { run: run.id.clone(), workflow: run.workflow.clone(), step, service };
        tx.emit(&run.place, &run_subject(&run.id), &e)?;
    }
    Ok(Ok(()))
}

/// The proofs themselves, new each time, for whoever carries out this attempt and while it lasts. By the
/// environment variable that says where the step finds each. Runs as the system.
pub(crate) fn values(v: &View, a: &Attempt) -> Result<BTreeMap<String, String>, Fault> {
    let doing = Doing::named(v, a)?;
    let Some(i) = doing.live(a) else {
        return Err(Fault::conflict("This step is no longer yours, so its proofs are not either."));
    };
    let step = doing.step(i)?;
    if step.prove.is_empty() {
        return Ok(BTreeMap::new());
    }
    let says = says(v, &doing, i, true)?.map_err(Fault::conflict)?;
    let Proofs(prover) = v.service()?;
    let issuer = prover.issuer(says["organization_id"].as_str().unwrap_or_default());
    let now = v.now() / 1000;
    let (from, until) = valid(now);
    let sign = |service: &String| {
        let mut all = says.clone();
        let one = format!("{}/{}/{}/{}/{service}/{now}", a.run, a.at, a.item, a.attempt);
        let of_it = json!({
            "iss": issuer, "aud": service, "iat": now, "nbf": from, "exp": until,
            "jti": sha256_hex(one.as_bytes())[..32],
        });
        if let (Value::Object(all), Value::Object(of_it)) = (&mut all, of_it) {
            all.extend(of_it);
        }
        prover.sign(&all).map_err(Fault::Broken)
    };
    step.prove.iter().map(|(name, service)| Ok((name.clone(), sign(service)?))).collect()
}

operation!(Asked: AskedIn => AskedOut, "workflows.proofs", "What it can prove", "What to enter at another service, such as a cloud, so that it lets a workflow in without a stored key: who vouches for it, and by which exact subject the service recognises it in each case. Let in only the cases that need it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProofsIn")]
pub struct AskedIn {
    pub workflow: String,
    /// A branch of its repository to name in the answer. The default branch, if left out.
    #[serde(default)]
    pub branch: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProofs")]
pub struct AskedOut {
    /// The address of the issuer, called provider by some. The service has to reach it. Absent where
    /// this Plumbline cannot vouch for anything.
    pub issuer: Option<String>,
    /// For how many minutes each proof can be used.
    pub minutes: u64,
    /// The services that the workflow names. Each checks that a proof is for it, as its audience.
    pub services: Vec<String>,
    pub cases: Vec<Case>,
}
/// Something that a run of the workflow can be for.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkflowProofCase")]
pub struct Case {
    /// What stands in a proof as `for`: `target`, `branch`, `pull_request`, `merge_queue`, `schedule`,
    /// `by_hand`, `request`, `event`, or `test`.
    pub r#for: String,
    /// The name of the target or branch.
    pub name: Option<String>,
    /// To be compared in full. Absent for a branch that does not exist, and for one that is older than
    /// proofs until the next commit comes to it.
    pub subject: Option<String>,
}
impl Query for Asked {
    fn run(v: &View, i: AskedIn) -> Result<AskedOut, Fault> {
        let w = crate::ops::workflow(v, &i.workflow)?;
        let d = crate::engine::version(v, &w.id, w.version)?.definition;
        let case = |n: Names, name: Option<String>, id: Option<Option<String>>| Case {
            subject: match &id {
                None => Some(subject(&w.place, &w.id, n, None)),
                Some(id) => id.as_ref().map(|id| subject(&w.place, &w.id, n, Some(id))),
            },
            r#for: word(n).to_owned(),
            name,
        };
        let known = |id: &String| !id.is_empty();
        let mut cases: Vec<Case> = Vec::new();
        for t in targets(v, &w.place, &d)? {
            cases.push(case(Names::Target, Some(t.name), Some(Some(t.id).filter(known))));
        }
        for t in &d.on {
            let n = match t.event.as_deref() {
                Some("branch.moved")
                    if w.place.0.starts_with("repo:") && t.place.as_ref().is_none_or(|p| *p == w.place) =>
                {
                    Names::Branch
                }
                Some(e) if e.starts_with("pull.") => Names::PullRequest,
                Some(e) if e.starts_with("queue.") => Names::MergeQueue,
                Some(_) => Names::Event,
                None if t.schedule.is_some() => Names::Schedule,
                None if t.request.is_some() => Names::Request,
                None if t.by_hand => Names::ByHand,
                // It is for whatever the run that calls it is for.
                None => continue,
            };
            if cases.iter().any(|c| c.r#for == word(n)) {
                continue;
            }
            cases.push(match (n, w.place.0.strip_prefix("repo:")) {
                (Names::Branch, Some(repo)) => {
                    let (name, id) = Repositories::branch(v, repo, i.branch.as_deref())?;
                    case(n, Some(name), Some(id))
                }
                _ => case(n, None, None),
            });
        }
        cases.push(case(Names::Test, None, None));
        // Guests cannot read the organization's record. Its id is part of a public address.
        let me = v.as_system(WHY, organization)?.id;
        let issuer = v.service::<Proofs>().ok().filter(|_| known(&me)).map(|p| p.0.issuer(&me));
        Ok(AskedOut { issuer, minutes: rules::proofs::LASTS / 60, services: d.may.prove, cases })
    }
}

/// Hides proofs in some text. The machine does it too, and knows more forms in which they appear.
pub(crate) fn hidden(v: &View, step: &crate::definition::Step, text: String) -> String {
    let Ok(Proofs(prover)) = v.service::<Proofs>() else { return text };
    if step.prove.is_empty() {
        return text;
    }
    prover.beginnings().iter().fold(text, |text, b| hide_after(&text, b))
}
fn hide_after(text: &str, beginning: &str) -> String {
    let mut parts = text.split(beginning);
    let mut out = parts.next().unwrap_or_default().to_owned();
    for p in parts {
        out += crate::hide::INSTEAD;
        out += p.trim_start_matches(|c: char| c.is_ascii_alphanumeric() || "-_.".contains(c));
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_begins_like_a_proof_is_hidden_to_its_end() {
        let hide = |t: &str| super::hide_after(t, "eyJx.");
        assert_eq!(hide("a eyJx.b-c_d.E9 f eyJx.g"), "a *** f ***");
        assert_eq!(hide("eyJy.b"), "eyJy.b");
    }
}
