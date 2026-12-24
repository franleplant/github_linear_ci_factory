//! What crosses between the accounts and the organizations. Each is a log of its own, so nothing
//! commits in both at once: one asks through its outbox, a worker carries it over, and carrying
//! it twice changes nothing more.

use super::model::*;
use super::ops::finish_deletion;
use crate::closing;
use crate::invitations::{Joining, accept};
use crate::members::{self, Founder};
use crate::model::{InvitationAccepted, MemberAdded, MemberRemoved};
use crate::model::{OrganizationChanged, OrganizationClosed, OrganizationRestored};
use kernel::closing::Closing;
use kernel::engine::Engine;
use kernel::op::ACCOUNTS;
use kernel::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const CREATE: &str = "organization.create";
pub const JOIN: &str = "organization.join";
pub const RESTORE: &str = "organization.restore";
const COPY: &str = "membership.copy";
const DELETE: &str = "account.delete";
/// Longer than any of it takes.
const HOLD: u64 = MINUTE;

pub fn register(r: Registry) -> Registry {
    r.effect(CREATE, answered)
        .effect(JOIN, answered)
        .effect(RESTORE, answered)
        .effect(COPY, |_, _, _| Ok(()))
        .effect(DELETE, |tx, payload, result| {
            let list = |v: &Value| serde_json::from_value::<Vec<String>>(v.clone()).unwrap_or_default();
            finish_deletion(
                tx,
                payload["account"].as_str().unwrap_or_default(),
                list(&result["needs_owner"]),
                &list(&result["left"]),
            )
        })
        .timer("account.forget", forget)
        .reaction(copy)
        .worker("accounts", work)
        .worker("erasing", closing::work)
}
pub(super) fn delete(tx: &mut Tx, account: &str) -> Result<(), Fault> {
    // A moment later if it has to look again.
    let at = tx.now() + 1000;
    tx.effect(DELETE, &Scope::member(account), json!({ "account": account }), at)?;
    Ok(())
}

/// Asks for the copy of a membership, or of the organization's name, to be brought up to date.
fn copy(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let about = match e.kind.as_str() {
        MemberAdded::KIND | MemberRemoved::KIND | InvitationAccepted::KIND => {
            let id = e.data["member"].as_str().unwrap_or_default().to_owned();
            match tx.get::<Member>(&id)?.and_then(|m| m.account) {
                Some(account) => json!({ "account": account, "member": id }),
                None => return Ok(()),
            }
        }
        OrganizationChanged::KIND | OrganizationClosed::KIND | OrganizationRestored::KIND => json!({}),
        _ => return Ok(()),
    };
    let now = tx.now();
    tx.effect(COPY, &Scope::org(), about, now)?;
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Asked {
    account: String,
    org: String,
    /// The person's.
    name: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    hash: Option<String>,
    #[serde(default)]
    invitation: Option<String>,
}

/// What an organization answered to someone who creates or joins it.
fn answered(tx: &mut Tx, payload: &Value, result: &Value) -> Result<(), Fault> {
    let a: Asked = serde_json::from_value(payload.clone())?;
    let Some(mut w) = tx.get::<Waiting>(&(a.account.clone(), a.org.clone()))? else { return Ok(()) };
    match result["refused"].as_str() {
        Some(why) => {
            w.refused = Some(why.into());
            tx.put(&w)
        }
        None => tx.remove(&w),
    }
}

/// The active member behind an account.
pub fn member_of(view: &View, account: &str) -> Result<Option<Member>, Fault> {
    Ok(view.by::<Member>("account", &(account,), None, 1)?.items.into_iter().next())
}

/// Does one thing that waits in this log, if any does.
fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    if realm != ACCOUNTS {
        let Some(e) = engine.take_effect(realm, COPY, "accounts", HOLD, now)? else { return Ok(false) };
        carry(engine, realm, e.payload["account"].as_str(), now)?;
        return engine.finish_effect(realm, &e, Value::Null, now).map(|_| true);
    }
    for kind in [CREATE, JOIN, RESTORE] {
        if let Some(e) = engine.take_effect(realm, kind, "accounts", HOLD, now)? {
            let a: Asked = serde_json::from_value(e.payload.clone())?;
            let org = a.org.clone();
            let refused = match ask(engine, kind, a, now) {
                Ok(account) => {
                    // So that it is there as soon as nothing waits any more.
                    carry(engine, &org, Some(&account), now)?;
                    Value::Null
                }
                Err(Fault::Refused(r)) => json!({ "refused": r.message }),
                Err(e) => return Err(e),
            };
            return engine.finish_effect(realm, &e, refused, now).map(|_| true);
        }
    }
    if let Some(e) = engine.take_effect(realm, DELETE, "accounts", HOLD, now)? {
        let account = e.payload["account"].as_str().unwrap_or_default().to_owned();
        let result = leave_all(engine, &account, now)?;
        return engine.finish_effect(realm, &e, result, now).map(|_| true);
    }
    Ok(false)
}

