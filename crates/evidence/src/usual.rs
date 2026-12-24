//! How complex the functions of a repository usually are, so that a changed one is called complex only
//! next to the others (EV-12).

use crate::critical;
use crate::intake::{damaged, links};
use crate::source;
use kernel::{Fault, Record, Scope, Tx, View};
use objects::{Oid, Source, diff};
use serde::{Deserialize, Serialize};

pub const MEASURE: &str = "evidence.measure_code";
const DAY: u64 = 86_400_000;
/// How many files are read. More would say almost the same and take longer.
const FILES: usize = 2000;
/// Files larger than this are data, or written by a program.
const LARGEST: u64 = 1 << 20;

/// The most complex tenth of the functions on a main branch.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Usual {
    pub repo: String,
    pub tree: Oid,
    /// At most a tenth of its functions have this many branches, or more.
    pub tenth: u32,
    pub functions: u64,
    pub at: u64,
    /// It is going to be measured again.
    pub due: bool,
}
impl Record for Usual {
    const TABLE: &'static str = "usual_code";
    type Key = (String,);
    fn key(&self) -> Self::Key {
        (self.repo.clone(),)
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// From how many branches on a function is in the most complex tenth. Nothing until a main branch
/// with functions was measured.
pub fn tenth(v: &View, repo: &str) -> Result<Option<u32>, Fault> {
    Ok(v.get::<Usual>(&(repo.to_owned(),))?.filter(|u| u.functions > 0).map(|u| u.tenth))
}

/// The main branch moved. It is measured right after for the first time, and then once a day at most,
/// since one change hardly alters what is usual.
pub fn main_moved(tx: &mut Tx, repo: &str) -> Result<(), Fault> {
    let due = match tx.get::<Usual>(&(repo.to_owned(),))? {
        Some(u) if u.due => return Ok(()),
        Some(u) => {
            let due = tx.now().max(u.at + DAY);
            tx.put(&Usual { due: true, ..u })?;
            due
        }
        None => tx.now(),
    };
    tx.at(MEASURE, &Scope::repo(repo), serde_json::json!({ "repo": repo }), due).map(drop)
}

pub fn measure(tx: &mut Tx, payload: &serde_json::Value) -> Result<(), Fault> {
    let repo = payload["repo"].as_str().unwrap_or_default().to_owned();
    // It can be gone by now.
    let head = match (links(tx)?.repository)(tx, &repo) {
        Ok(r) => r.head,
        Err(Fault::Refused(_)) => None,
        Err(e) => return Err(e),
    };
    let Some(head) = head else { return Ok(()) };
    let code = (links(tx)?.code)(tx, &repo)?;
    let tree = code.commit(head).map_err(damaged)?.tree;
    let old = tx.get::<Usual>(&(repo.clone(),))?;
    let (tenth, functions) = match &old {
        Some(u) if u.tree == tree => (u.tenth, u.functions),
        _ => look(&&*code, tree).map_err(damaged)?,
    };
    tx.put(&Usual { repo, tree, tenth, functions, at: tx.now(), due: false })
}
fn look(s: &impl Source, tree: Oid) -> objects::Result<(u32, u64)> {
    let mut files: Vec<(Oid, String)> = diff::trees(s, None, Some(tree))?
        .into_iter()
        .filter(|c| source::language(&c.path).is_some() && !source::is_test_file(&c.path))
        .filter_map(|c| Some((c.after?.1, c.path)))
        .collect();
    // The names of contents are as good as random, and stay the same from one time to the next.
    files.sort();
    let mut ways = Vec::new();
    for (id, path) in files.into_iter().take(FILES) {
        if s.header(id)?.is_none_or(|h| h.1 > LARGEST) {
            continue;
        }
        let bytes = s.blob(id)?;
        let text = String::from_utf8_lossy(&bytes);
        if let Some(l) = source::language(&path).filter(|_| !source::is_generated(&path, &text)) {
            ways.extend(critical::ways(l, &text));
        }
    }
    Ok((most_complex(&mut ways), ways.len() as u64))
}
/// The smallest number that at most a tenth of these reach.
pub fn most_complex(ways: &mut [u32]) -> u32 {
    ways.sort_unstable_by(|a, b| b.cmp(a));
    // The first one that no longer belongs to the tenth. All that are above it do.
    ways.get(ways.len() / 10).map_or(0, |n| n + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn at_most_a_tenth_is_called_complex() {
        for n in 1..60_u32 {
            for spread in [1, 2, 7, 100] {
                let mut all: Vec<u32> = (0..n).map(|i| i * 31 % spread).collect();
                let from = most_complex(&mut all);
                let above = |t: u32| all.iter().filter(|w| **w >= t).count();
                assert!(above(from) <= n as usize / 10, "{n} {spread} {from}");
                // One less would take in too many.
                assert!(from == 0 || above(from - 1) > n as usize / 10, "{n} {spread} {from}");
            }
        }
    }
}
