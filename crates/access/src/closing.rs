//! Deleting an organization (ACC-13): it stops at once, an owner can bring it back for 30 days, and
//! then all of it is erased. What a closed organization refuses is in [`kernel::closing`].

use crate::account::across::member_of;
use crate::account::model::{Belongs, Gone, Listed};
use crate::model::{OrganizationClosed, OrganizationRestored, operation};
use kernel::access::Organization;
use kernel::closing::Closing;
use kernel::op::{ACCOUNTS, RefusalCode};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const DAY: u64 = 24 * 3_600_000;
/// How long an owner can bring it back.
pub const DAYS: u64 = 30;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteOrganizationIn {
    /// The organization's name, written out, so that this is not done by accident.
    pub name: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OrganizationDeleted {
    /// Until then an owner can restore it.
    pub restorable_until: u64,
}
operation!(DeleteOrganization: DeleteOrganizationIn => OrganizationDeleted, "access.delete_organization", "Delete organization", "Deletes the organization with everything in it. It stops at once for everyone. An owner can restore it for 30 days with `account.restore_organization`. Then all of it is erased for good. Export what you want to keep first. Only an owner can do this.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for DeleteOrganization {
    fn run(tx: &mut Tx, i: DeleteOrganizationIn) -> Result<OrganizationDeleted, Fault> {
        let me = tx.actor().member.clone();
        let me = tx.get::<Member>(&me)?.filter(|m| m.active && m.role == Role::Owner && !m.is_agent());
        let Some(me) = me else {
            return Err(Fault::refuse(RefusalCode::Forbidden, "Only an owner can delete the organization."));
        };
        tx.allow(Action::ChangeAccess, &Scope::org())?;
        if tx.is_held()? {
            return Err(Fault::conflict(
                "Something here is under a legal hold, so nothing can be erased. End every hold first, under Legal holds.",
            ));
        }
        if me.account.is_none() {
            return Err(Fault::conflict(
                "You have no account of your own here, so you could not restore it. Ask an owner who signs in.",
            ));
        }
        let o = tx.get::<Organization>(&())?.ok_or_else(|| Fault::not_found("such organization"))?;
        if i.name.trim() != o.name {
            return Err(Fault::invalid(format!("Write its name, {}, exactly as it is, to delete it.", o.name)));
        }
        let c = Closing { by: tx.actor().author(), at: tx.now(), until: tx.now() + DAYS * DAY, over: false };
        tx.emit(&Scope::org(), "organization", &OrganizationClosed { until: c.until })?;
        // Last, because nothing is allowed after it.
        tx.as_system("they may, and it is closed from here on", |tx| tx.put(&c))?;
        Ok(OrganizationDeleted { restorable_until: c.until })
    }
}

/// Brings it back for one of its owners. For the worker that carries this over from their account.
pub(crate) fn restore(tx: &mut Tx, account: &str) -> Result<(), Fault> {
    let c = tx.get::<Closing>(&())?;
    let owner = member_of(tx, account)?.is_some_and(|m| m.active && m.role == Role::Owner);
    match c {
        _ if !owner => Err(Fault::refuse(RefusalCode::Forbidden, "Only an owner can restore an organization.")),
        Some(c) if c.over || c.until <= tx.now() => {
            Err(Fault::conflict("It is too late. This organization is being erased."))
        }
        Some(c) => {
            tx.remove(&c)?;
            tx.emit(&Scope::org(), "organization", &OrganizationRestored {})
        }
        // Asked twice.
        None => Ok(()),
    }
}

/// Erases an organization whose time is over. Each step can be done again: first nobody can bring it
/// back, then the accounts forget it, and only then is it gone, because after that nobody knows whose
/// it was. Its files go when nothing else needs them.
pub(crate) fn work(engine: &Engine, realm: &str, now: u64) -> Result<bool, Fault> {
    if realm == ACCOUNTS {
        return Ok(false);
    }
    let look = |v: &View| v.as_system("whether it is time", |v| v.get::<Closing>(&()));
    let Some(c) = engine.look(realm, Actor::nobody("system"), now, look)?.0.filter(|c| c.until <= now) else {
        return Ok(false);
    };
    if !c.over {
        engine.system(realm, "organization.erase", now, |tx| {
            if let Some(c) = tx.get::<Closing>(&())?.filter(|c| c.until <= tx.now()) {
                tx.put(&Closing { over: true, ..c })?;
            }
            Ok(Value::Null)
        })?;
    }
    let accounts = |v: &View| {
        v.as_system("everyone who was in it", |v| {
            let all = v.list::<Member>(&(), None, usize::MAX)?.items;
            Ok(all.into_iter().filter_map(|m| m.account).collect::<Vec<_>>())
        })
    };
    let accounts = engine.look(realm, Actor::nobody("system"), now, accounts)?.0;
    let org = realm.to_owned();
    engine.system(ACCOUNTS, "organization.forgotten", now, move |tx| {
        for a in accounts {
            if let Some(b) = tx.get::<Belongs>(&(a, org.clone()))? {
                tx.remove(&b)?;
            }
        }
        if let Some(l) = tx.get::<Listed>(&org)? {
            tx.remove(&l)?;
        }
        let at = tx.now();
        tx.put(&Gone { org, at })?;
        Ok(Value::Null)
    })?;
    engine.erase(realm)
}
/// Whether an account's copy may still be made: not of an organization that is gone.
pub(crate) fn is_gone(tx: &Tx, org: &str) -> Result<bool, Fault> {
    tx.is_taken::<Gone>(&org.to_owned())
}
