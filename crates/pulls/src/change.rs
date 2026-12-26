//! What a pull request would do to its target branch: where the two parted, whether they go
//! together, and the commit that merging makes.

use crate::model::*;
use code::Repo;
use code::commits::{self, NewCommit};
use code::gate;
use code::model::{HEADS, Method, Rule};
use code::packs::{Packs, Reader, fault};
use kernel::*;
use objects::diff;
use objects::merge::{self, Conflict, Merged, With};
use objects::pack::refers_to;
use objects::{Commit, Kind, Object, Oid, Person, Source, walk};
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn repo(v: &View, id: &str) -> Result<Repo, Fault> {
    v.get::<Repo>(&id.to_owned())?.ok_or_else(|| Fault::not_found("such repository"))
}
/// Where a branch is.
pub fn tip(v: &View, repo: &Repo, branch: &str) -> Result<Option<Oid>, Fault> {
    Ok(gate::current(v, repo, &format!("{HEADS}{branch}"))?.map(|r| r.target()))
}

/// The two sides put together, with what had to be made for it.
pub fn together(s: &Reader, onto: Oid, head: Oid) -> Result<(Trial, Merged), Fault> {
    let base = walk::merge_bases(s, onto, head).map_err(fault)?.first().copied();
    let m = merge::commits(s, onto, head).map_err(fault)?;
    let clean = m.conflicts.is_empty();
    let conflicts = m.conflicts.iter().map(|c| c.path.clone()).collect();
    Ok((Trial { onto, head, base, tree: clean.then_some(m.tree), commit: None, conflicts }, m))
}
/// What merging it now would come to. `None` if the target branch is gone.
pub fn trial(v: &View, p: &Pull) -> Result<Option<Trial>, Fault> {
    let repo = repo(v, &p.repo)?;
    let Some(onto) = tip(v, &repo, &p.into)? else { return Ok(None) };
    if let Some(t) = p.trial.as_ref().filter(|t| t.onto == onto && t.head == p.head) {
        return Ok(Some(t.clone()));
    }
    Ok(Some(together(&repo.reader(v)?, onto, p.head)?.0))
}
/// Every place where the two sides do not go together.
pub fn conflicts(v: &View, p: &Pull) -> Result<Vec<Conflict>, Fault> {
    let repo = repo(v, &p.repo)?;
    let Some(onto) = tip(v, &repo, &p.into)? else { return Ok(vec![]) };
    Ok(together(&repo.reader(v)?, onto, p.head)?.1.conflicts)
}

/// Works out the merge again and keeps it, so that checks can run on exactly those contents.
pub(crate) fn refresh(tx: &mut Tx, p: &mut Pull) -> Result<(), Fault> {
    let repo = repo(tx, &p.repo)?;
    let Some(onto) = tip(tx, &repo, &p.into)? else {
        p.trial = None;
        return Ok(());
    };
    if p.trial.as_ref().is_some_and(|t| t.onto == onto && t.head == p.head && (t.commit.is_some() || t.tree.is_none()))
    {
        return Ok(());
    }
    let (mut t, mut m) = together(&repo.reader(tx)?, onto, p.head)?;
    if let Some(tree) = t.tree {
        let message = format!("Try pull request {} on {}\n", p.id, p.into);
        let c = only_to_try(tx, tree, vec![onto, p.head], message);
        t.commit = Some(c.id());
        m.made.push(c);
        store(tx, &repo, &m.made)?;
        gate::keep(tx, &repo, &p.kept_as("merge"), t.commit)?;
        if let Some(commit) = t.commit {
            let source_branch = Some(&p.from).filter(|f| f.repo == p.repo).map(|f| f.branch.clone());
            let e = Tried { pull: p.id, repo: repo.id.clone(), commit, tree, source_branch, head: p.head, onto };
            tell(tx, p, &e)?;
        }
    }
    p.trial = Some(t);
    Ok(())
}
/// Nobody's commit: it is only for trying things on, and never lands itself.
fn only_to_try(v: &View, tree: Oid, parents: Vec<Oid>, message: String) -> Object {
    let who = Person { name: "Plumbline".into(), email: "merge@members.invalid".into(), at: seconds(v), zone: 0 };
    Object::from_commit(&Commit { tree, parents, author: who.clone(), committer: who, signature: None, message })
}
/// Keeps what is left of a pull request without most of it, such as only its tests, so that a run can
/// try that. `made` is what is new in it.
pub fn without(tx: &mut Tx, repo: &Repo, p: &Pull, base: Oid, tree: Oid, made: &mut Vec<Object>) -> Result<Oid, Fault> {
    let c = only_to_try(tx, tree, vec![base], format!("Try the tests of pull request {} without it\n", p.id));
    let commit = c.id();
    made.push(c);
    store(tx, repo, made)?;
    tx.as_system("the change that it is for may be read and tried", |tx| {
        gate::keep(tx, repo, &p.kept_as("without"), Some(commit))
    })?;
    Ok(commit)
}
/// Says that something happened to a pull request. While nobody accepted what came from outside, it
/// counts as from outside, whoever sets it off, so that what it starts is not trusted (ACC-14).
pub(crate) fn tell<E: EventType>(tx: &mut Tx, p: &Pull, e: &E) -> Result<(), Fault> {
    if tx.is_trusted(&p.scope(), &p.content)? {
        return tx.emit(&p.scope(), &p.subject(), e);
    }
    tx.from_outside(|tx| tx.emit(&p.scope(), &p.subject(), e))
}
fn seconds(v: &View) -> i64 {
    i64::try_from(v.now() / 1000).unwrap_or(i64::MAX)
}
/// Puts new objects in a repository.
pub fn store(tx: &mut Tx, repo: &Repo, made: &[Object]) -> Result<(), Fault> {
    if made.is_empty() {
        return Ok(());
    }
    commits::kept(tx)?;
    let pack = tx.service::<Arc<Packs>>()?.keep(&repo.id, made)?;
    tx.as_system("they belong to a change that was allowed", |tx| tx.put(&pack))
}

