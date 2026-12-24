//! Secrets, and which step is given one (WF-17, G14).

use crate::engine::{Attempt, Doing};
use crate::hide::{Hider, SHORTEST};
use crate::model::*;
use crate::ops::{Done, operation};
use crate::vault::Vault;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) fn register(r: Registry) -> Registry {
    r.command::<Set>()
        .query::<List>()
        .command::<Remove>()
        .event::<SecretSet>()
        .event::<SecretRemoved>()
        .event::<SecretUsed>()
}

#[derive(Serialize, JsonSchema)]
pub struct SecretSet {
    pub secret: String,
}
impl EventType for SecretSet {
    const KIND: &'static str = "secret.set";
    const ABOUT: &'static str = "A secret was added, or its value or limits were changed.";
}
#[derive(Serialize, JsonSchema)]
pub struct SecretRemoved {
    pub secret: String,
}
impl EventType for SecretRemoved {
    const KIND: &'static str = "secret.removed";
    const ABOUT: &'static str = "A secret was removed.";
}
#[derive(Serialize, JsonSchema)]
pub struct SecretUsed {
    pub secret: String,
    pub run: String,
    pub step: String,
}
impl EventType for SecretUsed {
    const KIND: &'static str = "secret.used";
    const ABOUT: &'static str = "A step of a run was given a secret.";
}

/// What can be seen of a secret. Its value cannot be read back by anyone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Secret {
    pub id: String,
    pub place: Scope,
    pub name: String,
    /// The target it belongs to. Only deployments to it are given it, once its policy allows them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// Only runs for these branches are given it, such as `main` or `release/*`. Any, if empty.
    pub branches: Vec<String>,
    /// For a secret of the organization: the only teams and repositories whose workflows are given
    /// it. All of them, if empty.
    pub only_for: Vec<Scope>,
    pub set_by: Author,
    pub set_at: u64,
    pub used_at: Option<u64>,
}
impl Record for Secret {
    const TABLE: &'static str = "secret";
    const WRITE: Level = Level::Manage;
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        key(&self.place, self.target.as_deref(), &self.name)
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, &self.name))]
    }
}
/// Names have no `/`, so a target's secret is never taken for one of its place.
fn key(place: &Scope, target: Option<&str>, name: &str) -> (String, String) {
    (place.0.clone(), target.map_or_else(|| name.to_owned(), |t| format!("{t}/{name}")))
}
/// Whether one of these targets has a secret of this name, as far as that can be told. A target can
/// also belong to the repository that a run turns out to be about.
pub(crate) fn may_be_of_target(v: &View, place: &Scope, targets: &[String], name: &str) -> Result<bool, Fault> {
    for t in targets {
        let mut known = false;
        for at in [place.clone(), Scope::org()] {
            if v.get::<crate::deploy::Target>(&(at.0.clone(), t.clone()))?.is_some() {
                known = true;
                if v.get::<Secret>(&key(&at, Some(t), name))?.is_some() {
                    return Ok(true);
                }
            }
        }
        if !known {
            return Ok(true);
        }
    }
    Ok(false)
}
/// Removes the secrets of a target together with it.
pub(crate) fn remove_of(tx: &mut Tx, place: &Scope, target: &str) -> Result<(), Fault> {
    for s in tx.list::<Secret>(&(&place.0,), None, usize::MAX)?.items {
        if s.target.as_deref() == Some(target) {
            remove(tx, &s)?;
        }
    }
    Ok(())
}
/// Kept apart, where nobody can read, and sealed.
#[derive(Clone, Serialize, Deserialize)]
struct Sealed {
    secret: String,
    value: String,
}
impl Record for Sealed {
    const TABLE: &'static str = "secret_value";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.secret.clone()
    }
    fn scope(&self) -> Scope {
        Scope("secret_values".into())
    }
}
fn subject(s: &Secret) -> String {
    format!("secret:{}", s.id)
}

