//! What a repository tells whoever works in it, such as its `CLAUDE.md`, as it is on its default
//! branch. Tickets give it to agents.

use code::model::{BranchMoved, Changed, HEADS, Repo, RepoState};
use kernel::{Event, EventType, Fault, Tx};
use objects::diff;
use objects::object::Mode;
use objects::{Oid, Source};
use tickets::context::Guidance;
use tickets::outside::{guidance_changed, guidance_removed};

/// Files with these names count in every folder.
const NAMES: [&str; 2] = ["CLAUDE.md", "AGENTS.md"];
/// Longer ones are cut off here.
const LONGEST: usize = 256 << 10;

pub fn follow(tx: &mut Tx, e: &Event) -> Result<(), Fault> {
    let moved = e.kind == BranchMoved::KIND;
    // Another branch may be the default one now.
    let Some(id) = e.data["repo"].as_str().filter(|_| moved || e.kind == Changed::KIND) else { return Ok(()) };
    tx.as_system("a repository's guidance follows its default branch", |tx| {
        let Some(repo) = tx.get::<Repo>(&id.to_owned())?.filter(|r| r.state == RepoState::Active) else {
            return Ok(());
        };
        if moved && e.data["branch"].as_str() != Some(&repo.default_branch) {
            return Ok(());
        }
        let Some(head) = code::gate::current(tx, &repo, &format!("{HEADS}{}", repo.default_branch))? else {
            return Ok(());
        };
        let s = repo.reader(tx)?;
        let tree = |c: Oid| s.commit(c).map(|c| c.tree).map_err(code::packs::fault);
        let before = e.data["from"].as_str().filter(|_| moved).and_then(|t| t.parse().ok());
        if before.is_none() {
            // What another branch had may be gone.
            let old = tx.list::<Guidance>(&(&repo.scope().0,), None, usize::MAX)?.items;
            old.iter().try_for_each(|g| guidance_removed(tx, &repo.id, &g.path))?;
        }
        let changes = diff::trees(&s, before.map(tree).transpose()?, Some(tree(head.target())?));
        for c in changes.map_err(code::packs::fault)? {
            if !NAMES.contains(&c.path.rsplit('/').next().unwrap_or_default()) {
                continue;
            }
            match c.after {
                Some((Mode::File | Mode::Executable, id)) => {
                    let bytes = s.blob(id).map_err(code::packs::fault)?;
                    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(LONGEST)]).into_owned();
                    let origin = head.origin().clone();
                    guidance_changed(tx, &Guidance { place: repo.scope(), path: c.path, text, origin })?;
                }
                _ => guidance_removed(tx, &repo.id, &c.path)?,
            }
        }
        Ok(())
    })
}
