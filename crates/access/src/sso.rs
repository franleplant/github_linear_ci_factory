//! Single sign-on through an organization's identity provider, and members it adds and removes by
//! itself (ACC-1). What the provider says counts in this organization only. See
//! `account::ways::provider`.

use crate::account::across::member_of;
use crate::groups;
use crate::members;
use crate::model::*;
use crate::teams::forget;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    /// OpenID Connect.
    Oidc {
        /// Its address, exactly as it writes it itself.
        issuer: String,
        /// What it calls Plumbline.
        client: String,
    },
    /// SAML 2.0.
    Saml {
        /// What it calls itself, its entity ID.
        issuer: String,
        /// Where it signs people in.
        address: String,
        /// In PEM. Two while it changes from one to the other.
        certificates: Vec<String>,
    },
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SingleSignOn {
    pub provider: Option<Provider>,
    /// What the provider knows Plumbline by, encrypted by the server.
    pub secret: Option<String>,
    /// Members get in no other way.
    pub required: bool,
    /// Whoever the provider knows becomes a member.
    pub joins: bool,
    /// SHA-256 of what the provider adds and removes members with.
    pub provisioning: Option<String>,
}
impl Record for SingleSignOn {
    const TABLE: &'static str = "single_sign_on";
    const WRITE: Level = Level::Manage;
    type Key = ();
    fn key(&self) {}
    fn scope(&self) -> Scope {
        Scope::org()
    }
}
/// Someone the identity provider added.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Provisioned {
    pub member: String,
    /// What they sign in to the provider as, which is often their address.
    pub user_name: String,
    pub external: Option<String>,
    pub email: Option<String>,
}
impl Record for Provisioned {
    const TABLE: &'static str = "provisioned";
    const WRITE: Level = Level::Manage;
    type Key = String;
    fn key(&self) -> String {
        self.member.clone()
    }
    fn scope(&self) -> Scope {
        Scope::org()
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let mut all = vec![index("user_name", (self.user_name.to_lowercase(),))];
        all.extend(self.external.iter().map(|e| index("external", (e,))));
        all
    }
}