operation!(Set: SetIn => Secret, "secrets.set", "Save secret", "Adds a secret for workflows to use, or replaces its value. Nobody can read the value back. Everyone who can change the code that runs with it, including scripts that a step calls, is trusted with it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecretSetIn")]
pub struct SetIn {
    /// `org`, or the team or repository whose workflows use it.
    pub place: Scope,
    /// In capitals, such as `NPM_TOKEN`. A step reads it from the environment variable of this name.
    pub name: String,
    /// At least 8 characters. Leave out to change only the limits.
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub branches: Vec<String>,
    #[serde(default)]
    pub only_for: Vec<Scope>,
    /// A target of this place, such as `production`, whose deployments alone are given it.
    #[serde(default)]
    pub target: Option<String>,
}
impl Command for Set {
    fn run(tx: &mut Tx, i: SetIn) -> Result<Secret, Fault> {
        tx.require(&i.place, Level::Manage)?;
        let fits = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_';
        if !i.name.starts_with(|c: char| c.is_ascii_uppercase()) || i.name.len() > 60 || !i.name.chars().all(fits) {
            return Err(Fault::invalid("Name it with capitals, digits and _, such as NPM_TOKEN."));
        }
        if !i.only_for.is_empty() && i.place != Scope::org() {
            return Err(Fault::invalid("Only a secret of the organization can be limited to teams and repositories."));
        }
        if let Some(t) = &i.target
            && tx.get::<crate::deploy::Target>(&(i.place.0.clone(), t.clone()))?.is_none()
        {
            return Err(Fault::invalid(format!("There is no target called {t} here. Add it first.")));
        }
        let old = tx.get::<Secret>(&key(&i.place, i.target.as_deref(), &i.name))?;
        if old.is_none() && i.value.is_none() {
            return Err(Fault::invalid("Give the value of the new secret."));
        }
        let s = Secret {
            id: old.as_ref().map_or_else(|| tx.new_id(), |s| s.id.clone()),
            place: i.place,
            name: i.name,
            target: i.target,
            branches: i.branches,
            only_for: i.only_for,
            set_by: tx.actor().author(),
            set_at: tx.now(),
            used_at: old.as_ref().and_then(|s| s.used_at),
        };
        if let Some(old) = &old {
            crate::person::may_open(tx, old, &s)?;
        }
        if let Some(v) = &i.value {
            // Hiding something shorter would hide ordinary text too.
            if v.trim().len() < SHORTEST || v.len() > 64 * 1024 {
                return Err(Fault::invalid(format!("A secret has {SHORTEST} characters to 64 KB.")));
            }
            let sealed = Sealed { secret: s.id.clone(), value: tx.service::<Vault>()?.seal(&s.id, v)? };
            tx.as_system("a value is stored where nobody can read it", |tx| tx.put(&sealed))?;
        }
        tx.put(&s)?;
        tx.emit(&s.place, &subject(&s), &SecretSet { secret: s.id.clone() })?;
        Ok(s)
    }
}

