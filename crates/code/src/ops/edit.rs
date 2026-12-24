//! Changing files without a clone (CODE-6).

use super::to_change;
use crate::commits::{self, NewCommit};
use crate::gate::{self, Move, Through};
use crate::model::*;
use crate::packs::{Packs, Reader, fault};
use crate::secrets;
use files::store::Files;
use kernel::*;
use objects::edit::{self, Edits};
use objects::{Kind, Mode, Object, Oid, Source, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Larger files belong in a push, where they are not held in memory.
const LARGEST: u64 = 50 << 20;

/// One change to the files. Paths are from the top of the repository, such as `src/main.rs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum FileEdit {
    /// Puts text in a file that is already there. A file that can be run stays so.
    Write { path: String, text: String },
    /// Adds a file with this text. Refused if something is there.
    Add { path: String, text: String },
    /// Adds or replaces a file with one you have uploaded.
    Upload {
        path: String,
        /// As given by `files.put` or an upload.
        file: String,
    },
    /// Moves or renames a file, or a folder with all that is in it.
    Move { path: String, to: String },
    /// Deletes a file, or a folder with all that is in it.
    Delete { path: String },
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditIn {
    pub repo: String,
    /// The branch to change, or to start from. The default branch if left out.
    #[serde(default)]
    pub branch: Option<String>,
    /// The commit you were looking at. The edit is refused if a file it touches has changed on the
    /// branch since. Leave it out only while the repository is empty.
    #[serde(default)]
    pub from: Option<Oid>,
    /// Puts the commit on a new branch with this name and leaves the other as it is. For proposing
    /// a change, and for branches you cannot push to.
    #[serde(default)]
    pub new_branch: Option<String>,
    /// What the change is for. The first line is its title.
    pub message: String,
    /// Made in this order, as one commit. At most 1,000.
    pub changes: Vec<FileEdit>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditOut {
    pub commit: Oid,
    pub branch: String,
}

/// The files as they are after some of the changes, and the objects made so far.
struct Desk {
    s: Reader,
    root: Oid,
    new: BTreeMap<Oid, Object>,
    /// Paths that were changed. Nobody else may have changed them since they were looked at.
    touched: BTreeSet<String>,
}
impl Source for Desk {
    fn object(&self, id: Oid) -> objects::Result<Option<Object>> {
        if let Some(o) = self.new.get(&id) { Ok(Some(o.clone())) } else { self.s.object(id) }
    }
}
impl Desk {
    fn keep(&mut self, o: Object) -> Oid {
        let id = o.id();
        self.new.insert(id, o);
        id
    }
    fn at(&self, path: &str) -> Result<Option<(Mode, Oid)>, Fault> {
        at(self, self.root, path)
    }
    fn there(&self, path: &str) -> Result<(Mode, Oid), Fault> {
        self.at(path)?.ok_or_else(|| Fault::conflict(format!("There is nothing at {path}. It may have moved.")))
    }
    fn free(&self, path: &str) -> Result<(), Fault> {
        for (i, _) in path.match_indices('/') {
            if self.at(&path[..i])?.is_some_and(|(m, _)| m != Mode::Folder) {
                return Err(Fault::conflict(format!("{} is a file, so nothing can be inside it.", &path[..i])));
            }
        }
        match self.at(path)? {
            Some(_) => Err(Fault::conflict(format!("There is something at {path} already. Choose another name."))),
            None => Ok(()),
        }
    }
    fn put(&mut self, path: &str, what: Option<(Mode, Oid)>) -> Result<(), Fault> {
        let (root, made) = edit::tree(self, self.root, &Edits::from([(path.to_owned(), what)])).map_err(fault)?;
        self.root = root;
        self.new.extend(made.into_iter().map(|o| (o.id(), o)));
        self.touched.insert(path.to_owned());
        Ok(())
    }
    /// Replaces what a file holds and keeps what kind of file it is.
    fn replace(&mut self, path: &str, data: Vec<u8>) -> Result<(), Fault> {
        let (mode, _) = self.there(path)?;
        if !matches!(mode, Mode::File | Mode::Executable) {
            let what = match mode {
                Mode::Folder => "folder",
                Mode::Link => "link to another path",
                _ => "commit of another repository",
            };
            return Err(Fault::conflict(format!("{path} is a {what}, not a file with text. Name a file.")));
        }
        let id = self.keep(Object::new(Kind::Blob, data));
        self.put(path, Some((mode, id)))
    }
    fn add(&mut self, path: &str, data: Vec<u8>) -> Result<(), Fault> {
        self.free(path)?;
        let id = self.keep(Object::new(Kind::Blob, data));
        self.put(path, Some((Mode::File, id)))
    }
    /// What was made and is part of the result.
    fn result(mut self) -> Vec<Object> {
        let (mut open, mut out) = (vec![self.root], Vec::new());
        while let Some(id) = open.pop() {
            let Some(o) = self.new.remove(&id) else { continue };
            if o.kind == Kind::Tree {
                open.extend(o.tree().unwrap_or_default().into_iter().map(|e| e.id));
            }
            out.push(o);
        }
        out
    }
}
fn at(s: &impl Source, root: Oid, path: &str) -> Result<Option<(Mode, Oid)>, Fault> {
    Ok(walk::at_path(s, root, path).map_err(fault)?.map(|e| (e.mode, e.id)))
}

/// A path as it is kept. Refuses what a file cannot be called.
fn path(p: &str) -> Result<String, Fault> {
    let p = p.trim_matches('/');
    let bad = |n: &str| !edit::is_name(n) || n.chars().any(char::is_control) || n.len() > 255;
    if p.is_empty() || p.len() > 4096 || p.split('/').any(bad) {
        return Err(Fault::invalid(format!("{p:?} cannot be the path of a file. Give one such as docs/guide.md.")));
    }
    Ok(p.to_owned())
}

fn uploaded(tx: &mut Tx, id: &str) -> Result<Vec<u8>, Fault> {
    let mine = Scope::member(&tx.actor().member);
    let found = tx.get::<files::File>(&id.to_owned())?.filter(|f| f.place == mine);
    let f = found.ok_or_else(|| Fault::not_found("unused file of yours with this identifier"))?;
    if f.size > LARGEST {
        return Err(Fault::invalid(format!("{} is larger than 50 MB. Add it with git push.", f.name)));
    }
    let data = tx.service::<Files>()?.read(&f.hash)?;
    // The repository has its own copy from here on.
    files::remove(tx, id)?;
    Ok(data)
}

fn change(tx: &mut Tx, d: &mut Desk, c: FileEdit) -> Result<(), Fault> {
    match c {
        FileEdit::Write { path: p, text } => d.replace(&path(&p)?, text.into_bytes()),
        FileEdit::Add { path: p, text } => d.add(&path(&p)?, text.into_bytes()),
        FileEdit::Upload { path: p, file } => {
            let (p, data) = (path(&p)?, uploaded(tx, &file)?);
            if d.at(&p)?.is_some() { d.replace(&p, data) } else { d.add(&p, data) }
        }
        FileEdit::Move { path: p, to } => {
            let (p, to) = (path(&p)?, path(&to)?);
            let what = d.there(&p)?;
            if to.starts_with(&format!("{p}/")) {
                return Err(Fault::invalid(format!("{p} cannot move into itself. Choose another folder.")));
            }
            d.free(&to)?;
            d.put(&p, None)?;
            d.put(&to, Some(what))
        }
        FileEdit::Delete { path: p } => {
            let p = path(&p)?;
            d.there(&p)?;
            d.put(&p, None)
        }
    }
}

operation!(Edit: EditIn => EditOut, "code.edit", "Edit files", "Changes, adds, moves and deletes files as one signed commit, on a branch or on a new one. The rules for the branch apply, as with git push. To propose a change, give new_branch and open a pull request from it.");
impl Command for Edit {
    fn run(tx: &mut Tx, i: EditIn) -> Result<EditOut, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let message = i.message.trim();
        if message.lines().next().is_none_or(|l| l.trim().is_empty()) || message.len() > 60_000 {
            return Err(Fault::invalid("Say what the change is for. The first line is its title."));
        }
        if i.changes.is_empty() || i.changes.len() > 1000 {
            return Err(Fault::invalid("Make from 1 to 1,000 changes at a time."));
        }
        let branch = i.branch.unwrap_or_else(|| repo.default_branch.clone());
        let tip = gate::current(tx, &repo, &format!("{HEADS}{branch}"))?.map(|r| r.target());
        let s = repo.reader(tx)?;
        let looked_at = match i.from {
            Some(f) if s.kind(f)? == Some(Kind::Commit) => Some(f),
            Some(f) => return Err(Fault::not_found(&format!("commit {}", f.short()))),
            None if tip.is_some() => {
                return Err(Fault::invalid(
                    "Give the commit you were looking at as from, so that nobody's work is lost.",
                ));
            }
            None => None,
        };
        if let Some(n) = &i.new_branch
            && gate::current(tx, &repo, &format!("{HEADS}{n}"))?.is_some()
        {
            return Err(Fault::conflict(format!("There is a branch called {n} already. Choose another name.")));
        }
        if tip.is_none() && looked_at.is_some() {
            return Err(Fault::not_found(&format!("branch called {branch}")));
        }
        // A new branch starts from what they were looking at. An edit of a branch goes on top of
        // what is there now.
        let parent = if i.new_branch.is_some() { looked_at } else { tip };
        let tree = |s: &Reader, c: Option<Oid>| {
            Ok::<_, Fault>(c.map(|c| s.commit(c)).transpose().map_err(fault)?.map(|c| c.tree))
        };
        let (now, then) = (tree(&s, parent)?, tree(&s, looked_at)?);
        let empty = Object::from_tree(vec![]);
        let root = now.unwrap_or_else(|| empty.id());
        let mut d = Desk { s, root, new: BTreeMap::from([(empty.id(), empty)]), touched: BTreeSet::new() };
        for c in i.changes {
            change(tx, &mut d, c)?;
        }
        if let (Some(now), Some(then)) = (now, then) {
            let mut moved_on = Vec::new();
            for p in &d.touched {
                if at(&d.s, now, p)? != at(&d.s, then, p)? {
                    moved_on.push(p.clone());
                }
            }
            if !moved_on.is_empty() {
                let e = format!(
                    "Someone changed {} on {branch} since you started. Look at the new version, then make your change again, or put yours on a new branch.",
                    moved_on.join(", ")
                );
                return Err(Fault::conflict(e).with(json!({ "changed": moved_on, "now": parent })));
            }
        }
        if d.root == root {
            return Err(Fault::conflict(
                "This changes nothing, so there is no commit to make. Change something first.",
            ));
        }
        let new = NewCommit { tree: d.root, parents: parent.into_iter().collect(), message, author: None };
        let commit = commits::make(tx, new)?;
        let id = commit.id();
        let mut objects = d.result();
        objects.push(commit);
        let found: Vec<_> = objects.iter().flat_map(secrets::look).collect();
        let pack = tx.service::<Arc<Packs>>()?.keep(&repo.id, &objects)?;
        tx.put(&Pack { looked: secrets::LOOKED, ..pack })?;
        if !found.is_empty() {
            secrets::check(tx, &repo, &found, &repo.reader(tx)?, &[id])?;
        }
        let (branch, from) = i.new_branch.map_or((branch, tip), |n| (n, None));
        gate::move_ref(tx, &repo, &Move { name: format!("{HEADS}{branch}"), from, to: Some(id) }, &Through::Push)?;
        Ok(EditOut { commit: id, branch })
    }
}
