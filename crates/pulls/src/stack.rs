//! Pull requests that build on each other (PR-12). One that goes into the branch of another is on
//! top of it. When the lower one changes or merges, those above take that in by themselves, with a
//! commit that joins the two, so nobody's own copy of the branch is ever rewritten.

use crate::change;
use crate::life;
use crate::model::*;
use crate::ops::{Which, mine};
use crate::ready::below;
use code::Repo;
use code::gate::{self, Merge, Move, Through};
use code::model::HEADS;
use code::packs::fault;
use kernel::*;
use objects::merge::{self, With};
use objects::{Object, Oid, Source, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub fn register(r: Registry) -> Registry {
    r.query::<Stack>().command::<CatchUp>().timer("pulls.take_in", take_in_now)
}

/// Open pull requests that go into the branch of this one.
pub fn above(v: &View, p: &Pull) -> Result<Vec<Pull>, Fault> {
    if p.from.repo != p.repo {
        return Ok(vec![]);
    }
    let all = v.by::<Pull>("into", &(&p.repo, &p.from.branch), None, usize::MAX)?.items;
    Ok(all.into_iter().filter(|a| a.id != p.id).collect())
}
/// The nearest one that this builds on, however far down, whose author was asked for changes and has not answered.
pub fn sent_back_below(v: &View, p: &Pull) -> Result<Option<Pull>, Fault> {
    let mut seen = BTreeSet::from([p.id]);
    let mut next = below(v, p)?;
    while let Some(b) = next.filter(|b| seen.insert(b.id)) {
        if crate::count::sent_back(v, &b)? {
            return Ok(Some(b));
        }
        next = below(v, &b)?;
    }
    Ok(None)
}
/// The same, and those that go into theirs, however high it is.
pub fn all_above(v: &View, p: &Pull) -> Result<Vec<Pull>, Fault> {
    let (mut all, mut seen) = (above(v, p)?, BTreeSet::from([p.id]));
    let mut at = 0;
    while let Some(next) = all.get(at).cloned() {
        at += 1;
        if seen.insert(next.id) {
            let more = above(v, &next)?;
            all.extend(more.into_iter().filter(|m| !seen.contains(&m.id)));
        }
    }
    let mut once = BTreeSet::new();
    all.retain(|a| a.id != p.id && once.insert(a.id));
    Ok(all)
}

enum Taken {
    /// It was all there already.
    Nothing,
    Commit(Oid),
    /// These files do not go together.
    Conflicts(Vec<String>),
    /// The rules for its branch are against it.
    NotAllowed,
}
/// Takes what is new below into the branch of a pull request. `base` is what it was built on
/// before.
///
/// Without `base`, that is worked out from history. After a lower pull request was squashed or
/// rewritten, history does not say that its commits are the ones that came back in another form.
fn take_in(tx: &mut Tx, p: &Pull, base: Option<Oid>, onto: Oid) -> Result<Taken, Fault> {
    let repo = change::repo(tx, &p.repo)?;
    let s = repo.reader(tx)?;
    if walk::is_ancestor(&s, onto, p.head).map_err(fault)? {
        return Ok(Taken::Nothing);
    }
    let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(fault);
    let m = match base {
        Some(b) => merge::trees(&s, tree(b)?, tree(p.head)?, tree(onto)?),
        None => merge::commits(&s, p.head, onto),
    }
    .map_err(fault)?;
    if !m.conflicts.is_empty() {
        return Ok(Taken::Conflicts(m.conflicts.into_iter().map(|c| c.path).collect()));
    }
    let who = change::person(tx, "")?;
    let c = change::commit(tx, m.tree, vec![p.head, onto], who, &format!("Take in {}", p.into))?;
    let to = c.id();
    let mut made = m.made;
    made.push(c);
    // The new branch has everything the one below has, and can be relied on no more than that.
    let under = gate::current(tx, &repo, &format!("{HEADS}{}", p.into))?.and_then(|r| r.origin().untrusted);
    let name = format!("{HEADS}{}", p.from.branch);
    let through = Through::Merge(Merge { untrusted: under.or(p.content.untrusted), ..Merge::default() });
    if !allowed(tx, &repo, &p.from.branch, to, &made, &through)? {
        return Ok(Taken::NotAllowed);
    }
    change::store(tx, &repo, &made)?;
    // Nobody wrote this commit, so nobody becomes a contributor through it.
    let nobody = Contributor { member: String::new(), run: None, asked_by: None };
    tx.put(&Pushed { repo: repo.id.clone(), commit: to, by: nobody })?;
    gate::move_ref(tx, &repo, &Move { name, from: Some(p.head), to: Some(to) }, &through)?;
    Ok(Taken::Commit(to))
}
/// Whether the rules for a branch let this happen by itself. If not, whoever owns it does it.
fn allowed(v: &View, r: &Repo, branch: &str, to: Oid, made: &[Object], how: &Through) -> Result<bool, Fault> {
    let s = r.reader(v)?;
    let with = With::over(&s);
    for o in made {
        with.make(o.clone());
    }
    Ok(gate::judge_in(v, &with, r, branch, Some(to), how)?.missing.is_empty())
}

/// A branch moved, so those that go into it take that in (as the system). Only where that branch
/// is a pull request itself: nobody asked to be kept up to date with an ordinary one.
pub(crate) fn follow(tx: &mut Tx, repo: &str, branch: &str, was: Option<Oid>) -> Result<(), Fault> {
    let lower = tx.by::<Pull>("from", &(repo, branch), None, usize::MAX)?.items;
    if !lower.iter().any(|l| l.repo == repo) {
        return Ok(());
    }
    for p in tx.by::<Pull>("into", &(repo, branch), None, usize::MAX)?.items {
        soon(tx, &p, was)?;
    }
    Ok(())
}
/// Right after this commit, one layer at a time, so that a stack can be of any height.
fn soon(tx: &mut Tx, p: &Pull, base: Option<Oid>) -> Result<(), Fault> {
    if p.from.repo != p.repo {
        return Ok(());
    }
    tx.at("pulls.take_in", &p.scope(), json!({ "pull": p.id, "base": base }), tx.now()).map(drop)
}
fn take_in_now(tx: &mut Tx, payload: &Value) -> Result<(), Fault> {
    let id = payload["pull"].as_u64().unwrap_or_default();
    let Some(p) = tx.get::<Pull>(&id)?.filter(|p| !p.state.is_finished()) else { return Ok(()) };
    let repo = change::repo(tx, &p.repo)?;
    let Some(onto) = change::tip(tx, &repo, &p.into)? else { return Ok(()) };
    // It was built on the old one only if it had that.
    let mut base = payload["base"].as_str().and_then(|b| b.parse::<Oid>().ok());
    if let Some(b) = base
        && !walk::is_ancestor(&repo.reader(tx)?, b, p.head).map_err(fault)?
    {
        base = None;
    }
    // If the two do not go together, the pull request says so by itself.
    take_in(tx, &p, base, onto).map(drop)
}

/// One merged, so those on top of it go where it went (as the system).
pub(crate) fn merged(tx: &mut Tx, lower: &Pull) -> Result<(), Fault> {
    for mut p in above(tx, lower)? {
        if crate::ops::alone(tx, &p.from, &p.repo, &lower.into).is_err() {
            continue;
        }
        let was = p.into.clone();
        life::unqueue(tx, &mut p, "What it builds on has merged.")?;
        p.into.clone_from(&lower.into);
        life::save(tx, &mut p)?;
        soon(tx, &p, Some(lower.head))?;
        let e = Retargeted { pull: p.id, repo: p.repo.clone(), from: was, to: p.into.clone(), after: lower.id };
        change::tell(tx, &p, &e)?;
    }
    Ok(())
}

/// One pull request in a stack.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Layer {
    pub pull: u64,
    pub title: String,
    pub state: State,
    /// The branch it goes into.
    pub into: String,
    /// The pull request right below it. Absent for the lowest one.
    pub on: Option<u64>,
    pub needs_work: bool,
    /// Files that do not go together with what is below.
    pub conflicts: Vec<String>,
    /// It does not have everything that is below it.
    pub behind: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct StackOut {
    /// From the lowest up. One layer if nothing is stacked.
    pub layers: Vec<Layer>,
}
operation!(Stack: Which => StackOut, "pulls.stack", "Stack", "The pull requests that build on each other around one of them, in the order in which they have to merge.");
impl Query for Stack {
    fn run(v: &View, i: Which) -> Result<StackOut, Fault> {
        let mut lowest = get(v, i.pull)?;
        let mut seen = BTreeSet::from([lowest.id]);
        while let Some(b) = below(v, &lowest)?.filter(|b| seen.insert(b.id)) {
            lowest = b;
        }
        let mut layers = Vec::new();
        let mut seen = BTreeSet::from([lowest.id]);
        let mut open = vec![(None, lowest)];
        while let Some((on, p)) = open.pop() {
            let t = if p.state.is_finished() { None } else { change::trial(v, &p)? };
            let mut next = if p.state.is_finished() { vec![] } else { above(v, &p)? };
            next.retain(|a| seen.insert(a.id));
            next.reverse();
            layers.push(Layer {
                pull: p.id,
                title: p.title.clone(),
                state: p.state,
                into: p.into.clone(),
                on,
                needs_work: p.needs_work,
                behind: t.as_ref().is_some_and(|t| t.base != Some(t.onto)),
                conflicts: t.map(|t| t.conflicts).unwrap_or_default(),
            });
            open.extend(next.into_iter().map(|a| (Some(p.id), a)));
        }
        Ok(StackOut { layers })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "BranchPushed")]
pub struct Done {
    /// The last commit of the pull request now.
    pub head: Oid,
}
operation!(CatchUp: Which => Done, "pulls.catch_up", "Bring up to date", "Takes what is new on the target branch into the branch of a pull request, with a commit that joins the two.");
impl Command for CatchUp {
    fn run(tx: &mut Tx, i: Which) -> Result<Done, Fault> {
        let p = mine(tx, i.pull)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, so its branch is left alone."));
        }
        if p.from.repo != p.repo {
            return Err(Fault::conflict("Its branch is in another repository. Bring it up to date there and push it."));
        }
        tx.require(&p.scope(), Level::Write)?;
        let repo = change::repo(tx, &p.repo)?;
        let onto = change::tip(tx, &repo, &p.into)?.ok_or_else(|| Fault::not_found("branch to merge into"))?;
        match tx.as_system("allowed above, and judged by the branch's rules", |tx| take_in(tx, &p, None, onto))? {
            Taken::Nothing => Ok(Done { head: p.head }),
            Taken::Commit(head) => Ok(Done { head }),
            Taken::Conflicts(files) => {
                Err(Fault::conflict("The two changed the same lines. Settle the conflicts first.")
                    .with(json!({ "conflicts": files })))
            }
            Taken::NotAllowed => {
                Err(Fault::conflict("The rules for its branch do not let this happen here. Push it with Git."))
            }
        }
    }
}
