//! Gives whoever starts on a ticket what its repository tells them (TKT-15): the guidance files
//! of the default branch, as they are there now.

use code::model::{BranchMoved, Changed, HEADS, Ref, Repo, RepoState};
use kernel::{Event, EventType, Fault, Tx};
use objects::diff::{self, Change};
use objects::object::Mode;
use objects::{Oid, Source};
use std::collections::BTreeSet;
use tickets::context::Guidance;
use tickets::outside::{guidance_changed, guidance_removed};

/// Files with these names, in any folder, are written for whoever works there.
const NAMES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
/// The most that is kept of one, in bytes.
const LARGEST: usize = 256 << 10;

/// The default branch moved, or another branch became the default.
pub fn on_code(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let moved = e.kind == BranchMoved::KIND;
    if !moved && e.kind != Changed::KIND {
        return Ok(());
    }
    let Some(repo) = e.data["repo"].as_str() else { return Ok(()) };
    tx.as_system("what is kept follows the code, whoever changed it", |tx| {
        let Some(repo) = tx.get::<Repo>(&repo.to_owned())?.filter(|r| r.state == RepoState::Active) else {
            return Ok(());
        };
        if moved && e.data["branch"].as_str() != Some(repo.default_branch.as_str()) {
            return Ok(());
        }
        let Some(at) = tx.get::<Ref>(&(repo.id.clone(), format!("{HEADS}{}", repo.default_branch)))? else {
            return Ok(());
        };
        let from = e.data["from"].as_str().and_then(|c| c.parse::<Oid>().ok()).filter(|_| moved);
        follow(tx, &repo, from, &at)
    })
}

/// Without a commit to start from, every file is looked at, and what is not there is forgotten.
fn follow(tx: &mut Tx, repo: &Repo, from: Option<Oid>, at: &Ref) -> Result<(), Fault> {
    let damaged = code::packs::fault;
    let code = repo.reader(tx)?;
    let tree = |c: Oid| code.commit(c).map(|c| c.tree).map_err(damaged);
    let old = from.map(tree).transpose()?;
    let changes = diff::trees(&code, old, Some(tree(at.target())?)).map_err(damaged)?;
    let changes: Vec<Change> = changes.into_iter().filter(|c| is_guidance(&c.path)).collect();

    let kept = tx.list::<Guidance>(&(&repo.scope().0,), None, usize::MAX)?.items;
    let trusted = tx.is_trusted(&repo.scope(), at.origin())?;
    let touched: BTreeSet<&str> = changes.iter().map(|c| c.path.as_str()).collect();
    for mut g in kept {
        if touched.contains(g.path.as_str()) {
            continue;
        }
        if from.is_none() {
            guidance_removed(tx, &repo.id, &g.path)?;
        } else if trusted && g.origin != *at.origin() {
            // Who accepts a version of the code accepts all that is in it.
            g.origin = at.origin().clone();
            guidance_changed(tx, &g)?;
        }
    }
    for c in changes {
        // A link leads to a file that is found by itself, or out of the repository.
        let file = c.after.filter(|(mode, _)| matches!(mode, Mode::File | Mode::Executable));
        let Some((_, id)) = file else {
            guidance_removed(tx, &repo.id, &c.path)?;
            continue;
        };
        let bytes = code.blob(id).map_err(damaged)?;
        let text = String::from_utf8_lossy(&bytes[..bytes.len().min(LARGEST)]).into_owned();
        let place = repo.scope();
        guidance_changed(tx, &Guidance { place, path: c.path, text, origin: at.origin().clone() })?;
    }
    Ok(())
}
fn is_guidance(path: &str) -> bool {
    NAMES.contains(&path.rsplit('/').next().unwrap_or(path))
}
