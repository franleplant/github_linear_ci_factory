use super::model::*;
use super::ways::{self, account, passkeys, sessions};
use crate::members::Handle;
use crate::model::{Nothing, forbidden, named};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

/// Declares an operation on the account of whoever asks, and not on an organization.
macro_rules! personal {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $extra:ident)*) => {
        crate::model::operation!($name: $in => $out, $op, $title, $about, PERSONAL $(, $extra)*);
    };
}

fn mine(view: &View) -> Result<Account, Fault> {
    view.require(&Scope::member(&view.actor().member), Level::Read)?;
    account(view, &view.actor().member.clone())
}
fn name_of(view: &View, id: &String) -> Result<String, Fault> {
    let m = view.as_system("their own name", |v| v.get::<Member>(id))?;
    Ok(m.map(|m| m.name).unwrap_or_default())
}
fn to_change(view: &View) -> Result<Account, Fault> {
    view.require(&Scope::member(&view.actor().member), Level::Manage)?;
    mine(view)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct PasskeyInfo {
    pub id: String,
    pub name: String,
    /// Milliseconds since 1970, as are the others.
    pub created: u64,
    pub last_used: u64,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AccountInfo {
    pub id: String,
    pub name: String,
    pub emails: Vec<String>,
    pub passkeys: Vec<PasskeyInfo>,
    pub password: bool,
    pub recovery_code: bool,
    /// Someone who has only the email address gets the account at this time, unless you stop it.
    pub recovering: Option<u64>,
    /// The organization whose single sign-on made this account.
    pub made_by: Option<String>,
    pub deletion: Option<Deletion>,
}
personal!(Me: Nothing => AccountInfo, "account.me", "Your account", "Your name, addresses, and ways to sign in, in every organization.");
impl Query for Me {
    fn run(view: &View, _: Nothing) -> Result<AccountInfo, Fault> {
        let a = mine(view)?;
        let name = name_of(view, &a.id)?;
        let passkeys = passkeys(view, &a.id)?
            .into_iter()
            .map(|p| PasskeyInfo { id: p.id, name: p.name, created: p.created, last_used: p.last_used })
            .collect();
        Ok(AccountInfo {
            name,
            passkeys,
            password: a.password.is_some(),
            recovery_code: a.recovery.is_some(),
            id: a.id,
            emails: a.emails,
            recovering: a.recovering,
            made_by: a.made_by,
            deletion: a.deletion,
        })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RenameIn {
    pub name: String,
}
personal!(Edit: RenameIn => Nothing, "account.edit", "Edit your name", "Changes the name new organizations know you by. Your name in an organization you are in is changed there.");
impl Command for Edit {
    fn run(tx: &mut Tx, i: RenameIn) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        let name = named(&i.name)?;
        tx.as_system("their own name", |tx| match tx.get::<Member>(&a.id)? {
            Some(m) => tx.put(&Member { name, ..m }),
            None => Ok(()),
        })?;
        Ok(Nothing {})
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Mine {
    /// Its name in addresses.
    pub org: String,
    pub name: String,
    /// Who you are there.
    pub member: String,
    /// It is being deleted. Until then an owner can restore it with `account.restore_organization`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restorable_until: Option<u64>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Pending {
    pub org: String,
    /// Why it did not work. Being worked on, if left out.
    pub refused: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Organizations {
    pub organizations: Vec<Mine>,
    /// Those you are creating or joining.
    pub waiting: Vec<Pending>,
}
personal!(ListOrganizations: Nothing => Organizations, "account.organizations", "Your organizations", "The organizations you are in, and those you are creating or joining.");
impl Query for ListOrganizations {
    fn run(view: &View, _: Nothing) -> Result<Organizations, Fault> {
        let a = mine(view)?;
        let mut organizations = Vec::new();
        for b in view.list::<Belongs>(&(&a.id,), None, 1000)?.items {
            if b.active {
                let listed = view.as_system("its name, for a member", |v| v.get::<Listed>(&b.org))?;
                let restorable_until = listed.as_ref().and_then(|l| l.closing);
                let name = listed.map_or_else(|| b.org.clone(), |l| l.name);
                organizations.push(Mine { org: b.org, name, member: b.member, restorable_until });
            }
        }
        let waiting = view.list::<Waiting>(&(&a.id,), None, 1000)?.items;
        let waiting = waiting.into_iter().map(|w| Pending { org: w.org, refused: w.refused }).collect();
        Ok(Organizations { organizations, waiting })
    }
}

fn wait(tx: &mut Tx, a: &Account, org: &str, kind: &'static str, more: serde_json::Value) -> Result<Nothing, Fault> {
    let (name, org) = (name_of(tx, &a.id)?, org.to_owned());
    if tx.get::<Waiting>(&(a.id.clone(), org.clone()))?.is_some_and(|w| w.refused.is_none()) {
        return Err(Fault::conflict("This is being worked on already. Look again in a moment."));
    }
    tx.as_system("their own", |tx| count(tx, &format!("orgs:{}", a.id), 20, HOUR))?;
    tx.put(&Waiting { account: a.id.clone(), org: org.clone(), refused: None })?;
    let mut payload = json!({ "account": a.id, "name": name, "org": org });
    if let (Some(p), serde_json::Value::Object(more)) = (payload.as_object_mut(), more) {
        p.extend(more);
    }
    let now = tx.now();
    tx.effect(kind, &Scope::member(&a.id), payload, now)?;
    Ok(Nothing {})
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateOrganizationIn {
    pub name: String,
    /// Short lower-case name used in addresses, such as `acme`. Cannot be changed.
    pub handle: String,
}
personal!(CreateOrganization: CreateOrganizationIn => Nothing, "account.create_organization", "New organization", "Creates an organization, with you as its owner. It is among your organizations a moment later.");
impl Command for CreateOrganization {
    fn run(tx: &mut Tx, i: CreateOrganizationIn) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        let title = named(&i.name)?;
        if !Handle::fits(&i.handle) {
            return Err(Fault::invalid(
                "A handle has 1 to 40 lower-case letters, digits or dashes, and starts with a letter.",
            ));
        }
        if RESERVED.contains(&i.handle.as_str()) {
            return Err(Fault::invalid("Plumbline uses this handle itself. Choose another."));
        }
        if tx.is_taken::<Gone>(&i.handle)? {
            return Err(Fault::conflict("An organization that was deleted had this handle. Choose another."));
        }
        wait(tx, &a, &i.handle, super::across::CREATE, json!({ "title": title }))
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RestoreOrganizationIn {
    pub org: String,
}
personal!(RestoreOrganization: RestoreOrganizationIn => Nothing, "account.restore_organization", "Restore organization", "Brings back an organization that is being deleted, as it was. A moment later it works again. Only for its owners.");
impl Command for RestoreOrganization {
    fn run(tx: &mut Tx, i: RestoreOrganizationIn) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        if tx.get::<Belongs>(&(a.id.clone(), i.org.clone()))?.is_none_or(|b| !b.active) {
            return Err(Fault::not_found("such organization among yours"));
        }
        wait(tx, &a, &i.org, super::across::RESTORE, json!({}))
    }
}
/// First parts of addresses that are not organizations.
const RESERVED: [&str; 18] = [
    op::ACCOUNTS,
    "account",
    "api",
    "assets",
    "auth",
    "files",
    "git",
    "health",
    "help",
    "hooks",
    "join",
    "machines",
    "mcp",
    "new",
    "oauth",
    "scim",
    "sign-in",
    "sign-out",
];

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct JoinIn {
    pub org: String,
    /// The secret in the link you were given.
    #[serde(default)]
    pub secret: Option<String>,
    /// The invitation you were sent by email. It is for one of your own addresses.
    #[serde(default)]
    pub invitation: Option<String>,
}
personal!(Join: JoinIn => Nothing, "account.join", "Join organization", "Accepts an invitation. The organization is among yours a moment later, or says there why not.");
impl Command for Join {
    fn run(tx: &mut Tx, i: JoinIn) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        if i.secret.is_none() == i.invitation.is_none() {
            return Err(Fault::invalid("Give either the secret in the link or the invitation."));
        }
        let hash = i.secret.map(|s| log::sha256_hex(s.as_bytes()));
        wait(tx, &a, &i.org, super::across::JOIN, json!({ "hash": hash, "invitation": i.invitation }))
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Device {
    pub device: String,
    /// What the browser says it is.
    pub name: String,
    pub created: u64,
    /// To within five minutes.
    pub last_used: u64,
    /// Signed in through this organization, and good only there.
    pub only: Option<String>,
    /// The one you are asking from.
    pub this: bool,
}
personal!(Devices: Nothing => Vec<Device>, "account.devices", "Signed-in devices", "Where you are signed in, and when each was last used. Programs with an access token are listed with the tokens of each organization.");
impl Query for Devices {
    fn run(view: &View, _: Nothing) -> Result<Vec<Device>, Fault> {
        let a = mine(view)?;
        let mut all: Vec<Device> = sessions(view, &a.id)?
            .into_iter()
            .filter(|s| s.is_live(view.now()))
            .map(|s| Device {
                this: view.actor().device == Some(s.id()),
                device: s.id(),
                name: s.device,
                created: s.created,
                last_used: s.last_used,
                only: s.only,
            })
            .collect();
        all.sort_by_key(|d| (!d.this, std::cmp::Reverse(d.last_used)));
        Ok(all)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SignOutIn {
    /// One of your devices. All but the one you ask from, if left out.
    #[serde(default)]
    pub device: Option<String>,
}
personal!(SignOut: SignOutIn => Nothing, "account.sign_out", "Sign out", "Signs out one device, or every other device, at once.", DESTRUCTIVE);
impl Command for SignOut {
    fn run(tx: &mut Tx, i: SignOutIn) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        let this = tx.actor().device.clone();
        let mut found = false;
        for s in sessions(tx, &a.id)? {
            if i.device.as_ref().map_or(this != Some(s.id()), |d| *d == s.id()) {
                found = true;
                tx.remove(&s)?;
                say(tx, &a.id, &SignedOut { device: s.id() })?;
            }
        }
        if i.device.is_some() && !found { Err(Fault::not_found("such device")) } else { Ok(Nothing {}) }
    }
}

fn keeps_a_way_in(view: &View, a: &Account) -> Result<(), Fault> {
    let linked = !view.by::<Link>("account", &(&a.id,), None, 1)?.items.is_empty();
    if a.password.is_none() && passkeys(view, &a.id)?.is_empty() && !linked {
        return Err(Fault::conflict("This is the only way you can sign in. Add another first."));
    }
    Ok(())
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichPasskey {
    pub passkey: String,
}
personal!(RemovePasskey: WhichPasskey => Nothing, "account.remove_passkey", "Remove passkey", "Stops a passkey from signing you in.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for RemovePasskey {
    fn run(tx: &mut Tx, i: WhichPasskey) -> Result<Nothing, Fault> {
        let a = to_change(tx)?;
        let p = tx.get::<Passkey>(&i.passkey)?.ok_or_else(|| Fault::not_found("such passkey"))?;
        tx.remove(&p)?;
        keeps_a_way_in(tx, &a)?;
        say(tx, &a.id, &WayInRemoved { what: "passkey".into() })?;
        tell(tx, &a, &Mail::Changed { what: Change::PasskeyRemoved })?;
        Ok(Nothing {})
    }
}
personal!(RemovePassword: Nothing => Nothing, "account.remove_password", "Remove password", "Stops your password from signing you in.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for RemovePassword {
    fn run(tx: &mut Tx, _: Nothing) -> Result<Nothing, Fault> {
        let mut a = to_change(tx)?;
        if a.password.take().is_none() {
            return Err(Fault::conflict("You have no password."));
        }
        keeps_a_way_in(tx, &a)?;
        tx.put(&a)?;
        say(tx, &a.id, &WayInRemoved { what: "password".into() })?;
        tell(tx, &a, &Mail::Changed { what: Change::PasswordRemoved })?;
        Ok(Nothing {})
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichEmail {
    pub email: String,
}
personal!(RemoveEmail: WhichEmail => Nothing, "account.remove_email", "Remove email address", "Takes an address off your account. One has to stay, for getting the account back.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for RemoveEmail {
    fn run(tx: &mut Tx, i: WhichEmail) -> Result<Nothing, Fault> {
        let mut a = to_change(tx)?;
        if !a.emails.contains(&i.email) {
            return Err(Fault::not_found("such address"));
        }
        if a.emails.len() == 1 {
            return Err(Fault::conflict("This is your only address. Add another first."));
        }
        tell(tx, &a, &Mail::Changed { what: Change::EmailRemoved })?;
        a.emails.retain(|e| *e != i.email);
        tx.put(&a)?;
        if let Some(e) = tx.get::<Address>(&i.email)? {
            tx.remove(&e)?;
        }
        say(tx, &a.id, &WayInRemoved { what: "email".into() })?;
        Ok(Nothing {})
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NewRecoveryCodeIn {
    /// SHA-256, in lower-case hexadecimal, of a random code of at least 80 bits. Whoever makes it
    /// keeps it. Plumbline never sees it.
    pub hash: String,
}
personal!(SetRecoveryCode: NewRecoveryCodeIn => Nothing, "account.set_recovery_code", "Get a new recovery code", "Replaces the code that gives you your account back if you lose every other way in.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for SetRecoveryCode {
    fn run(tx: &mut Tx, i: NewRecoveryCodeIn) -> Result<Nothing, Fault> {
        let mut a = to_change(tx)?;
        if !crate::model::is_hash(&i.hash) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        a.recovery = Some(i.hash);
        tx.put(&a)?;
        say(tx, &a.id, &WayInAdded { what: "recovery code".into() })?;
        Ok(Nothing {})
    }
}
personal!(CancelRecovery: Nothing => Nothing, "account.cancel_recovery", "Stop recovery", "Stops someone who has only your email address from getting your account.");
impl Command for CancelRecovery {
    fn run(tx: &mut Tx, _: Nothing) -> Result<Nothing, Fault> {
        let mut a = to_change(tx)?;
        if a.recovering.take().is_none() {
            return Err(Fault::conflict("Nobody is recovering your account."));
        }
        tx.put(&a)?;
        say(tx, &a.id, &RecoveryStopped {})?;
        Ok(Nothing {})
    }
}

personal!(Delete: Nothing => Nothing, "account.delete", "Delete your account", "Takes you out of every organization and deletes your account. What you wrote and made stays, under a neutral name.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for Delete {
    fn run(tx: &mut Tx, _: Nothing) -> Result<Nothing, Fault> {
        let mut a = to_change(tx)?;
        if a.deletion == Some(Deletion::Started) {
            return Err(forbidden("Your account is being deleted."));
        }
        a.deletion = Some(Deletion::Started);
        tx.put(&a)?;
        super::across::delete(tx, &a.id)?;
        Ok(Nothing {})
    }
}
/// Used by the worker that ends the memberships.
pub(super) fn finish_deletion(tx: &mut Tx, id: &str, needs_owner: Vec<String>, left: &[String]) -> Result<(), Fault> {
    let Some(mut a) = tx.get::<Account>(&id.to_owned())? else { return Ok(()) };
    if !needs_owner.is_empty() {
        a.deletion = Some(Deletion::NeedsOwner(needs_owner));
        return tx.put(&a);
    }
    // They may have joined another in the meantime.
    let more =
        tx.list::<Belongs>(&(id,), None, usize::MAX)?.items.into_iter().any(|b| b.active && !left.contains(&b.org));
    let joining = tx.list::<Waiting>(&(id,), None, usize::MAX)?.items.into_iter().any(|w| w.refused.is_none());
    if more || joining {
        return super::across::delete(tx, id);
    }
    ways::erase(tx, &a)
}
