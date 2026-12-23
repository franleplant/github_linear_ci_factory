//! The keys members sign their commits with (CODE-11), and connect to Git with (CODE-1).

use crate::signing::{self, SigningKey, Ssh, SshAddress};
use ::access::tokens::answers_for;
use kernel::op::RefusalCode;
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct KeysIn {
    /// Whose. Yours if left out.
    #[serde(default)]
    pub member: Option<String>,
}
operation!(Keys: KeysIn => Vec<SigningKey>, "code.keys", "Keys", "The public keys a member signs commits and connects to Git over SSH with, also those removed since. Everyone in the organization can see them.");
impl Query for Keys {
    fn run(v: &View, i: KeysIn) -> Result<Vec<SigningKey>, Fault> {
        v.require(&Scope::org(), Level::Read)?;
        let member = i.member.unwrap_or_else(|| v.actor().member.clone());
        let mut all = v.as_system("public keys are for everyone in the organization", |v| {
            Ok(v.by::<SigningKey>("member", &(&member,), None, 1000)?.items)
        })?;
        all.sort_by_key(|k| (k.removed_at.is_some(), k.added_at));
        Ok(all)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AddKeyIn {
    /// What to call it, such as the computer it is on.
    pub name: String,
    /// The public key: a line that starts with `ssh-ed25519` or similar, or an OpenPGP public key
    /// block.
    pub key: String,
    /// You if left out, or an agent you answer for.
    #[serde(default)]
    pub member: Option<String>,
}
operation!(AddKey: AddKeyIn => SigningKey, "code.add_key", "Add key", "Adds a public key. Commits signed with it show who signed them, and an SSH key also lets you clone, fetch and push over SSH. A key belongs to one member.");
impl Command for AddKey {
    fn run(tx: &mut Tx, i: AddKeyIn) -> Result<SigningKey, Fault> {
        let me = tx.actor().clone();
        // It would outlive the run, and speak for the member after it.
        if me.asked_by.is_some() || me.run.is_some() {
            return Err(Fault::refuse(RefusalCode::Forbidden, "A run cannot add keys. A person has to do this."));
        }
        tx.require(&Scope::member(&me.member), Level::Write)?;
        let member = i.member.unwrap_or(me.member);
        if !answers_for(tx, &member)? {
            return Err(Fault::refuse(
                RefusalCode::Forbidden,
                "You can add keys for yourself and for agents you answer for.",
            ));
        }
        let name = i.name.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err(Fault::invalid("A name has 1 to 80 characters on one line."));
        }
        if i.key.len() > 100_000 {
            return Err(Fault::invalid("This is larger than any key. Export only the public key, without photos."));
        }
        signing::add(tx, &member, name, &i.key)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RemoveKeyIn {
    pub fingerprint: String,
}
operation!(RemoveKey: RemoveKeyIn => SigningKey, "code.remove_key", "Remove key", "Stops recognizing a key, also for connecting to Git. Commits signed with it stay, and say that the key was removed. Administrators can remove anyone's.", DESTRUCTIVE);
impl Command for RemoveKey {
    fn run(tx: &mut Tx, i: RemoveKeyIn) -> Result<SigningKey, Fault> {
        tx.require(&Scope::member(&tx.actor().member.clone()), Level::Write)?;
        let found =
            tx.as_system("everyone in the organization can see it", |tx| tx.get::<SigningKey>(&i.fingerprint))?;
        let k = found.filter(|k| k.member.is_some()).ok_or_else(|| Fault::not_found("such key"))?;
        let own = answers_for(tx, k.member.as_deref().unwrap_or_default())?;
        if !own && tx.level(&Scope::org())? < Level::Manage {
            return Err(Fault::refuse(RefusalCode::Forbidden, "Only its owner or an administrator can remove a key."));
        }
        signing::remove(tx, k)
    }
}

operation!(SshAt: ::access::model::Nothing => Option<SshAddress>, "code.ssh", "Git over SSH", "Where to connect for Git over SSH, and the fingerprint of the server's key. Empty if there is only Git over HTTPS.");
impl Query for SshAt {
    fn run(v: &View, _: ::access::model::Nothing) -> Result<Option<SshAddress>, Fault> {
        Ok(v.service::<Ssh>()?.0.clone())
    }
}
