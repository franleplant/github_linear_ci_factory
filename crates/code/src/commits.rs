//! Commits that Plumbline makes for someone: an edit on screen, a merge, a revert. They are signed.

use crate::signing;
use kernel::*;
use objects::{Commit, Object, Oid, Person};

/// What goes into a commit.
pub struct NewCommit<'a> {
    pub tree: Oid,
    pub parents: Vec<Oid>,
    pub message: &'a str,
    /// The actor, now, if left out.
    pub author: Option<Person>,
}

/// How the actor is named in a commit. Their address is not a real one: addresses people sign in
/// with are private, and commits are not.
pub fn actor(v: &View, now: u64) -> Result<Person, Fault> {
    let id = v.actor().member.clone();
    let m = v.as_system("everyone may know their own name", |v| v.get::<Member>(&id))?;
    let name = m.map_or_else(|| id.clone(), |m| m.name);
    Ok(Person { name, email: format!("{id}@members.invalid"), at: seconds(now), zone: 0 })
}
fn seconds(ms: u64) -> i64 {
    i64::try_from(ms / 1000).unwrap_or(i64::MAX)
}

/// Makes a commit and signs it. It is in the repository once it is kept with
/// [`crate::packs::Packs::keep`] and its pack is saved, and on a branch once
/// [`crate::gate::move_ref`] has moved the branch to it.
pub fn make(tx: &mut Tx, c: NewCommit) -> Result<Object, Fault> {
    signing::record(tx)?;
    draft(tx, c)
}
/// The same commit without keeping anything, to say what would come of it. Whoever keeps it calls
/// [`kept`].
pub fn draft(v: &View, c: NewCommit) -> Result<Object, Fault> {
    let author = c.author.map_or_else(|| actor(v, v.now()), Ok)?;
    let committer =
        Person { name: "Plumbline".into(), email: "signing@plumbline.invalid".into(), at: seconds(v.now()), zone: 0 };
    let message = c.message.trim_end().to_owned() + "\n";
    let mut commit = Commit { tree: c.tree, parents: c.parents, author, committer, signature: None, message };
    commit.signature = signing::signature(v, &Object::from_commit(&commit).data)?;
    Ok(Object::from_commit(&commit))
}
/// Has the key on record that a [`draft`] was signed with.
pub fn kept(tx: &mut Tx) -> Result<(), Fault> {
    signing::record(tx)
}
