//! Who signed a commit or tag (CODE-11), and signing those that Plumbline makes.

use crate::model::{KeyAdded, KeyRemoved};
use kernel::record::index;
use kernel::*;
use objects::Object;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use signatures::{Key, Signer};

/// The key this installation signs with. It stays the same while the server runs, and signs the
/// same thing the same way each time, so a repeated operation makes the same commit.
pub struct Signing(Option<(Signer, Key)>);
impl Signing {
    /// Commits made here are not signed. For tests, and tools that make none.
    pub fn none() -> Self {
        Signing(None)
    }
    pub fn with(signer: Signer) -> Option<Self> {
        let key = signer.key()?;
        Some(Signing(Some((signer, key))))
    }
}

/// A public key that signatures are recognized by. It stays on record when it is removed, so that
/// what it signed can still be explained.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SigningKey {
    /// Tells it apart from every other key.
    pub fingerprint: String,
    /// Whose it is. Absent for the key Plumbline signs with.
    pub member: Option<String>,
    /// What its owner calls it.
    pub name: String,
    /// The public key itself.
    pub key: String,
    /// How signatures refer to it.
    pub(crate) names: Vec<String>,
    /// Milliseconds since 1970, as is the other.
    pub added_at: u64,
    pub added_by: String,
    /// Absent while it counts.
    pub removed_at: Option<u64>,
    /// When someone last connected to Git with it, to within an hour.
    #[serde(default)]
    pub last_used: Option<u64>,
    /// What connecting with it is limited to: the same as the access token it was added with.
    #[serde(default)]
    pub caps: Vec<Caps>,
    /// Connecting with it ends with the access token it was added with.
    #[serde(default)]
    pub until: Option<u64>,
}
impl SigningKey {
    fn usable(&self) -> Option<Key> {
        signatures::read_key(&self.key).ok()
    }
}
impl Record for SigningKey {
    const TABLE: &'static str = "signing_key";
    type Key = String;
    fn key(&self) -> String {
        self.fingerprint.clone()
    }
    fn scope(&self) -> Scope {
        self.member.as_deref().map_or_else(Scope::org, Scope::member)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let named = self.names.iter().map(|n| index("named", (n,)));
        named.chain(self.member.iter().map(|m| index("member", (m,)))).collect()
    }
}

/// Where Git over SSH is, if this installation has it.
pub struct Ssh(pub Option<SshAddress>);
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct SshAddress {
    /// Such as `ssh://git@code.example.com`. A repository is at `/organization/name.git` after it.
    pub address: String,
    /// Of the server's key. Compare it with what SSH shows when you first connect.
    pub fingerprint: String,
}

/// Whoever has a key, once they have shown over SSH that they have it. A key that a token was used
/// to add can do no more than the token.
pub fn sign_in_with_key(e: &Engine, realm: &str, fingerprint: &str, now: u64) -> Result<Option<Actor>, Fault> {
    let find = |v: &View| {
        v.as_system("they have shown that the key is theirs", |v| v.get::<SigningKey>(&fingerprint.to_owned()))
    };
    let Some(k) = e.look(realm, Actor::nobody("git"), now, find)?.0 else { return Ok(None) };
    let (Some(member), None) = (&k.member, k.removed_at) else { return Ok(None) };
    if k.until.is_some_and(|u| u <= now) {
        return Ok(None);
    }
    const OFTEN: u64 = 60 * 60 * 1000;
    if k.last_used.is_none_or(|u| u + OFTEN <= now) {
        let id = k.fingerprint.clone();
        // Knowing when it was used is not worth refusing the connection for.
        let _ = e.system(realm, "key.used", now, move |tx| {
            if let Some(mut k) = tx.get::<SigningKey>(&id)? {
                k.last_used = Some(tx.now());
                tx.put(&k)?;
            }
            Ok(serde_json::Value::Null)
        });
    }
    Ok(Some(Actor { caps: k.caps, ..Actor::member(member, "git") }))
}

/// What can be said about who signed something.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Signed {
    /// It has no signature.
    No,
    /// By a member, with a key they have added. Who it says wrote it can be someone else.
    By { member: String, key: String },
    /// Plumbline made it, for the member it names as the author.
    ByPlumbline,
    /// With a key that its owner has removed since.
    Removed { member: String, key: String },
    /// With a key that nobody here has added, as far as can be told.
    Unknown { key: Option<String> },
    /// The signature belongs to something else. It may have been altered.
    Wrong { key: String },
}
impl Signed {
    /// Whether it is certain who signed it.
    pub fn counts(&self) -> bool {
        matches!(self, Signed::By { .. } | Signed::ByPlumbline)
    }
}

