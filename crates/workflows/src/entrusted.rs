//! Secrets in workbenches (CI-20). A workbench has none, unless a person who manages the repository
//! allows one for a certain person there. That person can then read it, which the one who allows it is
//! told and has to say.
//!
//! What workbenches are like decides which programs run with the secret. So it holds only for what they
//! were like when it was allowed, and has to be allowed again after a change of that. A workbench that
//! has something from outside is never given any (G14).

use crate::doors::{Door, load};
use crate::engine::version;
use crate::model::*;
use crate::ops::{Done, operation};
use crate::secrets::{Secret, find};
use crate::workbenches;
use kernel::log::sha256_hex;
use kernel::record::index;
use kernel::tx::Page;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

pub(crate) fn register(r: Registry) -> Registry {
    r.query::<List>().command::<Allow>().command::<Take>().event::<SecretEntrusted>().event::<SecretTaken>()
}

#[derive(Serialize, JsonSchema)]
pub struct SecretEntrusted {
    pub secret: String,
    pub member: String,
}
impl EventType for SecretEntrusted {
    const KIND: &'static str = "secret.entrusted";
    const ABOUT: &'static str = "Someone may have a secret in their workbenches, and read it.";
}
#[derive(Serialize, JsonSchema)]
pub struct SecretTaken {
    pub secret: String,
    pub member: String,
}
impl EventType for SecretTaken {
    const KIND: &'static str = "secret.taken";
    const ABOUT: &'static str = "Someone gets a secret in their workbenches no more.";
}

/// Someone who may have a secret in their workbenches in a repository.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Entrusted {
    pub place: Scope,
    pub member: String,
    pub secret: String,
    pub name: String,
    pub by: Author,
    pub at: u64,
    /// A sum of what workbenches of the repository were like when this was allowed.
    pub like: String,
}
impl Record for Entrusted {
    const TABLE: &'static str = "workbench_secret";
    const WRITE: Level = Level::Manage;
    type Key = (String, String, String);
    fn key(&self) -> Self::Key {
        (self.place.0.clone(), self.member.clone(), self.secret.clone())
    }
    fn scope(&self) -> Scope {
        self.place.clone()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        vec![index("place", (&self.place.0, &self.name)), index("secret", (&self.secret,))]
    }
}

/// Everything about a workbench that a workflow says: what runs in it, and what it reaches.
fn sum(d: &crate::definition::Definition, at: u64) -> String {
    let step = usize::try_from(at).ok().and_then(|at| d.steps.get(at));
    sha256_hex(json!({ "step": step, "may": d.may }).to_string().as_bytes())
}
fn like(v: &View, place: &Scope) -> Result<Option<String>, Fault> {
    let now = v.as_system("a sum of it says nothing", |v| workbenches::settings(v, place))?;
    Ok(now.map(|(_, d, at)| sum(&d, at)))
}

/// The secrets that this workbench is given when it starts.
pub(crate) fn of(v: &View, d: &Door, untrusted: bool) -> Result<Vec<Secret>, Fault> {
    let mut all = Vec::new();
    let allowed = v.list::<Entrusted>(&(&d.place.0, &d.opened_by.member), None, usize::MAX)?.items;
    if allowed.is_empty() {
        return Ok(all);
    }
    // Whoever cannot change the code any more has lost it too.
    if v.level_for(&Actor::member(&d.opened_by.member, "run"), &d.place)? < Level::Write {
        return Ok(all);
    }
    let like = sum(&version(v, &d.workflow, d.version)?.definition, d.at);
    let branch = d.branch.as_deref().unwrap_or_default();
    for e in allowed {
        if !rules::trust::may_have_secret(e.like == like, untrusted) {
            continue;
        }
        let Some(s) = find(v, &d.place, &e.name)?.filter(|s| s.id == e.secret) else { continue };
        if s.branches.is_empty() || s.branches.iter().any(|p| crate::expr::matches(p, branch)) {
            all.push(s);
        }
    }
    Ok(all)
}
/// The same for the run of a workbench, and nothing for any other run.
pub(crate) fn of_run(v: &View, run: &Run) -> Result<Option<Vec<Secret>>, Fault> {
    let Some(b) = run.behind.as_ref().filter(|b| b.kind == crate::doors::DoorKind::Workbench) else {
        return Ok(None);
    };
    let untrusted = run.untrusted || v.is_untrusted_run(&run.id)?;
    of(v, &load(v, &b.door)?, untrusted).map(Some)
}
/// A secret that is removed is nobody's any more. Runs as the system.
pub(crate) fn gone(tx: &mut Tx, secret: &str) -> Result<(), Fault> {
    for e in tx.by::<Entrusted>("secret", &(secret,), None, usize::MAX)?.items {
        tx.remove(&e)?;
    }
    Ok(())
}

