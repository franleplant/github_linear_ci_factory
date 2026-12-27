use crate::model::subject;
use identity::key::PublicKey;
use kernel::record::index;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MINUTE: u64 = 60_000;
pub const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;

/// How long a confirmation with one's own passkey or codes counts (ACC-11).
pub const IN_PERSON: u64 = 10 * MINUTE;
/// How long a device stays signed in without being used.
pub const SIGNED_IN: u64 = 30 * DAY;
/// How long someone who lost everything but their email waits, so that whoever still has the
/// account can stop it (ACC-10).
pub const RECOVERY: u64 = 3 * DAY;

/// A person, apart from the organizations they are in. Their name is in the [`Member`] with the
/// same identifier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    /// Shown to be theirs, in lower case. The first gets the mail.
    pub emails: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub password: Option<Password>,
    /// SHA-256 of the recovery code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<String>,
    /// When someone who has only the email may take the account back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovering: Option<u64>,
    /// The organization whose identity provider made it, until its person can sign in without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deletion: Option<Deletion>,
    pub created: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Password {
    /// Argon2id.
    pub hash: String,
    /// The authenticator app's secret, encrypted by the server.
    pub app: String,
    /// The last code used, so that none works twice.
    pub step: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Deletion {
    Started,
    /// These organizations would have no owner. Someone else has to become one first.
    NeedsOwner(Vec<String>),
}

/// Who an email address belongs to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Address {
    pub email: String,
    pub account: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passkey {
    /// As the authenticator calls it.
    pub id: String,
    pub account: String,
    pub name: String,
    pub key: PublicKey,
    pub count: u32,
    pub created: u64,
    pub last_used: u64,
}
/// A browser someone is signed in with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Session {
    /// SHA-256 of the secret in its cookie.
    pub hash: String,
    pub account: String,
    /// What the browser says it is.
    pub device: String,
    pub created: u64,
    pub last_used: u64,
    /// When the person last showed that it is them.
    pub confirmed: u64,
    /// Signed in only through this organization's identity provider, so good for nothing else. An
    /// identity provider can say anyone is anyone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<String>,
    /// When each organization's identity provider last said who this is.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub vouched: BTreeMap<String, u64>,
}
impl Session {
    /// Names it without giving away what its cookie holds.
    pub fn id(&self) -> String {
        self.hash.chars().take(16).collect()
    }
    pub fn is_live(&self, now: u64) -> bool {
        now < self.last_used + SIGNED_IN
    }
    pub fn is_confirmed(&self, now: u64) -> bool {
        now < self.confirmed + IN_PERSON
    }
}
/// Who someone is at an organization's identity provider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub org: String,
    pub subject: String,
    pub account: String,
}

/// An organization someone is in, for switching between them. Only a copy: what they can do there
/// is always looked up there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Belongs {
    pub account: String,
    pub org: String,
    pub member: String,
    pub active: bool,
    /// Where the organization's log was when this was copied. Older news is ignored.
    pub at: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub org: String,
    pub name: String,
    pub at: u64,
    /// It is being deleted, and until then an owner can restore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closing: Option<u64>,
}
/// An organization that was erased. Its handle is not used again, because addresses and connections
/// with it are still out there, and would then lead to strangers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    pub org: String,
    pub at: u64,
}
/// Something asked of another organization's log, until it has answered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub account: String,
    pub org: String,
    /// Why it did not work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// One person getting through signing up, signing in or recovering, in one browser.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Flow {
    /// SHA-256 of the secret in its cookie.
    pub hash: String,
    pub expires: u64,
    pub code: Option<Code>,
    /// An address shown to be theirs.
    pub email: Option<String>,
    /// What a passkey has to answer, in base64url. For one answer.
    pub challenge: Option<String>,
    /// Whose password was right, waiting for the second factor.
    pub half: Option<String>,
    /// An authenticator app's secret, encrypted, that they are setting up.
    pub app: Option<String>,
    /// The account they may take back.
    pub recover: Option<String>,
    /// What was asked of an identity provider, and later what it said.
    pub sso: Option<Asked>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Code {
    pub email: String,
    pub hash: String,
    pub tries: u64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub org: String,
    /// The nonce or the request's identifier.
    pub nonce: String,
    /// What proves that whoever exchanges the answer also asked (RFC 7636).
    pub verifier: String,
    /// Where to go in the web app afterwards.
    pub then: String,
}
/// How often something was tried lately, against guessing and flooding.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tried {
    pub what: String,
    pub times: u64,
    pub since: u64,
}
/// An answer of an identity provider that was used, so that it is not used again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub id: String,
}