/// Who signed a commit or tag.
pub fn signed(v: &View, o: &Object) -> Result<Signed, Fault> {
    let Some((signature, data)) = o.signed_part() else { return Ok(Signed::No) };
    let Some(name) = signatures::made_with(&signature) else { return Ok(Signed::Unknown { key: None }) };
    let mut known = v.as_system("whoever can read a commit can know who signed it", |v| {
        Ok(v.by::<SigningKey>("named", &(&name,), None, usize::MAX)?.items)
    })?;
    // What would be made now is judged before anything was ever signed with this key.
    let new = own(v)?.filter(|k| k.names.contains(&name) && known.iter().all(|o| o.fingerprint != k.fingerprint));
    known.extend(new);
    // Two keys can share a short name, so each is tried.
    let of = known.iter().find(|k| k.usable().is_some_and(|u| signatures::verify(&u, &data, &signature)));
    let key = |k: &SigningKey| k.fingerprint.clone();
    Ok(match of {
        Some(k) => match &k.member {
            None => Signed::ByPlumbline,
            Some(m) if k.removed_at.is_some() => Signed::Removed { member: m.clone(), key: key(k) },
            Some(m) => Signed::By { member: m.clone(), key: key(k) },
        },
        None => match known.first() {
            Some(k) => Signed::Wrong { key: key(k) },
            None => Signed::Unknown { key: Some(name) },
        },
    })
}

/// Signs what Plumbline made, and has its key on record.
pub(crate) fn sign(tx: &mut Tx, data: &[u8]) -> Result<Option<String>, Fault> {
    record(tx)?;
    signature(tx, data)
}
/// The signature alone. What is kept with it needs [`record`] too.
pub(crate) fn signature(v: &View, data: &[u8]) -> Result<Option<String>, Fault> {
    let Some((signer, _)) = &v.service::<Signing>()?.0 else { return Ok(None) };
    signer.sign(data).map(Some).ok_or_else(|| Fault::Broken("a commit could not be signed".into()))
}
/// Has the installation's own key on record, so that it is recognized after it was replaced.
pub(crate) fn record(tx: &mut Tx) -> Result<(), Fault> {
    match own(tx)? {
        Some(k) if !tx.is_taken::<SigningKey>(&k.fingerprint)? => {
            tx.as_system("the installation's own key", |tx| tx.put(&k))
        }
        _ => Ok(()),
    }
}
fn own(v: &View) -> Result<Option<SigningKey>, Fault> {
    Ok(v.service::<Signing>()?.0.as_ref().map(|(_, key)| SigningKey {
        fingerprint: key.fingerprint.clone(),
        member: None,
        name: "Plumbline".into(),
        key: key.text.clone(),
        names: key.names.clone(),
        added_at: v.now(),
        added_by: v.actor().member.clone(),
        removed_at: None,
        last_used: None,
        caps: vec![],
        until: None,
    }))
}

/// Has a member's key recognized. Whoever calls this decides who may.
pub(crate) fn add(tx: &mut Tx, member: &str, name: &str, text: &str) -> Result<SigningKey, Fault> {
    let key = signatures::read_key(text).map_err(|e| Fault::invalid(e.0))?;
    let old = tx.as_system("a key can be only one member's", |tx| tx.get::<SigningKey>(&key.fingerprint))?;
    match &old {
        // Otherwise what one member signed could be passed off as another's.
        Some(k) if k.member.as_deref() != Some(member) => {
            return Err(Fault::conflict("Another member has this key. Make a new one for yourself."));
        }
        Some(k) if k.removed_at.is_none() && k.key == key.text => {
            return Err(Fault::conflict(format!("This key is here already, as {}.", k.name)));
        }
        // An OpenPGP key that was changed, or a key that was removed by mistake.
        _ => {}
    }
    let k = SigningKey {
        fingerprint: key.fingerprint,
        member: Some(member.into()),
        name: name.into(),
        key: key.text,
        names: key.names,
        added_at: tx.now(),
        added_by: tx.actor().member.clone(),
        removed_at: None,
        last_used: None,
        caps: tx.actor().caps.clone(),
        until: ::access::tokens::ends(tx)?,
    };
    tx.as_system("decided by the caller", |tx| tx.put(&k))?;
    tx.emit(&k.scope(), &k.scope().0, &KeyAdded { member: member.into(), key: k.fingerprint.clone() })?;
    Ok(k)
}
pub(crate) fn remove(tx: &mut Tx, mut k: SigningKey) -> Result<SigningKey, Fault> {
    let Some(member) = k.member.clone() else { return Err(Fault::not_found("such key")) };
    if k.removed_at.is_none() {
        k.removed_at = Some(tx.now());
        tx.as_system("decided by the caller", |tx| tx.put(&k))?;
        tx.emit(&k.scope(), &k.scope().0, &KeyRemoved { member, key: k.fingerprint.clone() })?;
    }
    Ok(k)
}
