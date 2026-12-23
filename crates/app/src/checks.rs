//! Connects code with workflows: the workflows that a repository keeps, whether its code can be
//! relied on, and the results of checks about it.

use code::model::{BranchDeleted, BranchMoved, HEADS, Ref, Repo};
use kernel::{Event, EventType, Fault, Scope, Tx, View};
use objects::object::Mode;
use objects::{Oid, Source, walk};
use workflows::in_code::{self, Code, CodeFile, FOLDER};
use workflows::model::{Check, CheckEnded, CheckState};

/// The most files, and bytes in one, that are looked at.
const FILES: usize = 200;
const LARGEST: usize = 256 << 10;

/// Before workflows look at the same event, so that what a push brings is in force for that push.
pub fn on_branch(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let deleted = e.kind == BranchDeleted::KIND;
    if !deleted && e.kind != BranchMoved::KIND {
        return Ok(());
    }
    let (Some(repo), Some(branch)) = (e.data["repo"].as_str(), e.data["branch"].as_str()) else { return Ok(()) };
    let why = "the repository's own workflows follow its branches";
    let Some((repo, files)) = tx.as_system(why, |tx| {
        let Some(repo) = tx.get::<Repo>(&repo.to_owned())? else { return Ok(None) };
        let to = e.data["to"].as_str().and_then(|t| t.parse::<Oid>().ok());
        let files = to.map(|to| read(tx, &repo, to)).transpose()?.unwrap_or_default();
        Ok(Some((repo, files)))
    })?
    else {
        return Ok(());
    };
    if branch != repo.default_branch {
        in_code::on_branch(tx, &repo.id, branch, &files)
    } else if deleted {
        Ok(())
    } else {
        in_code::settle(tx, &repo.id, &files)
    }
}
fn read(v: &View, repo: &Repo, commit: Oid) -> Result<Vec<CodeFile>, Fault> {
    let code = repo.reader(v)?;
    let damaged = |e| code::packs::fault(e);
    let tree = code.commit(commit).map_err(damaged)?.tree;
    let Some(folder) = walk::at_path(&code, tree, FOLDER).map_err(damaged)? else { return Ok(Vec::new()) };
    if folder.mode != Mode::Folder {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for e in code.tree(folder.id).map_err(damaged)?.into_iter().take(FILES) {
        let Ok(name) = String::from_utf8(e.name) else { continue };
        if !name.ends_with(".toml") || !matches!(e.mode, Mode::File | Mode::Executable) {
            continue;
        }
        let bytes = code.blob(e.id).map_err(damaged)?;
        // Cut short it cannot be read, which its page then says.
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(LARGEST)]).into_owned();
        files.push(CodeFile { path: format!("{FOLDER}/{name}"), text, accepted_by: None });
    }
    Ok(files)
}

/// A check has a result: tell the rules for branches, which go by exact contents (G1).
pub fn on_check(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    if e.kind != CheckEnded::KIND {
        return Ok(());
    }
    let text = |name: &str| e.data[name].as_str().unwrap_or_default().to_owned();
    let (repo, commit, name) = (text("repo"), text("commit"), text("name"));
    tx.as_system("the run reports, and not a member", |tx| {
        let Some(c) = tx.get::<Check>(&(repo.clone(), commit.clone(), name.clone()))? else { return Ok(()) };
        let (Some(r), Ok(id)) = (tx.get::<Repo>(&repo)?, commit.parse::<Oid>()) else { return Ok(()) };
        // Another attempt may still follow, or the result may be of a run that was overtaken.
        let passed = match c.state {
            CheckState::Passed => true,
            CheckState::Failed => false,
            _ => return Ok(()),
        };
        // Whoever started it by hand can name any commit.
        let code = r.reader(tx)?;
        if code.kind(id)? != Some(objects::object::Kind::Commit) {
            return Ok(());
        }
        let tree = code.commit(id).map_err(code::packs::fault)?.tree;
        code::checks::report(tx, &r, tree, &name, passed, c.run.as_deref().unwrap_or_default())
    })
}

/// How workflows know whether code can be relied on.
pub struct Trust;
impl Code for Trust {
    fn is_trusted(&self, v: &View, repo: &str, commit: &str) -> Result<bool, Fault> {
        v.as_system("whether a run may be given secrets depends on it", |v| {
            let (Some(r), Ok(id)) = (v.get::<Repo>(&repo.to_owned())?, commit.parse::<Oid>()) else { return Ok(false) };
            let scope = Scope::repo(repo);
            let refs = v.list::<Ref>(&(repo,), None, usize::MAX)?.items;
            let mut good = Vec::new();
            for f in refs {
                if v.is_trusted(&scope, f.origin())? {
                    if f.target() == id {
                        return Ok(true);
                    }
                    if f.name().strip_prefix(HEADS) == Some(r.default_branch.as_str()) {
                        good.push(f.target());
                    }
                }
            }
            // An older version of the default branch can be relied on as much as when it was new.
            let code = r.reader(v)?;
            if code.kind(id)? != Some(objects::object::Kind::Commit) {
                return Ok(false);
            }
            good.into_iter().try_fold(false, |found, tip| {
                Ok(found || walk::is_ancestor(&code, id, tip).map_err(code::packs::fault)?)
            })
        })
    }
}
