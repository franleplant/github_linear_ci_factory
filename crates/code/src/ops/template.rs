//! A new repository out of another one (CODE-21): its files, rules, workflows and labels, and
//! nothing of its history.

use super::find;
use crate::commits::{self, NewCommit};
use crate::gate;
use crate::large::{LargeFile, Pointer};
use crate::life::{openness, place, store};
use crate::model::*;
use crate::packs::{Reader, fault};
use ::rules::access::{Action, Visibility};
use kernel::op::RefusalCode;
use kernel::trust::Untrusted;
use kernel::*;
use objects::{Mode, Object, Oid, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What a repository has that other areas keep. `crates/app` fills this in, because areas do not
/// depend on each other.
#[derive(Clone, Copy)]
pub struct Along {
    pub look: fn(&View, &Repo) -> Result<Beside, Fault>,
    /// Copies it as whoever asks, with the rules if they are wanted.
    pub bring: fn(&mut Tx, from: &Repo, to: &Repo, rules: bool) -> Result<(), Fault>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Beside {
    pub rules: Vec<TemplateRule>,
    pub workflows: Vec<TemplateWorkflow>,
    /// The labels it offers for tickets.
    pub labels: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TemplateRule {
    /// What it is about.
    pub title: String,
    /// What it asks for, one thing in each sentence.
    pub says: Vec<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TemplateWorkflow {
    pub name: String,
    /// The file it is in. Absent if it is kept outside of the code.
    pub path: Option<String>,
    /// Why it does not run in the new repository until a person with manage access accepts it or
    /// turns it on. Empty if it runs at once.
    pub waits_for: Vec<String>,
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct TemplateIn {
    /// The repository to create one from.
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RepositoryTemplate")]
pub struct TemplateView {
    pub repo: String,
    /// The commit whose files are copied, which is the last of the default branch.
    pub commit: Oid,
    /// How many files that is.
    pub files: usize,
    #[serde(flatten)]
    pub beside: Beside,
    /// Only a person can create a repository from it with its rules. Others leave the rules out.
    pub rules_need_person: bool,
    /// What stays behind.
    pub left_out: Vec<String>,
}
const LEFT_OUT: [&str; 4] = [
    "Its history, other branches, tags and releases.",
    "Its pull requests, tickets and evidence.",
    "The values of its secrets. A workflow that needs one waits until someone gives it.",
    "Who has access to it.",
];
operation!(Template: TemplateIn => TemplateView, "code.template", "What a template gives", "What a new repository would get if you create it from this one with `code.create`: its files, rules, workflows and labels. It also says which workflows wait for a person, and what stays behind.");
impl Query for Template {
    fn run(v: &View, i: TemplateIn) -> Result<TemplateView, Fault> {
        let (repo, tip) = usable(v, &i.repo)?;
        let s = repo.reader(v)?;
        let files = files(&s, s.commit(tip).map_err(fault)?.tree)?;
        let beside = (v.service::<Along>()?.look)(v, &repo)?;
        Ok(TemplateView {
            commit: tip,
            files: files.count,
            rules_need_person: !beside.rules.is_empty(),
            beside,
            left_out: LEFT_OUT.map(String::from).to_vec(),
            repo: repo.name,
        })
    }
}

/// The repository to copy, and the commit it is at.
fn usable(v: &View, name: &str) -> Result<(Repo, Oid), Fault> {
    let repo = find(v, name)?;
    if !repo.is_here() {
        return Err(Fault::conflict("This repository is somewhere else now, so nothing can be created from it here."));
    }
    crate::fix::no_copy(v, &repo.id)?;
    match gate::current(v, &repo, &format!("{HEADS}{}", repo.default_branch))? {
        Some(r) => Ok((repo, r.target())),
        None => Err(Fault::conflict(format!("{} has no files yet. Push some, or choose another template.", repo.name))),
    }
}
struct Files {
    /// Each content once, folders too.
    ids: BTreeSet<Oid>,
    count: usize,
}
/// Everything in a folder.
fn files(s: &Reader, tree: Oid) -> Result<Files, Fault> {
    const MOST: usize = 50_000;
    let mut out = Files { ids: BTreeSet::from([tree]), count: 0 };
    let mut open = vec![tree];
    while let Some(folder) = open.pop() {
        for e in s.tree(folder).map_err(fault)? {
            match e.mode {
                // It is another repository's commit.
                Mode::Submodule => continue,
                // Where it is there twice, its files count twice.
                Mode::Folder => open.push(e.id),
                _ => out.count += 1,
            }
            out.ids.insert(e.id);
            if out.count > MOST || open.len() > MOST {
                return Err(Fault::invalid(
                    "This has more than 50,000 files, which is too many for a template. Fork it, or push the files with Git.",
                ));
            }
        }
    }
    Ok(out)
}

/// Refuses early, and says what to do instead, before anything is made.
pub(crate) fn may_use(tx: &Tx, name: &str, visibility: Visibility, rules: bool) -> Result<(Repo, Oid), Fault> {
    let (from, tip) = usable(tx, name)?;
    if openness(visibility) > openness(place(tx, &from.id)?.visibility) && tx.level(&from.scope())? < Level::Manage {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            format!(
                "More people could read this than can read {}, and it has the same files. Make it as private, or ask someone who manages {} to create it.",
                from.name, from.name
            ),
        ));
    }
    let along = tx.service::<Along>()?;
    // Whoever creates it manages it, so what is left to ask is whether they are a person.
    if rules
        && tx.allow(Action::ChangeRules, &Scope::member(&tx.actor().member)).is_err()
        && !(along.look)(tx, &from)?.rules.is_empty()
    {
        return Err(Fault::refuse(
            RefusalCode::Forbidden,
            format!(
                "{} has rules, and only a person sets rules. Ask a person to create this, or give `without_rules` and propose the rules afterwards with `rules.propose`.",
                from.name
            ),
        ));
    }
    Ok((from, tip))
}

/// Puts everything in a repository that was just made and is empty.
pub(crate) fn fill(tx: &mut Tx, (from, tip): (Repo, Oid), to: &Repo, rules: bool) -> Result<(), Fault> {
    /// What fits in memory without trouble.
    const MOST: usize = 200 << 20;
    let s = from.reader(tx)?;
    let tree = s.commit(tip).map_err(fault)?.tree;
    let (mut made, mut large, mut size): (Vec<Object>, _, usize) = (Vec::new(), Vec::new(), 0);
    for id in files(&s, tree)?.ids {
        let o = s.need(id).map_err(fault)?;
        size += o.data.len();
        if size > MOST {
            return Err(Fault::invalid(
                "The files of this are more than 200 MB, which is too much for a template. Fork it, or push the files with Git.",
            ));
        }
        if let Some(p) = Pointer::read(&o.data) {
            large.extend(tx.get::<LargeFile>(&(from.id.clone(), p.hash))?);
        }
        made.push(o);
    }
    // Its name is for those who can read it.
    let same = openness(place(tx, &to.id)?.visibility) <= openness(place(tx, &from.id)?.visibility);
    let message = if same { format!("Begin with the files of {}", from.name) } else { "Begin with a template".into() };
    let commit = commits::make(tx, NewCommit { tree, parents: vec![], message: &message, author: None })?;
    let id = commit.id();
    made.push(commit);
    store(tx, to, &made)?;
    tx.as_system("whoever can read a file there can put it here", |tx| {
        large.into_iter().try_for_each(|l| tx.put(&LargeFile { repo: to.id.clone(), ..l }))
    })?;
    // Copying code is no reason to rely on it.
    let was = gate::current(tx, &from, &format!("{HEADS}{}", from.default_branch))?;
    let untrusted = match was {
        Some(r) if !tx.is_trusted(&from.scope(), &r.origin)? => r.origin.untrusted.or(Some(Untrusted::Author)),
        _ => None,
    };
    gate::begin(tx, to, id, untrusted)?;
    (tx.service::<Along>()?.bring)(tx, &from, to, rules)
}