macro_rules! records {
    ($($t:ident $table:literal, |$r:ident| $key:expr => $kt:ty, $scope:expr $(, $index:literal $parts:expr)*;)+) => {$(
        impl Record for $t {
            const TABLE: &'static str = $table;
            const WRITE: Level = Level::Manage;
            type Key = $kt;
            fn key(&self) -> $kt { let $r = self; $key }
            fn scope(&self) -> Scope { let $r = self; let _ = $r; $scope }
            fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> { let $r = self; let _ = $r; vec![$(index($index, $parts)),*] }
        }
    )+};
}
// What is nobody's own yet is the system's: nobody has access to the whole of this log.
records! {
    Account "account", |r| r.id.clone() => String, Scope::member(&r.id);
    Address "address", |r| r.email.clone() => String, Scope::member(&r.account);
    Passkey "passkey", |r| r.id.clone() => String, Scope::member(&r.account), "account" (&r.account,);
    Session "session", |r| r.hash.clone() => String, Scope::member(&r.account), "account" (&r.account,);
    Link "sso_link", |r| (r.org.clone(), r.subject.clone()) => (String, String), Scope::member(&r.account), "account" (&r.account,);
    Belongs "belongs", |r| (r.account.clone(), r.org.clone()) => (String, String), Scope::member(&r.account);
    Waiting "waiting", |r| (r.account.clone(), r.org.clone()) => (String, String), Scope::member(&r.account);
    Listed "listed", |r| r.org.clone() => String, Scope::org();
    Gone "organization_gone", |r| r.org.clone() => String, Scope::org();
    Flow "flow", |r| r.hash.clone() => String, Scope::org();
    Tried "tried", |r| r.what.clone() => String, Scope::org();
    Used "used", |r| r.id.clone() => String, Scope::org();
}

macro_rules! account_events {
    ($($name:ident $kind:literal $about:literal { $($f:ident: $t:ty),* })+) => {$(
        #[derive(Serialize, JsonSchema)]
        pub struct $name { $(pub $f: $t),* }
        impl EventType for $name {
            const KIND: &'static str = $kind;
            const ABOUT: &'static str = $about;
            const AUDITED: bool = true;
        }
    )+};
}
account_events! {
    AccountCreated "account.created" "Someone signed up." {}
    SignedIn "account.signed_in" "Someone signed in on a device, or confirmed that it is them." { device: String }
    SignedOut "account.signed_out" "A device was signed out." { device: String }
    WayInAdded "account.way_in_added" "A passkey, password or email address was added to an account." { what: String }
    WayInRemoved "account.way_in_removed" "A passkey, password or email address was removed from an account." { what: String }
    RecoveryStarted "account.recovery_started" "Someone who has only the email address asked for an account back." { ready: u64 }
    RecoveryStopped "account.recovery_stopped" "The person whose account it is stopped a recovery." {}
    Recovered "account.recovered" "Someone got their account back, and every other way into it was closed." {}
    AccountDeleted "account.deleted" "Someone deleted their account." {}
}

pub fn say<E: EventType>(tx: &mut Tx, account: &str, e: &E) -> Result<(), Fault> {
    tx.emit(&Scope::member(account), &subject(account), e)
}

/// Counts an attempt, and refuses when there were too many.
pub fn count(tx: &mut Tx, what: &str, most: u64, within: u64) -> Result<(), Fault> {
    let now = tx.now();
    let old = tx.get::<Tried>(&what.to_owned())?.filter(|t| now < t.since + within);
    let mut t = old.unwrap_or(Tried { what: what.into(), times: 0, since: now });
    if t.times >= most {
        let minutes = (t.since + within - now).div_ceil(MINUTE);
        return Err(Fault::conflict(format!("That was tried too often. Try again in {minutes} minutes.")));
    }
    t.times += 1;
    if t.times == 1 {
        tx.at("account.forget", &Scope::org(), serde_json::json!({ "tried": what }), now + within)?;
    }
    tx.put(&t)
}
pub fn forget(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    if let Some(t) = payload["tried"].as_str()
        && let Some(t) = tx.get::<Tried>(&t.to_owned())?
    {
        tx.remove(&t)?;
    }
    if let Some(f) = payload["flow"].as_str()
        && let Some(f) = tx.get::<Flow>(&f.to_owned())?
    {
        if f.expires <= tx.now() {
            tx.remove(&f)?;
        } else {
            tx.at("account.forget", &Scope::org(), payload.clone(), f.expires)?;
        }
    }
    if let Some(u) = payload["used"].as_str()
        && let Some(u) = tx.get::<Used>(&u.to_owned())?
    {
        tx.remove(&u)?;
    }
    Ok(())
}

/// Something to send by email. The server knows the words for each.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mail {
    /// The six digits that show an address is theirs.
    Code {
        code: String,
    },
    Invitation {
        org: String,
        name: String,
        by: String,
        /// What the team is called that they are invited to, if to one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        team: Option<String>,
        invitation: String,
    },
    /// Something about the account changed, in case it was not them.
    Changed {
        what: Change,
    },
    RecoveryStarted {
        ready: u64,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Change {
    PasskeyAdded,
    PasskeyRemoved,
    PasswordSet,
    PasswordRemoved,
    EmailAdded,
    EmailRemoved,
    Recovered,
    Deleted,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Letter {
    pub to: String,
    pub mail: Mail,
}
pub const MAIL: &str = "mail.send";
pub fn send(tx: &mut Tx, to: &str, mail: Mail) -> Result<(), Fault> {
    let now = tx.now();
    let letter = serde_json::to_value(Letter { to: to.into(), mail })?;
    tx.effect(MAIL, &Scope::org(), letter, now)?;
    Ok(())
}
/// Tells every address of the account.
pub fn tell(tx: &mut Tx, a: &Account, mail: &Mail) -> Result<(), Fault> {
    a.emails.iter().try_for_each(|e| send(tx, e, mail.clone()))
}