fn ask(engine: &Engine, kind: &str, a: Asked, now: u64) -> Result<String, Fault> {
    let (account, org) = (a.account.clone(), a.org.clone());
    if kind == CREATE {
        let run = move |tx: &mut Tx| {
            // Someone asked twice, because a worker stopped halfway.
            if member_of(tx, &a.account)?.is_some_and(|m| m.role == Role::Owner && m.created_by.is_none())
                && tx.list::<Member>(&(), None, 2)?.items.len() == 1
            {
                return Ok(Value::Null);
            }
            members::found(tx, a.title.as_deref().unwrap_or(&a.org), &a.name, Founder::Account(a.account.clone()))
                .map(|_| Value::Null)
                .map_err(|f| match f {
                    Fault::Refused(_) => Fault::conflict("This handle is taken. Choose another."),
                    other => other,
                })
        };
        engine.system(&org, "org.found", now, run)?;
        return Ok(account);
    }
    // Asking a log that does not exist would begin it.
    let none = || Fault::not_found(if kind == RESTORE { "such organization" } else { "open invitation for you" });
    if org == ACCOUNTS || !engine.realms()?.contains(&org) {
        return Err(none());
    }
    if kind == RESTORE {
        let who = a.account.clone();
        engine.system(&org, "org.restore", now, move |tx| closing::restore(tx, &who).map(|()| Value::Null))?;
        return Ok(account);
    }
    let who = a.account.clone();
    let emails = engine
        .look(ACCOUNTS, Actor::nobody("system"), now, move |v| {
            v.as_system("for the invitation to check", |v| Ok(v.get::<Account>(&who)?.map(|a| a.emails)))
        })?
        .0
        .ok_or_else(none)?;
    let j = Joining { account: a.account, name: a.name, emails, hash: a.hash, invitation: a.invitation };
    let run = move |tx: &mut Tx| {
        // Joining again after having joined is not a mistake: the invitation is used up either way.
        match accept(tx, &j) {
            Err(Fault::Refused(r)) if r.code == op::RefusalCode::NotFound => {
                let is_in = member_of(tx, &j.account)?.is_some_and(|m| m.active && m.role != Role::Outsider);
                if is_in { Ok(Value::Null) } else { Err(Fault::Refused(r)) }
            }
            other => other.map(|_| Value::Null),
        }
    };
    engine.system(&org, "org.join", now, run)?;
    Ok(account)
}

/// Copies what an organization's log says now, with how far it had come.
fn carry(engine: &Engine, org: &str, account: Option<&str>, now: u64) -> Result<(), Fault> {
    let ((name, member, closing), at) = engine.look(org, Actor::nobody("system"), now, |v| {
        v.as_system("only the person is shown it", |v| {
            let name = v.list::<Organization>(&(), None, 1)?.items.into_iter().next().map(|o| o.name);
            let closing = v.get::<Closing>(&())?.map(|c| c.until);
            Ok((name, account.map(|a| member_of(v, a)).transpose()?.flatten(), closing))
        })
    })?;
    let (org, account) = (org.to_owned(), account.map(str::to_owned));
    engine.system(ACCOUNTS, "membership.copied", now, move |tx| {
        if closing::is_gone(tx, &org)? {
            return Ok(Value::Null);
        }
        if tx.get::<Listed>(&org)?.is_none_or(|l| l.at < at) {
            tx.put(&Listed { org: org.clone(), name: name.unwrap_or_else(|| org.clone()), at, closing })?;
        }
        if let (Some(account), Some(m)) = (account, member)
            // Not for someone who is gone.
            && tx.is_taken::<Account>(&account)?
            && tx.get::<Belongs>(&(account.clone(), org.clone()))?.is_none_or(|b| b.at < at)
        {
            let active = m.active && m.role != Role::Outsider;
            tx.put(&Belongs { account, org, member: m.id, active, at })?;
        }
        Ok(Value::Null)
    })?;
    Ok(())
}

/// What someone is called once they deleted their account (ACC-10).
pub const NEUTRAL: &str = "Former member";

/// Ends every membership, or none if an organization would be left without an owner.
fn leave_all(engine: &Engine, account: &str, now: u64) -> Result<Value, Fault> {
    let mut left = Vec::new();
    let mut needs_owner = Vec::new();
    // Every organization is asked, because the copy may be behind.
    for org in engine.realms()?.into_iter().filter(|r| r != ACCOUNTS) {
        let look = |v: &View| {
            v.as_system("whether they can leave", |v| {
                let Some(m) = member_of(v, account)? else { return Ok(None) };
                // One that is being deleted needs nobody any more.
                Ok(Some(members::is_needed_owner(v, &m) && v.get::<Closing>(&())?.is_none()))
            })
        };
        match engine.look(&org, Actor::nobody("system"), now, look)?.0 {
            Some(true) => needs_owner.push(org),
            // Also if they left when this was tried before, and the answer was lost.
            None | Some(false) => left.push(org),
        }
    }
    if needs_owner.is_empty() {
        for org in &left {
            let a = account.to_owned();
            engine.system(org, "account.deleted", now, move |tx| {
                if let Some(m) = member_of(tx, &a)? {
                    members::leave_for_good(tx, m, NEUTRAL)?;
                }
                Ok(Value::Null)
            })?;
        }
    }
    Ok(json!({ "left": left, "needs_owner": needs_owner }))
}