/// Everything a commit in one repository needs that another one does not have yet.
pub(crate) fn bring(from: &Reader, to: &Reader, head: Oid) -> Result<Vec<Object>, Fault> {
    /// Enough for any change that people review, and little enough to hold in memory.
    const MOST: usize = 100_000;
    let mut open = vec![head];
    let mut seen = BTreeSet::from([head]);
    let mut out = Vec::new();
    while let Some(id) = open.pop() {
        if to.kind(id)?.is_some() {
            continue;
        }
        let o = from.need(id).map_err(fault)?;
        open.extend(refers_to(&o).map_err(fault)?.into_iter().filter(|i| seen.insert(*i)));
        out.push(o);
        if out.len() > MOST {
            return Err(Fault::invalid(
                "This brings more than 100,000 new files and commits. Bring the fork up to date first, or split it.",
            ));
        }
    }
    Ok(out)
}

/// The commits that are only on the pull request's side, oldest first.
pub fn commits(s: &impl Source, onto: Oid, head: Oid, limit: usize) -> Result<Vec<(Oid, Commit)>, Fault> {
    let mut all = walk::log(s, &[head], &[onto], 0, limit).map_err(fault)?;
    all.reverse();
    Ok(all)
}

/// The files that a pull request itself changes.
pub fn paths(v: &View, p: &Pull) -> Result<Vec<String>, Fault> {
    // As the target branch is now, which the last try may not have seen yet.
    let Some(t) = trial(v, p)? else { return Ok(vec![]) };
    changed(&repo(v, &p.repo)?.reader(v)?, t.base, p.head)
}
/// The files that differ between two commits.
pub fn changed(s: &impl Source, from: Option<Oid>, to: Oid) -> Result<Vec<String>, Fault> {
    let tree = |c| s.commit(c).map(|c| c.tree).map_err(fault);
    let changes = diff::trees(s, from.map(tree).transpose()?, Some(tree(to)?)).map_err(fault)?;
    Ok(changes.into_iter().map(|c| c.path).collect())
}

/// How a branch wants changes put on it (MQ-11).
pub fn method(rules: &[Rule]) -> Method {
    let on = || rules.iter().filter(|r| !r.rule.report_only);
    let said = on().filter(|r| r.rule.method.is_some()).max_by_key(|r| (r.set_at, &r.id));
    let linear = on().any(|r| r.rule.linear);
    said.and_then(|r| r.rule.method).unwrap_or(if linear { Method::Squash } else { Method::Merge })
}

