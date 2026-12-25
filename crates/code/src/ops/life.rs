//! Copies of repositories, who can see them, and their name, archive and end.

use super::repos::{RepoView, Which, give_name, may_start, show, start};
use super::{find, to_change};
use crate::commits::{self, NewCommit};
use crate::gate::{self, Move, Through};
use crate::life::{self, Deleted, Fork, copied_from, openness, place};
use crate::model::*;
use crate::packs::fault;
use crate::secrets::Credential;
use ::rules::access::Visibility;
use kernel::access::{Copy, names::VisibilityName};
use kernel::op::RefusalCode;
use kernel::*;
use objects::{Oid, merge, names, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

fn changed(tx: &mut Tx, r: &Repo) -> Result<(), Fault> {
    tx.emit(&r.scope(), &r.subject(), &Changed { repo: r.id.clone() })
}
/// Something that cannot be taken back is asked for by name, so that it is never the wrong one.
pub(crate) fn meant(r: &Repo, name: &str) -> Result<(), Fault> {
    if name.trim() == r.name {
        return Ok(());
    }
    Err(Fault::invalid(format!("To make sure that you mean this repository, give its name, {}, as confirm.", r.name)))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditRepoIn {
    pub repo: String,
    /// The old name goes on leading here.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Another branch that people see first, and that new work starts from. Owners, critical code
    /// and workflows are then read from it.
    #[serde(default)]
    pub default_branch: Option<String>,
    /// Whether a branch is deleted by itself once all that is on it has merged and nothing open
    /// builds on it. Protected branches stay. This holds for what merges from now on.
    #[serde(default)]
    pub delete_merged: Option<bool>,
}
operation!(EditRepo: EditRepoIn => RepoView, "code.edit_repository", "Edit repository", "Renames a repository, changes its description or default branch, or has branches deleted once they merged. Links and Git addresses with the old name keep working.");
impl Command for EditRepo {
    fn run(tx: &mut Tx, i: EditRepoIn) -> Result<RepoView, Fault> {
        let mut r = to_change(tx, &i.repo, Level::Manage)?;
        tx.allow(Action::ChangeAccess, &r.scope())?;
        if let Some(name) = i.name.filter(|n| *n != r.name) {
            r.name = give_name(tx, &r.id, &name)?;
            tx.put(&Place { name: r.name.clone(), ..place(tx, &r.id)? })?;
        }
        if let Some(d) = i.description {
            r.description = super::repos::described(&d)?;
        }
        if let Some(b) = i.default_branch.filter(|b| *b != r.default_branch) {
            let there = gate::current(tx, &r, &format!("{HEADS}{b}"))?.is_some();
            let empty = tx.list::<Ref>(&(&r.id,), None, 1)?.items.is_empty();
            if !names::is_ref_name(&b) || !there && !empty {
                return Err(Fault::not_found("such branch. Push it first"));
            }
            r.default_branch = b;
            crate::search::soon(tx, &r)?;
        }
        r.delete_merged = i.delete_merged.unwrap_or(r.delete_merged);
        tx.put(&r)?;
        changed(tx, &r)?;
        show(tx, r)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct VisibilityIn {
    pub repo: String,
    pub visibility: VisibilityName,
}
/// What someone should know before changing who can see a repository.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Consequences {
    pub from: VisibilityName,
    pub to: VisibilityName,
    /// More people will see everything in it: code and its whole history, pull requests, evidence,
    /// check results, and tickets not marked private. What someone has copied cannot be taken back.
    pub opens: bool,
    /// Fewer people will see it. Only those invited, if it becomes private.
    pub closes: bool,
    /// Possible credentials in its history that nobody has allowed. Replace them first.
    pub credentials: usize,
    /// Copies that stay as open as they are now.
    pub forks: usize,
    /// How many members and teams are invited, who keep their access.
    pub invited: usize,
}
fn consequences(v: &View, r: &Repo, to: VisibilityName) -> Result<Consequences, Fault> {
    let now = v.seen(&r.scope())?;
    let (a, b) = (openness(now), openness(to.into()));
    v.as_system("only how many", |v| {
        let mut forks = 0;
        for f in v.by::<Fork>("of", &(&r.id,), None, usize::MAX)?.items {
            let there = v.get::<Place>(&Scope::repo(&f.repo).0)?;
            forks += usize::from(there.is_some_and(|p| openness(p.visibility) > b));
        }
        let found = v.list::<Credential>(&(&r.id,), None, usize::MAX)?.items;
        Ok(Consequences {
            from: now.into(),
            to,
            opens: b > a,
            closes: b < a,
            credentials: found.iter().filter(|c| c.allowed.is_none()).count(),
            forks,
            invited: v.list::<Grant>(&(&r.scope().0,), None, usize::MAX)?.items.len(),
        })
    })
}
operation!(IfVisible: VisibilityIn => Consequences, "code.if_visibility", "What a change of visibility means", "What would happen if a repository became public, visible to the organization, or private. Read this before you change it.");
impl Query for IfVisible {
    fn run(v: &View, i: VisibilityIn) -> Result<Consequences, Fault> {
        let r = find(v, &i.repo)?;
        v.require(&r.scope(), Level::Manage)?;
        consequences(v, &r, i.visibility)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SetVisibilityIn {
    pub repo: String,
    pub visibility: VisibilityName,
    /// The name of the repository, to confirm that you know what this means.
    pub confirm: String,
}
operation!(SetVisibility: SetVisibilityIn => Consequences, "code.set_visibility", "Change visibility", "Makes a repository public, visible to the organization, or private. Look at code.if_visibility first: what others have copied while it was open stays with them.", DESTRUCTIVE);
impl Command for SetVisibility {
    fn run(tx: &mut Tx, i: SetVisibilityIn) -> Result<Consequences, Fault> {
        let r = to_change(tx, &i.repo, Level::Manage)?;
        tx.allow(Action::ChangeAccess, &r.scope())?;
        crate::fix::no_copy(tx, &r.id)?;
        let to: Visibility = i.visibility.into();
        if to == Visibility::Sealed {
            return Err(Fault::invalid("A repository is public, visible to the organization, or private."));
        }
        tx.may_be(&r.scope(), to)?;
        meant(&r, &i.confirm)?;
        let what = consequences(tx, &r, i.visibility)?;
        if what.opens {
            within(tx, &r.id, to)?;
        }
        let p = place(tx, &r.id)?;
        if p.visibility != to {
            tx.put(&Place { visibility: to, ..p })?;
            let e = VisibilityChanged { repo: r.id.clone(), from: what.from, to: what.to };
            tx.emit(&r.scope(), &r.subject(), &e)?;
        }
        Ok(what)
    }
}
/// A copy is never more open than what it was copied from. Otherwise anyone who can read private
/// code could publish it.
fn within(v: &View, repo: &str, to: Visibility) -> Result<(), Fault> {
    let Some(f) = copied_from(v, repo)? else { return Ok(()) };
    let scope = Scope::repo(&f.of);
    let there = v.as_system("whether it is as open", |v| v.get::<Place>(&scope.0))?;
    if there.is_none_or(|p| openness(p.visibility) >= openness(to)) || v.level(&scope)? >= Level::Manage {
        return Ok(());
    }
    Err(Fault::conflict(
        "This is a copy of a repository that fewer people can see. Someone who manages that one has to open it first.",
    ))
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ForkIn {
    /// What to copy.
    pub repo: String,
    /// The name of the copy. The original's name with yours, if left out.
    #[serde(default)]
    pub name: Option<String>,
    /// As open as the original if left out, and never more.
    #[serde(default)]
    pub visibility: Option<VisibilityName>,
}
operation!(MakeFork: ForkIn => RepoView, "code.fork", "Fork repository", "Makes a copy that you manage, with all branches and tags. A guest, or someone from outside, can push to theirs and delete it. Change it as you like, and propose changes back with a pull request. Its workflows run when you push to it, but not for someone outside the organization.");
impl Command for MakeFork {
    fn run(tx: &mut Tx, i: ForkIn) -> Result<RepoView, Fault> {
        let from = find(tx, &i.repo)?;
        tx.allow(Action::Comment, &from.scope())?;
        crate::fix::no_copy(tx, &from.id)?;
        let me = tx.actor().member.clone();
        let who = tx.as_system("their own record", |tx| tx.get::<Member>(&me))?;
        let who =
            who.filter(|m| m.active).ok_or_else(|| Fault::refuse(RefusalCode::SignIn, "Sign in to fork this."))?;
        let there = tx.seen(&from.scope())?;
        let to: Visibility = i.visibility.map_or(there, Into::into);
        if to == Visibility::Sealed || openness(to) > openness(there) {
            return Err(Fault::invalid("A copy cannot be open to more people than the original."));
        }
        let slug: String =
            who.name.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).collect::<Vec<_>>().join("-");
        let slug = slug.trim_matches('-');
        let name = i.name.unwrap_or_else(|| format!("{}-{}", from.name, if slug.is_empty() { &me } else { slug }));
        let outside = who.role == Role::Outsider;
        // Neither of them manages anything here. They push to their copy, and can delete it.
        let visits = outside || who.role == Role::Guest;
        let r = if visits {
            // Each of them has at most one copy, so nobody fills the server with them.
            let own = tx.as_system("only their own", |tx| tx.by::<Fork>("of", &(&from.id,), None, usize::MAX))?;
            if own.items.iter().any(|f| f.by == me) {
                return Err(Fault::conflict("You have a copy of this repository already. Use that one."));
            }
            if outside && to != Visibility::Public {
                return Err(Fault::invalid("Your copy of public code is public too. Leave out visibility."));
            }
            start(tx, &who, &name, &from.description, to.into(), &from.default_branch)?
        } else {
            let me = may_start(tx)?;
            start(tx, &me, &name, &from.description, to.into(), &from.default_branch)?
        };
        tx.as_system("a new copy", |tx| {
            tx.put(&Fork { repo: r.id.clone(), of: from.id.clone(), by: me.clone() })?;
            if visits { tx.put(&Copy { scope: r.scope(), member: me.clone() }) } else { Ok(()) }
        })?;
        life::copy(tx, &from, &r)?;
        tx.emit(&from.scope(), &from.subject(), &Forked { repo: from.id.clone(), fork: r.id.clone() })?;
        show(tx, r)
    }
}

operation!(Forks: Which => Vec<RepoView>, "code.forks", "Forks", "The copies of a repository that you can read.");
impl Query for Forks {
    fn run(v: &View, i: Which) -> Result<Vec<RepoView>, Fault> {
        let r = find(v, &i.repo)?;
        let mut out = Vec::new();
        for f in v.by::<Fork>("of", &(&r.id,), None, 1000)?.items {
            if let Some(r) = v.get::<Repo>(&f.repo)? {
                out.push(show(v, r)?);
            }
        }
        Ok(out)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct BranchIn {
    /// The copy.
    pub repo: String,
    /// The default branch if left out.
    #[serde(default)]
    pub branch: Option<String>,
}
/// How a branch of a copy compares with the same branch of the original.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Behind {
    /// The original.
    pub original: String,
    pub branch: String,
    /// Commits the copy does not have yet. At most 10,000 are counted.
    pub behind: usize,
    /// Commits only the copy has.
    pub ahead: usize,
}
struct Sides {
    from: Repo,
    name: String,
    here: Option<Oid>,
    there: Oid,
}
fn sides(v: &View, r: &Repo, branch: Option<String>) -> Result<Sides, Fault> {
    let f = copied_from(v, &r.id)?.ok_or_else(|| Fault::invalid("This repository is not a copy of another one."))?;
    let from = find(v, &f.of).ok().filter(Repo::is_here);
    let from = from.ok_or_else(|| Fault::not_found("original any more that you can read"))?;
    let name = format!("{HEADS}{}", branch.unwrap_or_else(|| r.default_branch.clone()));
    let there =
        gate::current(v, &from, &name)?.ok_or_else(|| Fault::not_found("such branch in the original"))?.target();
    Ok(Sides { here: gate::current(v, r, &name)?.map(|x| x.target()), there, from, name })
}
operation!(ForkState: BranchIn => Behind, "code.compare_fork", "Compare with original", "How far a branch of a fork is behind the original, and what only the fork has.");
impl Query for ForkState {
    fn run(v: &View, i: BranchIn) -> Result<Behind, Fault> {
        let r = find(v, &i.repo)?;
        let s = sides(v, &r, i.branch)?;
        let (mine, theirs) = (r.reader(v)?, s.from.reader(v)?);
        // Each side's commits, as far as the other does not have them in this branch.
        let both = life::Both(&mine, &theirs);
        let count = |a: Option<Oid>, b: Option<Oid>| {
            let (a, b): (Vec<Oid>, Vec<Oid>) = (a.into_iter().collect(), b.into_iter().collect());
            Ok::<_, Fault>(walk::log(&both, &a, &b, 0, 10_000).map_err(fault)?.len())
        };
        let (behind, ahead) = (count(Some(s.there), s.here)?, count(s.here, Some(s.there))?);
        Ok(Behind { original: s.from.name, branch: s.name[HEADS.len()..].into(), behind, ahead })
    }
}
operation!(SyncFork: BranchIn => Move, "code.sync_fork", "Sync fork", "Brings what is new in the original to a branch of your copy. If the copy has commits of its own there, the two are merged.");
impl Command for SyncFork {
    fn run(tx: &mut Tx, i: BranchIn) -> Result<Move, Fault> {
        let r = to_change(tx, &i.repo, Level::Write)?;
        let s = sides(tx, &r, i.branch)?;
        let (mine, theirs) = (r.reader(tx)?, s.from.reader(tx)?);
        let both = life::Both(&mine, &theirs);
        let has = |a, b| walk::is_ancestor(&both, a, b).map_err(fault);
        let mut to = s.there;
        let mut made = life::bring(&theirs, &mine, s.there)?;
        if let Some(here) = s.here {
            if has(s.there, here)? {
                return Ok(Move { name: s.name, from: s.here, to: s.here });
            }
            if !has(here, s.there)? {
                let m = merge::commits(&both, here, s.there).map_err(fault)?;
                if !m.conflicts.is_empty() {
                    let (n, first) = (m.conflicts.len(), &m.conflicts[0].path);
                    let more = if n > 1 { format!(" and {} more", n - 1) } else { String::new() };
                    return Err(Fault::conflict(format!(
                        "Both changed {first}{more} in ways that do not go together. Merge the original with Git and settle them, then push.",
                    )));
                }
                let message = format!("Merge {} of {}", &s.name[HEADS.len()..], s.from.name);
                let c = NewCommit { tree: m.tree, parents: vec![here, s.there], message: &message, author: None };
                let c = commits::make(tx, c)?;
                to = c.id();
                made.extend(m.made);
                made.push(c);
            }
        }
        life::store(tx, &r, &made)?;
        let m = Move { name: s.name, from: s.here, to: Some(to) };
        gate::move_ref(tx, &r, &m, &Through::Push)?;
        Ok(m)
    }
}

operation!(Archive: Which => RepoView, "code.archive", "Archive repository", "Keeps a repository as it is: it can be read and not changed, until someone opens it again.");
impl Command for Archive {
    fn run(tx: &mut Tx, i: Which) -> Result<RepoView, Fault> {
        put(tx, &i.repo, RepoState::Archived)
    }
}
operation!(Unarchive: Which => RepoView, "code.unarchive", "Open archived repository", "Lets an archived repository be changed again.");
impl Command for Unarchive {
    fn run(tx: &mut Tx, i: Which) -> Result<RepoView, Fault> {
        put(tx, &i.repo, RepoState::Active)
    }
}
fn put(tx: &mut Tx, repo: &str, state: RepoState) -> Result<RepoView, Fault> {
    let mut r = find(tx, repo)?;
    tx.require(&r.scope(), Level::Manage)?;
    tx.allow(Action::ChangeAccess, &r.scope())?;
    if !r.is_here() {
        return Err(super::closed(tx, &r)?);
    }
    if r.state != state {
        r.state = state;
        tx.put(&r)?;
        changed(tx, &r)?;
    }
    show(tx, r)
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeleteIn {
    pub repo: String,
    /// The name of the repository, to confirm that you mean this one.
    pub confirm: String,
}
/// A repository that can still be brought back.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DeletedView {
    pub repo: String,
    pub name: String,
    pub by: Author,
    /// Milliseconds since 1970, as is the other.
    pub at: u64,
    /// Until when it can be restored.
    pub until: u64,
}
impl From<Deleted> for DeletedView {
    fn from(d: Deleted) -> Self {
        DeletedView { repo: d.repo, name: d.name, by: d.by, at: d.at, until: d.until }
    }
}
operation!(DeleteRepo: DeleteIn => DeletedView, "code.delete", "Delete repository", "Takes a repository away from everyone, with its pull requests, tickets and releases. Those who managed it can restore it for 30 days. Then it is gone for good.", DESTRUCTIVE);
impl Command for DeleteRepo {
    fn run(tx: &mut Tx, i: DeleteIn) -> Result<DeletedView, Fault> {
        let r = find(tx, &i.repo)?;
        let me = tx.actor().member.clone();
        let own = tx.as_system("whether it is their own copy", |tx| tx.get::<Copy>(&r.scope().0))?;
        if own.is_none_or(|c| c.member != me) || tx.level(&r.scope())? < Level::Write {
            tx.require(&r.scope(), Level::Manage)?;
            tx.allow(Action::ChangeAccess, &r.scope())?;
        }
        meant(&r, &i.confirm)?;
        Ok(life::delete(tx, r)?.into())
    }
}
operation!(DeletedRepos: ::access::model::Nothing => Vec<DeletedView>, "code.deleted", "Deleted repositories", "Repositories deleted in the last 30 days that you can restore.");
impl Query for DeletedRepos {
    fn run(v: &View, _: ::access::model::Nothing) -> Result<Vec<DeletedView>, Fault> {
        let all = v.as_system("filtered below", |v| v.list::<Deleted>(&(), None, usize::MAX))?.items;
        let mut out = Vec::new();
        for d in all {
            if life::managed(v, &d)? {
                out.push(d.into());
            }
        }
        Ok(out)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct RestoreIn {
    /// Its identifier, from `code.deleted`.
    pub repo: String,
}
operation!(Restore: RestoreIn => RepoView, "code.restore", "Restore repository", "Brings a deleted repository back as it was, with everyone's access.");
impl Command for Restore {
    fn run(tx: &mut Tx, i: RestoreIn) -> Result<RepoView, Fault> {
        let d = tx.as_system("checked next", |tx| tx.get::<Deleted>(&i.repo))?;
        match d {
            Some(d) if life::managed(tx, &d)? => {
                let r = life::restore(tx, d)?;
                show(tx, r)
            }
            _ => Err(Fault::not_found("such deleted repository")),
        }
    }
}
