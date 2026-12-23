//! What does not go together, whose change that comes from, and settling it here (PR-13).

use crate::change;
use crate::model::*;
use crate::ops::{Which, mine};
use crate::stack::Done;
use code::Repo;
use code::gate::{self, Move, Through};
use code::model::HEADS;
use code::packs::{Reader, fault};
use kernel::*;
use objects::merge::{self, Conflict, Part, With};
use objects::{Commit, Mode, Object, Oid, Source, diff, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub fn register(r: Registry) -> Registry {
    r.query::<Conflicts>().command::<Settle>()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ConflictWhy")]
pub enum Reason {
    /// Both changed the same lines, or both added the file.
    Lines,
    /// Both changed it, and it is not text or too large to compare.
    NotText,
    /// The pull request deleted what the target changed or moved.
    DeletedHere,
    /// The target deleted what the pull request changed or moved.
    DeletedThere,
    /// Each moved it somewhere else.
    MovedApart,
    /// A file would be where something else is.
    InTheWay,
    /// Each turned it into something else.
    Kind,
}
impl From<merge::Why> for Reason {
    /// Here, ours is the pull request and theirs is the target.
    fn from(w: merge::Why) -> Self {
        match w {
            merge::Why::Lines => Reason::Lines,
            merge::Why::NotText => Reason::NotText,
            merge::Why::DeletedByUs => Reason::DeletedHere,
            merge::Why::DeletedByThem => Reason::DeletedThere,
            merge::Why::MovedApart => Reason::MovedApart,
            merge::Why::InTheWay => Reason::InTheWay,
            merge::Why::Kind => Reason::Kind,
        }
    }
}

/// Some lines of a file, in order.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ConflictPart")]
pub enum Piece {
    /// Both sides agree on these, or only one changed them.
    Same(String),
    /// Each made something else of them.
    Open { before: String, here: String, there: String },
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct Cause {
    pub pull: u64,
    pub title: String,
    pub by: Author,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PullConflict")]
pub struct Open {
    pub path: String,
    pub why: Reason,
    /// The file piece by piece. Empty if it is not about lines.
    pub parts: Vec<Piece>,
    /// Merged pull requests that changed this file on the target branch since the two parted.
    pub causes: Vec<Cause>,
    /// It can be settled here. Otherwise it needs Git, or an agent.
    pub simple: bool,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ConflictsOut {
    /// The last commit of each side that this is about. Give both back when settling it.
    pub head: Oid,
    pub onto: Option<Oid>,
    pub conflicts: Vec<Open>,
}
operation!(Conflicts: Which => ConflictsOut, "pulls.conflicts", "Conflicts", "What a pull request and its target branch both changed in ways that do not go together, and which merged pull requests that comes from.");
impl Query for Conflicts {
    fn run(v: &View, i: Which) -> Result<ConflictsOut, Fault> {
        let p = get(v, i.pull)?;
        let repo = change::repo(v, &p.repo)?;
        let onto = if p.state.is_finished() { None } else { change::tip(v, &repo, &p.into)? };
        let Some(onto) = onto else { return Ok(ConflictsOut { head: p.head, onto: None, conflicts: vec![] }) };
        let s = repo.reader(v)?;
        let found = merge::commits(&s, p.head, onto).map_err(fault)?.conflicts;
        let causes = if found.is_empty() { BTreeMap::new() } else { causes(v, &repo, &s, &p, onto, &found)? };
        let conflicts = found.into_iter().map(|c| Open {
            causes: causes.get(&c.path).cloned().unwrap_or_default(),
            why: c.why.into(),
            simple: is_simple(&c),
            parts: if c.why == merge::Why::Lines { c.parts.iter().map(piece).collect() } else { vec![] },
            path: c.path,
        });
        Ok(ConflictsOut { head: p.head, onto: Some(onto), conflicts: conflicts.collect() })
    }
}
fn piece(p: &Part) -> Piece {
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    match p {
        Part::Settled(b) => Piece::Same(text(b)),
        Part::Open { base, ours, theirs } => Piece::Open { before: text(base), here: text(ours), there: text(theirs) },
    }
}
/// Text can be edited here. So can the question whether a deleted file stays deleted.
fn is_simple(c: &Conflict) -> bool {
    let is_text = |p: &Part| match p {
        Part::Settled(b) => std::str::from_utf8(b).is_ok(),
        Part::Open { base, ours, theirs } => [base, ours, theirs].iter().all(|b| std::str::from_utf8(b).is_ok()),
    };
    match c.why {
        merge::Why::Lines => c.parts.iter().all(is_text),
        merge::Why::DeletedByUs | merge::Why::DeletedByThem | merge::Why::NotText => true,
        _ => false,
    }
}

/// Which merged pull requests touched the files, looking back from the target to where the two
/// parted.
fn causes(
    v: &View,
    repo: &Repo,
    s: &Reader,
    p: &Pull,
    onto: Oid,
    found: &[Conflict],
) -> Result<BTreeMap<String, Vec<Cause>>, Fault> {
    /// A branch that is further behind than this has bigger problems than a name.
    const BACK: usize = 500;
    let wanted: BTreeSet<&str> = found.iter().map(|c| c.path.as_str()).collect();
    let mut out: BTreeMap<String, Vec<Cause>> = BTreeMap::new();
    for (id, _) in walk::log(s, &[onto], &[p.head], 0, BACK).map_err(fault)? {
        for l in v.by::<Pull>("landed", &(&repo.id, id.to_string()), None, 10)?.items {
            let Some(landed) = &l.landed else { continue };
            let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(fault);
            let changes = diff::trees(s, Some(tree(landed.before)?), Some(tree(landed.commit)?)).map_err(fault)?;
            for c in changes.iter().filter(|c| wanted.contains(c.path.as_str())) {
                let cause = Cause { pull: l.id, title: l.title.clone(), by: l.author.clone() };
                out.entry(c.path.clone()).or_default().push(cause);
            }
        }
    }
    Ok(out)
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// What the file has in it now.
    Text(String),
    /// The pull request's version, or no file if it deleted it.
    Here,
    /// The target branch's version, or no file if it deleted it.
    There,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettledFile {
    pub path: String,
    pub choice: Choice,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SettleIn {
    pub pull: u64,
    /// Both as `pulls.conflicts` gave them. Refused if either side moved since.
    pub head: Oid,
    pub onto: Oid,
    /// An answer for every conflict.
    pub files: Vec<SettledFile>,
}
operation!(Settle: SettleIn => Done, "pulls.settle_conflicts", "Settle conflicts", "Decides what each file in conflict should have in it, and commits that to the pull request's branch, joined with the target branch.");
impl Command for Settle {
    fn run(tx: &mut Tx, i: SettleIn) -> Result<Done, Fault> {
        let p = mine(tx, i.pull)?;
        if p.state.is_finished() {
            return Err(Fault::conflict("This pull request is finished, so there is nothing left to settle."));
        }
        let from = change::repo(tx, &p.from.repo)?;
        tx.require(&from.scope(), Level::Write)?;
        let into = change::repo(tx, &p.repo)?;
        if p.head != i.head || change::tip(tx, &into, &p.into)? != Some(i.onto) {
            return Err(Fault::conflict("One of the two branches has moved. Look at the conflicts again."));
        }
        let s = into.reader(tx)?;
        let m = merge::commits(&s, p.head, i.onto).map_err(fault)?;
        if m.conflicts.is_empty() {
            return Err(Fault::conflict("There are no conflicts. Bring it up to date instead."));
        }
        let mut answers: BTreeMap<String, Choice> = i.files.into_iter().map(|f| (f.path, f.choice)).collect();
        let with = With::over(&s);
        for o in m.made {
            with.make(o);
        }
        let mut edits = Vec::new();
        for c in m.conflicts {
            if !is_simple(&c) {
                return Err(Fault::conflict(format!("{} cannot be settled here. Use Git, or ask an agent.", c.path)));
            }
            let Some(answer) = answers.remove(&c.path) else {
                return Err(Fault::invalid(format!("Say what {} should have in it.", c.path)));
            };
            let take = |side: Option<merge::What>| -> Result<_, Fault> {
                side.map(|(mode, id)| Ok((mode, with.need(id).map_err(fault)?.data))).transpose()
            };
            let mode = || c.ours.or(c.theirs).map_or(Mode::File, |s| s.0);
            edits.push(match answer {
                Choice::Text(t) if t.lines().any(|l| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> ")) => {
                    return Err(Fault::invalid(format!("{} still has conflict markers in it.", c.path)));
                }
                Choice::Text(t) => (c.path, Some((mode(), t.into_bytes()))),
                Choice::Here => {
                    let side = take(c.ours)?;
                    (c.path, side)
                }
                Choice::There => {
                    let side = take(c.theirs)?;
                    (c.path, side)
                }
            });
        }
        if let Some(other) = answers.into_keys().next() {
            return Err(Fault::invalid(format!("There is no conflict in {other}.")));
        }
        let tree = merge::edited(&with, m.tree, edits).map_err(fault)?;
        let tree = tree.ok_or_else(|| Fault::conflict("A file would be where a folder is. Use Git for this one."))?;
        let me = change::person(tx, &tx.actor().member)?;
        let head = with.make(Object::from_commit(&Commit {
            tree,
            parents: vec![p.head, i.onto],
            author: me.clone(),
            committer: me,
            signature: None,
            message: format!("Settle conflicts with {}\n", p.into),
        }));
        let mut made = with.made();
        if from.id != into.id {
            // A fork may not have the target's latest commits.
            made.extend(change::bring(&s, &from.reader(tx)?, i.onto)?);
        }
        change::store(tx, &from, &made)?;
        let to = Move { name: format!("{HEADS}{}", p.from.branch), from: Some(p.head), to: Some(head) };
        gate::move_ref(tx, &from, &to, &Through::Push)?;
        Ok(Done { head })
    }
}
