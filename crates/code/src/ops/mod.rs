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
pub mod edit;
pub mod keys;
pub mod large;
pub mod life;
pub mod map;
pub mod mirror;
pub mod parts;
pub mod push;
pub mod refs;
pub mod releases;
pub mod repos;
pub mod rules;
pub mod search;
pub mod secrets;
pub mod settings;
pub mod template;
pub mod transfer;

use crate::model::{Repo, RepoName, RepoState};
use kernel::{Fault, Level, Registry, Tx, View};

pub fn register(r: Registry) -> Registry {
    r.command::<repos::Create>()
        .query::<repos::Get>()
        .query::<repos::List>()
        .query::<template::Template>()
        .command::<life::EditRepo>()
        .query::<life::IfVisible>()
        .command::<life::SetVisibility>()
        .command::<life::MakeFork>()
        .query::<life::Forks>()
        .query::<life::ForkState>()
        .command::<life::SyncFork>()
        .command::<life::Archive>()
        .command::<life::Unarchive>()
        .command::<life::DeleteRepo>()
        .query::<life::DeletedRepos>()
        .command::<life::Restore>()
        .command::<transfer::OfferTransfer>()
        .query::<transfer::GetOffer>()
        .command::<transfer::CancelTransfer>()
        .command::<transfer::TakeOver>()
        .query::<transfer::Arrivals>()
        .query::<mirror::Mirrors>()
        .command::<mirror::SetMirror>()
        .command::<mirror::StopMirror>()
        .command::<mirror::MirrorNow>()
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
        .query::<map::Map>()
        .query::<map::GetPart>()
        .command::<map::Describe>()
        .command::<map::AskWords>()
        .command::<map::NoteRead>()
        .command::<edit::Edit>()
        .query::<parts::Dependencies>()
        .query::<parts::Vulnerabilities>()
        .command::<parts::Dismiss>()
        .command::<parts::Undismiss>()
        .query::<settings::GetOwners>()
        .query::<settings::GetCritical>()
        .query::<settings::GetAboutPath>()
        .command::<settings::Accept>()
        .query::<keys::SshAt>()
        .query::<large::Locks>()
        .command::<large::LockFile>()
        .command::<large::UnlockFile>()
        .query::<search::SearchCode>()
        .query::<search::LookUp>()
        .query::<releases::Releases>()
        .query::<releases::GetRelease>()
        .query::<releases::DraftNotes>()
        .query::<releases::Released>()
        .command::<releases::CreateRelease>()
        .command::<releases::EditRelease>()
        .command::<releases::DeleteRelease>()
        .query::<secrets::FoundSecrets>()
        .command::<secrets::AllowSecret>()
        .query::<keys::Keys>()
        .command::<keys::AddKey>()
        .command::<keys::RemoveKey>()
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
    if r.state != RepoState::Active { Err(closed(tx, &r)?) } else { Ok(r) }
}
/// Why nothing can be changed in a repository that is not open for it.
pub fn closed(v: &View, r: &Repo) -> Result<Fault, Fault> {
    Ok(Fault::conflict(match crate::transfer::moved(v, r)? {
        Some(m) => format!("This repository is now {} in the organization {}. Go on with it there.", m.name, m.org),
        None => "This repository is archived. Someone who manages it can open it again.".into(),
    }))
}