operation!(Allow: AllowIn => Done, "workbenches.allow_secret", "Allow secret in workbenches", "Lets one person have a secret in their workbenches in a repository. They will be able to read its value, and so will every program that runs there. Takes a person who manages the repository and the secret, signed in themselves.", NEEDS_PERSON);
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkbenchAllowSecretIn")]
pub struct AllowIn {
    pub repo: String,
    /// Who opens the workbenches. A person who can change the repository.
    pub member: String,
    /// The name of a secret of the repository, or of the organization.
    pub secret: String,
    /// Say `true` once you know that they will be able to read the value and keep it.
    #[serde(default)]
    pub they_can_read_it: bool,
}
impl Command for Allow {
    fn run(tx: &mut Tx, i: AllowIn) -> Result<Done, Fault> {
        let place = Scope::repo(&i.repo);
        tx.require(&place, Level::Manage)?;
        let s = find(tx, &place, &i.secret)?.ok_or_else(|| Fault::not_found("such secret for this repository"))?;
        if !i.they_can_read_it {
            return Err(Fault::invalid(format!(
                "Whoever has {} in a workbench can read its value and keep it, and programs there can too. If that is right, confirm it and ask again.",
                s.name
            )));
        }
        let why = "With this, someone can read the value of a secret, so a person who manages the repository and the secret has to allow it, signed in themselves.";
        for at in [&place, &s.place] {
            crate::person::allow(tx, Action::AllowSecret, at, why)?;
        }
        let m = tx.get::<Member>(&i.member)?.ok_or_else(|| Fault::not_found("such member"))?;
        let who = Actor::member(&m.id, "run");
        let level = tx.as_system("whoever allows it manages the repository", |tx| tx.level_for(&who, &place))?;
        if m.kind != MemberKind::Person || level < Level::Write {
            return Err(Fault::conflict(
                "Only a person who can change the repository can have a secret in their workbenches there.",
            ));
        }
        let Some(like) = like(tx, &place)? else {
            return Err(Fault::conflict(
                "Nothing says yet what workbenches of this repository are like. Open one first, look at its workflow, and then allow the secret.",
            ));
        };
        let e =
            Entrusted { place, member: m.id, secret: s.id, name: s.name, by: tx.actor().author(), at: tx.now(), like };
        tx.put(&e)?;
        let told = SecretEntrusted { secret: e.secret.clone(), member: e.member };
        tx.emit(&e.place, &format!("secret:{}", e.secret), &told)?;
        Ok(Done {})
    }
}

operation!(Take: TakeIn => Done, "workbenches.take_secret", "Take secret away", "Gives someone a secret in their workbenches no more, from the next time they open one. They may have read its value, so save a new one if they must not know it.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkbenchTakeSecretIn")]
pub struct TakeIn {
    pub repo: String,
    pub member: String,
    /// The name of the secret.
    pub secret: String,
}
impl Command for Take {
    fn run(tx: &mut Tx, i: TakeIn) -> Result<Done, Fault> {
        let place = Scope::repo(&i.repo);
        tx.require(&place, Level::Manage)?;
        let all = tx.list::<Entrusted>(&(&place.0, &i.member), None, usize::MAX)?.items;
        let e =
            all.into_iter().find(|e| e.name == i.secret).ok_or_else(|| Fault::not_found("such secret of theirs"))?;
        tx.remove(&e)?;
        let told = SecretTaken { secret: e.secret.clone(), member: e.member };
        tx.emit(&e.place, &format!("secret:{}", e.secret), &told)?;
        Ok(Done {})
    }
}

/// Someone who may have a secret, as it is now.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkbenchSecret")]
pub struct Now {
    #[serde(flatten)]
    pub entrusted: Entrusted,
    /// Workbenches of the repository are still like when it was allowed. If not, they do not have it
    /// until someone allows it again.
    pub holds: bool,
}
operation!(List: ListIn => Page<Now>, "workbenches.secrets", "Secrets in workbenches", "Who may have which secret in their workbenches, and who allowed it. Never the values. Of every repository you can see, if you name none.");
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "WorkbenchSecretsIn")]
pub struct ListIn {
    /// Such as `repo:k3f9`.
    #[serde(default)]
    pub place: Option<Scope>,
    #[serde(default)]
    pub after: Option<String>,
}
impl Query for List {
    fn run(v: &View, i: ListIn) -> Result<Page<Now>, Fault> {
        let page = crate::ops::in_places::<Entrusted>(v, i.place.as_ref(), i.after.as_deref())?;
        let now = |e: Entrusted| {
            let holds = like(v, &e.place)?.is_some_and(|l| l == e.like);
            Ok::<_, Fault>(Now { entrusted: e, holds })
        };
        Ok(Page { items: page.items.into_iter().map(now).collect::<Result<_, _>>()?, next: page.next })
    }
}
