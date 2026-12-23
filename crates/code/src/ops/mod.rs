//! What a person or agent can do with repositories.

/// Declares an operation: its name, title and what it is about.
macro_rules! operation {
    ($name:ident: $in:ty => $out:ty, $op:literal, $title:literal, $about:literal $(, $flag:ident)*) => {
        pub struct $name;
        impl kernel::Operation for $name {
            const NAME: &'static str = $op;
            const TITLE: &'static str = $title;
            const ABOUT: &'static str = $about;
            $(const $flag: bool = true;)*
            type In = $in;
            type Out = $out;
        }
    };
}

pub mod browse;
pub mod push;
pub mod refs;
pub mod repos;
pub mod rules;

use crate::model::{Repo, RepoName, RepoState};
use kernel::{Fault, Level, Registry, Tx, View};

pub fn register(r: Registry) -> Registry {
    r.command::<repos::Create>()
        .query::<repos::Get>()
        .query::<repos::List>()
        .query::<refs::Branches>()
        .query::<refs::Tags>()
        .command::<push::Push>()
        .query::<rules::Rules>()
        .command::<rules::SetRule>()
        .command::<rules::RemoveRule>()
        .query::<rules::History>()
        .query::<browse::Folder>()
        .query::<browse::File>()
        .query::<browse::AllFiles>()
        .query::<browse::Commits>()
        .query::<browse::Commit>()
        .query::<browse::Compare>()
        .query::<browse::Diff>()
        .query::<browse::CommitDiff>()
        .query::<browse::Blame>()
        .query::<browse::FindRef>()
}

/// The repository with this name, a name it used to have, or this identifier.
pub fn find(v: &View, which: &str) -> Result<Repo, Fault> {
    let id = v.get::<RepoName>(&which.to_lowercase())?.map_or_else(|| which.to_owned(), |n| n.repo);
    let found = v.get::<Repo>(&id)?.filter(|r| r.state != RepoState::Deleted);
    found.ok_or_else(|| Fault::not_found("such repository"))
}
/// As [`find`], for someone who is going to change it.
pub fn to_change(tx: &Tx, which: &str, level: Level) -> Result<Repo, Fault> {
    let r = find(tx, which)?;
    tx.require(&r.scope(), level)?;
    if r.state == RepoState::Archived {
        return Err(Fault::conflict("This repository is archived. Someone who manages it can open it again."));
    }
    Ok(r)
}