pub fn settings(view: &View) -> Result<SingleSignOn, Fault> {
    Ok(view.get::<SingleSignOn>(&())?.unwrap_or_default())
}
/// Whoever chooses the identity provider chooses who is let in as anyone, owners included.
fn owner(tx: &Tx) -> Result<(), Fault> {
    tx.require(&Scope::org(), Level::Manage)?;
    match me(tx)? {
        Some(m) if m.role == Role::Owner && !m.is_agent() => Ok(()),
        _ => Err(forbidden("Only an owner can change single sign-on, because it decides who is let in as whom.")),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SingleSignOnInfo {
    /// None is set up, if left out.
    pub provider: Option<Provider>,
    /// Whether the secret the provider gave for Plumbline is set. Only some providers need one.
    pub has_secret: bool,
    pub required: bool,
    pub joins: bool,
    /// Whether the provider can add and remove members by itself.
    pub provisioning: bool,
}
impl From<SingleSignOn> for SingleSignOnInfo {
    fn from(s: SingleSignOn) -> Self {
        SingleSignOnInfo {
            provider: s.provider,
            has_secret: s.secret.is_some(),
            required: s.required,
            joins: s.joins,
            provisioning: s.provisioning.is_some(),
        }
    }
}
operation!(GetSingleSignOn: Nothing => SingleSignOnInfo, "access.single_sign_on", "Single sign-on", "How members sign in through the organization's identity provider.");
impl Query for GetSingleSignOn {
    fn run(view: &View, _: Nothing) -> Result<SingleSignOnInfo, Fault> {
        view.require(&Scope::org(), Level::Manage)?;
        Ok(settings(view)?.into())
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetSingleSignOnIn {
    /// Turns single sign-on off, if left out.
    #[serde(default)]
    pub provider: Option<Provider>,
    /// Members can get in no other way. Owners still can, so that a broken provider locks nobody
    /// out for good. Access tokens go on working.
    #[serde(default)]
    pub required: bool,
    /// Whoever the provider knows becomes a member by signing in. Otherwise they have to be
    /// invited, or added by the provider.
    #[serde(default)]
    pub joins: bool,
}
operation!(SetSingleSignOn: SetSingleSignOnIn => SingleSignOnInfo, "access.set_single_sign_on", "Set up single sign-on", "Lets members sign in through an identity provider, with OpenID Connect or SAML, and can require it.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for SetSingleSignOn {
    fn run(tx: &mut Tx, i: SetSingleSignOnIn) -> Result<SingleSignOnInfo, Fault> {
        owner(tx)?;
        let web = |a: &str| a.starts_with("https://") || a.starts_with("http://localhost:");
        match &i.provider {
            None if i.required => return Err(Fault::invalid("Set up a provider before requiring it.")),
            None => {}
            Some(Provider::Oidc { issuer, client }) => {
                if !web(issuer) || client.trim().is_empty() {
                    return Err(Fault::invalid(
                        "Give the provider's address, starting with https://, and the client ID it gave you.",
                    ));
                }
            }
            Some(Provider::Saml { issuer, address, certificates }) => {
                if issuer.trim().is_empty() || !web(address) {
                    return Err(Fault::invalid(
                        "Give the provider's entity ID, and the address where it signs people in, starting with https://.",
                    ));
                }
                if certificates.is_empty() || certificates.len() > 5 {
                    return Err(Fault::invalid("Give 1 to 5 certificates of the provider."));
                }
                for c in certificates {
                    identity::saml::certificate(c)
                        .map_err(|e| Fault::invalid(format!("A certificate cannot be used: {}.", e.0)))?;
                }
            }
        }
        let mut s = settings(tx)?;
        if s.provider != i.provider {
            // It was given by, and is only sent to, the provider that was there.
            s.secret = None;
        }
        (s.provider, s.required, s.joins) = (i.provider, i.required, i.joins);
        tx.put(&s)?;
        tx.emit(
            &Scope::org(),
            "organization",
            &SingleSignOnChanged { on: s.provider.is_some(), required: s.required },
        )?;
        Ok(s.into())
    }
}
/// Keeps the secret an owner typed, which the server has encrypted. Runs as that owner.
pub fn set_secret(tx: &mut Tx, sealed: Option<String>) -> Result<(), Fault> {
    owner(tx)?;
    if !tx.actor().in_person {
        return Err(Fault::needs_person());
    }
    let mut s = settings(tx)?;
    if !matches!(s.provider, Some(Provider::Oidc { .. })) {
        return Err(Fault::conflict("Set up an OpenID Connect provider first."));
    }
    s.secret = sealed;
    tx.put(&s)?;
    tx.emit(&Scope::org(), "organization", &SingleSignOnChanged { on: true, required: s.required })
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetProvisioningIn {
    /// SHA-256, in lower-case hexadecimal, of a random secret of at least 32 bytes that you give
    /// to the provider. Whoever makes it keeps it. Stops provisioning, if left out.
    #[serde(default)]
    pub hash: Option<String>,
}
operation!(SetProvisioning: SetProvisioningIn => Nothing, "access.set_provisioning", "Let the provider manage members", "Lets the identity provider add and remove members by itself, with SCIM, using a secret you give it.", DESTRUCTIVE, NEEDS_PERSON);
impl Command for SetProvisioning {
    fn run(tx: &mut Tx, i: SetProvisioningIn) -> Result<Nothing, Fault> {
        owner(tx)?;
        if i.hash.as_ref().is_some_and(|h| !is_hash(h)) {
            return Err(Fault::invalid("Give the hash as a SHA-256 in lower-case hexadecimal."));
        }
        let on = i.hash.is_some();
        if !on {
            groups::provider_stops(tx)?;
        }
        tx.put(&SingleSignOn { provisioning: i.hash, ..settings(tx)? })?;
        tx.emit(&Scope::org(), "organization", &ProvisioningChanged { on })?;
        Ok(Nothing {})
    }
}

/// Lets in someone the provider vouched for, as the system. They are who the provider added, or
/// someone new if the organization takes in whoever it knows.
pub fn let_in(tx: &mut Tx, account: &str, name: &str, subject: &str, email: Option<&str>) -> Result<Member, Fault> {
    let s = settings(tx)?;
    let before = member_of(tx, account)?;
    if let Some(m) = before.as_ref().filter(|m| m.active && m.role != Role::Outsider) {
        return Ok(m.clone());
    }
    if before.as_ref().is_some_and(|m| !m.active) {
        return Err(forbidden("You were removed from this organization. Ask an administrator to add you again."));
    }
    let mut found = None;
    for (order, by) in [("external", Some(subject)), ("user_name", Some(subject)), ("user_name", email)] {
        let Some(by) = by.map(|b| if order == "user_name" { b.to_lowercase() } else { b.to_owned() }) else { continue };
        if found.is_none() {
            found = tx.by::<Provisioned>(order, &(by,), None, 1)?.items.into_iter().next();
        }
    }
    let mut m = match found {
        Some(p) => match tx.get::<Member>(&p.member)?.filter(|m| m.active && m.account.is_none()) {
            Some(m) => m,
            None if tx.get::<Member>(&p.member)?.is_some_and(|m| m.active) => {
                return Err(forbidden(
                    "You are a member here with your own account already. Sign in with that first, and then through the \
                     identity provider. From then on either works.",
                ));
            }
            None => {
                return Err(forbidden(
                    "The identity provider has taken you out of this organization. Ask whoever manages it there to add you again.",
                ));
            }
        },
        None if s.joins => Member::new(tx.new_id(), named(name)?, MemberKind::Person, Role::Member),
        None => {
            return Err(forbidden(
                "Your identity provider knows you, but you are not a member here. Ask an administrator to invite you.",
            ));
        }
    };
    // Someone who commented here as an outsider goes on as a member under one name.
    if let Some(o) = before {
        tx.remove(&m)?;
        if let Some(p) = tx.get::<Provisioned>(&m.id)? {
            tx.remove(&p)?;
            tx.put(&Provisioned { member: o.id.clone(), ..p })?;
            groups::renamed(tx, &m.id, Some(&o.id))?;
        }
        m = Member { role: m.role, name: m.name, ..o };
    }
    m.account = Some(account.to_owned());
    tx.put(&m)?;
    tx.emit(&Scope::org(), &subject_of(&m), &MemberAdded { member: m.id.clone() })?;
    Ok(m)
}
fn subject_of(m: &Member) -> String {
    subject(&m.id)
}

/// Someone as an identity provider describes them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub id: Option<String>,
    pub user_name: String,
    pub external: Option<String>,
    pub email: Option<String>,
    pub name: String,
    pub active: bool,
}
fn shown(tx: &View, p: Provisioned) -> Result<Option<User>, Fault> {
    Ok(tx.get::<Member>(&p.member)?.map(|m| User {
        id: Some(p.member),
        user_name: p.user_name,
        external: p.external,
        email: p.email,
        name: m.name,
        active: m.active,
    }))
}
/// Those the provider added, in a steady order: all, or the one with a user name or external id.
pub fn users(view: &View, by: Option<(&'static str, &str)>) -> Result<Vec<User>, Fault> {
    let found = match by {
        Some(("user_name", v)) => view.by::<Provisioned>("user_name", &(v.to_lowercase(),), None, 1)?.items,
        Some((order, v)) => view.by::<Provisioned>(order, &(v,), None, usize::MAX)?.items,
        None => view.list::<Provisioned>(&(), None, usize::MAX)?.items,
    };
    found.into_iter().filter_map(|p| shown(view, p).transpose()).collect()
}
pub fn user(view: &View, id: &str) -> Result<User, Fault> {
    let p = view.get::<Provisioned>(&id.to_owned())?;
    p.map(|p| shown(view, p)).transpose()?.flatten().ok_or_else(|| Fault::not_found("such user"))
}

/// Adds or changes someone. `account` is that of whoever has shown the address to be theirs, so
/// that a member who is here already is taken over by the provider and not added twice.
pub fn put_user(tx: &mut Tx, u: User, account: Option<&str>) -> Result<User, Fault> {
    if u.user_name.trim().is_empty() {
        return Err(Fault::invalid("userName is missing."));
    }
    let same = tx.by::<Provisioned>("user_name", &(u.user_name.to_lowercase(),), None, 1)?.items;
    if same.first().is_some_and(|p| Some(&p.member) != u.id.as_ref()) {
        return Err(Fault::conflict("There is already a user with this userName."));
    }
    let name = named(if u.name.trim().is_empty() { &u.user_name } else { &u.name })?;
    let m = match &u.id {
        Some(id) => {
            tx.get::<Provisioned>(id)?.ok_or_else(|| Fault::not_found("such user"))?;
            tx.get::<Member>(id)?.ok_or_else(|| Fault::not_found("such user"))?
        }
        None => {
            let here = account.map(|a| member_of(tx, a)).transpose()?.flatten();
            let free = |m: &Member| Ok::<_, Fault>(!tx.is_taken::<Provisioned>(&m.id)?);
            match here {
                Some(m) if free(&m)? => m,
                _ => {
                    Member { active: false, ..Member::new(tx.new_id(), name.clone(), MemberKind::Person, Role::Member) }
                }
            }
        }
    };
    let p = Provisioned { member: m.id.clone(), user_name: u.user_name, external: u.external, email: u.email };
    tx.put(&p)?;
    let is_in = m.active && m.role != Role::Outsider;
    let role = if m.role == Role::Outsider { Role::Member } else { m.role };
    let m = Member { name, ..m };
    match (is_in, u.active) {
        (true, false) => {
            tx.put(&m)?;
            members::remove(tx, m, Some(PROVIDER.into()))?;
        }
        (false, true) => {
            tx.put(&Member { active: true, role, ..m.clone() })?;
            forget(tx, &Scope::org(), &m.id)?;
            tx.emit(&Scope::org(), &subject_of(&m), &MemberAdded { member: m.id.clone() })?;
        }
        _ => tx.put(&m)?,
    }
    user(tx, &p.member)
}
/// Why someone is out when nobody here did it.
const PROVIDER: &str = "The identity provider took them out.";
pub fn delete_user(tx: &mut Tx, id: &str) -> Result<(), Fault> {
    let p = tx.get::<Provisioned>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such user"))?;
    tx.remove(&p)?;
    groups::renamed(tx, id, None)?;
    match tx.get::<Member>(&p.member)?.filter(|m| m.active) {
        Some(m) => members::remove(tx, m, Some(PROVIDER.into())).map(|_| ()),
        None => Ok(()),
    }
}

/// How someone with an account stands in this organization.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub member: Option<Member>,
    /// They have to come through the identity provider.
    pub provider_only: bool,
    /// It has something public, where whoever is signed in can take part.
    pub has_public: bool,
}
pub fn entry(view: &View, account: &str) -> Result<Entry, Fault> {
    let member = member_of(view, account)?.filter(|m| m.active);
    let inside = member.as_ref().is_some_and(|m| !matches!(m.role, Role::Outsider | Role::Owner));
    let mut has_public = false;
    for p in view.by::<kernel::Place>("public", &(), None, usize::MAX)?.items {
        has_public |= view.seen(&p.scope)? == Visibility::Public;
    }
    Ok(Entry { provider_only: inside && settings(view)?.required, has_public, member })
}
/// Makes someone who is signed in known here as an outsider, so that what they write has a name.
pub fn take_part(tx: &mut Tx, account: &str, name: &str) -> Result<Member, Fault> {
    let m = match member_of(tx, account)? {
        Some(m) if m.active => return Ok(m),
        Some(m) => Member { role: Role::Outsider, active: true, ..m },
        None => {
            let m = Member::new(tx.new_id(), named(name)?, MemberKind::Person, Role::Outsider);
            Member { account: Some(account.to_owned()), ..m }
        }
    };
    tx.put(&m)?;
    Ok(m)
}