/// A member as Git names people.
pub fn person(v: &View, member: &str) -> Result<Person, Fault> {
    let name = v.as_system("a name on a commit", |v| v.get::<Member>(&member.to_owned()))?.map(|m| m.name);
    let email = format!("{}@members.invalid", if member.is_empty() { "plumbline" } else { member });
    Ok(Person { name: name.unwrap_or_else(|| "Plumbline".into()), email, at: seconds(v), zone: 0 })
}

/// A signed commit for `author`, made by Plumbline (CODE-11). [`store`] keeps it.
pub(crate) fn commit(v: &View, tree: Oid, parents: Vec<Oid>, author: Person, message: &str) -> Result<Object, Fault> {
    commits::draft(v, NewCommit { tree, parents, message, author: Some(author) })
}

/// The commit that merging makes, with everything new it needs.
pub struct Landing {
    pub commit: Oid,
    pub method: Method,
    pub made: Vec<Object>,
}
/// Makes what a branch would move to. `None` if the commits cannot be put on it one by one so
/// that the same files come out, which only a rebase can run into.
pub fn landing(v: &View, s: &Reader, p: &Pull, t: &Trial, method: Method, by: &str) -> Result<Option<Landing>, Fault> {
    landing_from(v, s, p, t, method, by, None)
}
/// The same for a pull request that builds on another one, which `onto` has already: `below` is
/// the last commit of that other one.
pub fn landing_from(
    v: &View,
    s: &Reader,
    p: &Pull,
    t: &Trial,
    method: Method,
    by: &str,
    below: Option<Oid>,
) -> Result<Option<Landing>, Fault> {
    let Some(tree) = t.tree else { return Ok(None) };
    let me = person(v, by)?;
    let with = With::over(s);
    // The merge again, for what it made. Nothing is stored until it lands.
    let again = merge::commits(s, t.onto, p.head).map_err(fault)?;
    for o in again.made {
        with.make(o);
    }
    let words = |first: String| {
        let rest = p.description.trim();
        if rest.is_empty() { format!("{first}\n") } else { format!("{first}\n\n{rest}\n") }
    };
    // Once a branch has taken in another one, its commits do not stand by themselves any more.
    // Then all of it lands as one.
    let (mut own, mut method) = (Vec::new(), method);
    if method == Method::Rebase {
        let all = commits(s, below.unwrap_or(t.onto), p.head, usize::MAX)?;
        if all.iter().any(|c| c.1.parents.len() > 1) {
            method = Method::Squash;
        }
        own = all.into_iter().map(|c| c.0).collect();
    }
    let tip = match method {
        Method::Rebase => {
            let r = merge::replay(s, &own, t.onto, &me).map_err(fault)?.ok();
            let Some(r) = r else { return Ok(None) };
            let unsigned = With::over(s);
            for o in r.made {
                if o.kind == Kind::Commit {
                    unsigned.make(o)
                } else {
                    with.make(o)
                };
            }
            if unsigned.commit(r.tip).map_err(fault)?.tree != tree {
                return Ok(None);
            }
            // Those that already are where they belong stay as they are, with their own signatures.
            let mut at = t.onto;
            for (id, c) in commits(&unsigned, t.onto, r.tip, usize::MAX)? {
                at = if c.parents == [at] && own.contains(&id) {
                    id
                } else {
                    with.make(commit(v, c.tree, vec![at], c.author, &c.message)?)
                };
            }
            at
        }
        Method::Merge => {
            let message = words(format!("Merge pull request {}: {}", p.id, p.title));
            with.make(commit(v, tree, vec![t.onto, p.head], me, &message)?)
        }
        Method::Squash => {
            let mut message = words(format!("{} (pull request {})", p.title, p.id));
            let others: BTreeSet<&String> =
                p.contributors.iter().map(|c| &c.member).filter(|m| **m != p.author.member && !m.is_empty()).collect();
            for (n, other) in others.into_iter().enumerate() {
                let o = person(v, other)?;
                message += &format!("{}Co-authored-by: {} <{}>\n", if n == 0 { "\n" } else { "" }, o.name, o.email);
            }
            let author = person(v, &p.author.member)?;
            with.make(commit(v, tree, vec![t.onto], author, &message)?)
        }
    };
    Ok(Some(Landing { commit: tip, method, made: with.made() }))
}