operation!(List: ListIn => Page<Secret>, "secrets.list", "Secrets", "The secrets of a place, with their limits and when each was last used. Never their values. Of every place you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "SecretListIn")]
pub struct ListIn {
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Secret>, Fault> {
        crate::ops::in_places(v, i.place.as_ref(), i.after.as_deref())
    }
}

operation!(Remove: Which => Done, "secrets.remove", "Remove secret", "Removes a secret and its value. Steps that name it fail from then on.", DESTRUCTIVE);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WhichSecret")]
pub struct Which {
    pub place: Scope,
    pub name: String,
    #[serde(default)]
    pub target: Option<String>,
}
impl Command for Remove {
    fn run(tx: &mut Tx, i: Which) -> Result<Done, Fault> {
        let s = tx
            .get::<Secret>(&key(&i.place, i.target.as_deref(), &i.name))?
            .ok_or_else(|| Fault::not_found("such secret"))?;
        remove(tx, &s)?;
        Ok(Done {})
    }
}

fn remove(tx: &mut Tx, s: &Secret) -> Result<(), Fault> {
    tx.remove(s)?;
    tx.as_system("the value goes with its secret", |tx| match tx.get::<Sealed>(&s.id)? {
        Some(v) => tx.remove(&v),
        None => Ok(()),
    })?;
    tx.as_system("nobody has it in a workbench any more", |tx| crate::entrusted::gone(tx, &s.id))?;
    tx.emit(&s.place, &subject(s), &SecretRemoved { secret: s.id.clone() })?;
    Ok(())
}

/// Removes a secret that nobody confirmed any more. Runs as the system.
pub fn remove_by_id(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    match tx.list::<Secret>(&(), None, usize::MAX)?.items.into_iter().find(|s| s.id == id) {
        Some(s) => remove(tx, &s),
        None => Ok(()),
    }
}

/// The secret of this name for workflows of a place: its own, or else the organization's.
pub fn find(v: &View, place: &Scope, name: &str) -> Result<Option<Secret>, Fault> {
    if let Some(s) = v.get::<Secret>(&(place.0.clone(), name.to_owned()))? {
        return Ok(Some(s));
    }
    let shared = v.get::<Secret>(&(Scope::org().0, name.to_owned()))?;
    Ok(shared.filter(|s| s.only_for.is_empty() || s.only_for.contains(place)))
}

/// The branch a run is for, if that is known for certain.
fn branch(run: &Run) -> Option<&str> {
    // Inputs, and values someone typed when starting or trying it by hand, are not evidence of a branch.
    // What the merge queue tests names the branch it is meant for, and is not on it yet.
    let event = &run.cause.event;
    let known = run.cause.by == StartedBy::Event && run.trial.is_none() && event["kind"] == "branch.moved";
    event["data"]["branch"].as_str().filter(|_| known)
}

/// The secrets a step is to be given, or in words why it cannot have them.
pub fn allowed(v: &View, doing: &Doing, i: usize) -> Result<Result<Vec<Secret>, String>, Fault> {
    let run = &doing.run;
    if let Some(all) = crate::entrusted::of_run(v, run)? {
        return Ok(Ok(all));
    }
    let untrusted = run.untrusted || v.is_untrusted_run(&run.id)?;
    let mut all = Vec::new();
    for name in &doing.step(i)?.secrets {
        if !rules::trust::may_have_secret(true, untrusted) {
            if let Some((s, host)) = doing.steps.iter().find_map(|s| Some((s, s.reached.first()?))) {
                return Ok(Err(format!(
                    "It was not given {name}, because the step {} was connected to {host} before, and what comes from \
                     there can be anything. Do what needs {name} earlier, or in the same step and only once.",
                    s.id
                )));
            }
            return Ok(Err(format!(
                "It was not given {name}, because this run has worked with content from outside that nobody \
                 accepted. Someone with write access can accept that content. Then run all of it again."
            )));
        }
        if let Some(t) = crate::deploy::may_use(v, run)?
            && let Some(s) = v.get::<Secret>(&key(&t.place, Some(&t.name), name))?
        {
            all.push(s);
            continue;
        }
        let Some(s) = find(v, &run.place, name)? else {
            return Ok(Err(format!(
                "There is no secret called {name} here. Someone who manages {} can add it. One that belongs to a \
                 target is only given to deployments to it.",
                run.place.0
            )));
        };
        if !s.branches.is_empty() && !branch(run).is_some_and(|b| s.branches.iter().any(|p| crate::expr::matches(p, b)))
        {
            return Ok(Err(format!("{name} is only for runs started by a change of {}.", s.branches.join(" or "))));
        }
        all.push(s);
    }
    Ok(Ok(all))
}

/// Records that a step is given its secrets, or says why it is not.
pub fn give(tx: &mut Tx, doing: &Doing, i: usize) -> Result<Result<(), String>, Fault> {
    let all = match allowed(tx, doing, i)? {
        Ok(all) => all,
        Err(why) => return Ok(Err(why)),
    };
    for s in all {
        let used = SecretUsed { secret: s.id.clone(), run: doing.run.id.clone(), step: doing.steps[i].id.clone() };
        tx.emit(&s.place, &subject(&s), &used)?;
        tx.put(&Secret { used_at: Some(tx.now()), ..s })?;
    }
    Ok(Ok(()))
}

/// The values themselves, for whoever carries out this attempt and while it lasts. Checked again,
/// because the run may have read something untrusted since. Runs as the system.
pub fn values(v: &View, a: &Attempt) -> Result<BTreeMap<String, String>, Fault> {
    let doing = Doing::to_look(v, a)?;
    let Some(i) = doing.live(a) else {
        return Err(Fault::conflict("This step is no longer yours, so its secrets are not either."));
    };
    allowed(v, &doing, i)?.map_err(Fault::conflict)?.into_iter().map(|s| Ok((s.name.clone(), open(v, &s)?))).collect()
}
/// The value that Plumbline itself checks signatures with. It leaves nowhere.
pub(crate) fn shared(v: &View, place: &Scope, name: &str) -> Result<Option<String>, Fault> {
    find(v, place, name)?.map(|s| open(v, &s)).transpose()
}
fn open(v: &View, s: &Secret) -> Result<String, Fault> {
    let sealed = v.get::<Sealed>(&s.id)?.ok_or_else(|| Fault::Broken("a secret has no value".into()))?;
    v.service::<Vault>()?.open(&s.id, &sealed.value)
}

/// Hides in some text the secrets that a step names, whether or not it was given them.
pub fn hidden(v: &View, doing: &Doing, i: usize, text: &str) -> Result<String, Fault> {
    let mut all = Vec::new();
    for s in crate::entrusted::of_run(v, &doing.run)?.unwrap_or_default() {
        all.push(open(v, &s)?);
    }
    let target = crate::deploy::may_use(v, &doing.run)?;
    for name in &doing.step(i)?.secrets {
        let own = target.as_ref().map(|t| v.get::<Secret>(&key(&t.place, Some(&t.name), name))).transpose()?.flatten();
        for s in own.into_iter().chain(find(v, &doing.run.place, name)?) {
            all.push(open(v, &s)?);
        }
    }
    let text = crate::proofs::hidden(v, doing.step(i)?, text.to_owned());
    if all.is_empty() { Ok(text) } else { Hider::text(&all, &text).map_err(Fault::Broken) }
}
