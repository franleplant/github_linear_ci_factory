//! Which repositories build on which, from the packages their main branches name (EV-18).

use crate::impact::{Affects, Effect, dependencies, is_manifest};
use crate::intake::{damaged, links};
use crate::links::{Affected, Change};
use kernel::record::index;
use kernel::*;
use objects::Oid;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// What one manifest on a main branch says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub repo: String,
    pub path: String,
    /// The package it describes.
    pub provides: Option<String>,
    pub uses: Vec<String>,
}
impl Record for Manifest {
    const TABLE: &'static str = "manifest";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
    fn indexes(&self) -> Vec<(&'static str, Vec<u8>)> {
        self.uses.iter().map(|u| index("uses", (u,))).collect()
    }
}

/// The name a manifest gives its own package.
fn provides(path: &str, text: &str) -> Option<String> {
    match path.rsplit('/').next()? {
        "package.json" => serde_json::from_str::<serde_json::Value>(text).ok()?["name"].as_str().map(str::to_owned),
        "go.mod" => text.lines().find_map(|l| l.strip_prefix("module ")).map(|m| m.trim().to_owned()),
        "Cargo.toml" | "pyproject.toml" => {
            let mut inside = false;
            text.lines().map(str::trim).find_map(|l| {
                if l.starts_with('[') {
                    inside = matches!(l, "[package]" | "[project]");
                }
                let (k, v) = l.split_once('=')?;
                (inside && k.trim() == "name").then(|| v.trim().trim_matches(['"', '\'']).to_owned())
            })
        }
        _ => None,
    }
}

/// The main branch moved. Reads the manifests that changed.
pub fn main_moved(tx: &mut Tx, repo: &str, from: Option<Oid>, to: Oid) -> Result<(), Fault> {
    let code = (links(tx)?.code)(tx, repo)?;
    let tree = |c: Oid| code.commit(c).map(|c| c.tree);
    let before = from.map(tree).transpose().map_err(damaged)?;
    let after = tree(to).map_err(damaged)?;
    for c in objects::diff::trees(&&*code, before, Some(after)).map_err(damaged)? {
        let path = c.path;
        if !is_manifest(&path) {
            continue;
        }
        let key = (repo.to_owned(), path.clone());
        let Some((_, id)) = c.after else {
            if let Some(old) = tx.get::<Manifest>(&key)? {
                tx.remove(&old)?;
            }
            continue;
        };
        if code.header(id).map_err(damaged)?.is_none_or(|h| h.1 > 1 << 20) {
            continue;
        }
        let text = String::from_utf8_lossy(&code.blob(id).map_err(damaged)?).into_owned();
        let uses = dependencies(&path, &text).into_keys().collect();
        tx.put(&Manifest { repo: repo.into(), provides: provides(&path, &text), path, uses })?;
    }
    Ok(())
}

/// Repositories that use a package from this one, if the change touches what they can see of it.
/// Only those the reader has access to.
pub fn affected(v: &View, c: &Change, effects: &[Effect]) -> Result<Vec<Affected>, Fault> {
    if !effects.iter().any(|e| e.affects == Affects::PublicInterface || e.affects == Affects::StoredData) {
        return Ok(vec![]);
    }
    let mut out = BTreeSet::new();
    for m in v.list::<Manifest>(&(&c.repo,), None, usize::MAX)?.items {
        let Some(package) = &m.provides else { continue };
        for user in v.by::<Manifest>("uses", &(package,), None, 1000)?.items {
            if user.repo != c.repo {
                let name = (links(v)?.repository)(v, &user.repo)?.name;
                let why = format!("Uses {package}, in {}", user.path);
                out.insert(Affected { place: format!("repo:{}", user.repo), name, why });
            }
        }
    }
    Ok(out.into_iter().collect())
}
