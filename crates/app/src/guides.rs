//! Reads the files in which a repository says how to work there, for agents (FAC-5).

use crate::checks::Trust;
use agents::hands::{Guide, Guides, NAMES};
use code::model::{HEADS, Ref, Repo};
use kernel::{Fault, View};
use objects::object::{Kind, Mode};
use objects::{Oid, Source, walk};
use workflows::in_code::Code;

/// The most of one file that is read.
const LARGEST: usize = 40_000;

pub struct InCode;
impl Guides for InCode {
    fn read(&self, v: &View, repo: &str, commit: Option<&str>) -> Result<Vec<(Guide, String)>, Fault> {
        let Some(r) = v.get::<Repo>(&repo.to_owned())? else { return Ok(Vec::new()) };
        // What an outsider wrote does not instruct an agent (FAC-14).
        let given = match commit {
            Some(c) if Trust.is_trusted(v, repo, c)? => c.parse::<Oid>().ok(),
            _ => None,
        };
        let default = || {
            let name = format!("{HEADS}{}", r.default_branch);
            Ok::<_, Fault>(v.get::<Ref>(&(repo.to_owned(), name))?.map(|f| f.target()))
        };
        let Some(id) = given.map_or_else(default, |g| Ok(Some(g)))? else { return Ok(Vec::new()) };
        let code = r.reader(v)?;
        if code.kind(id)? != Some(Kind::Commit) {
            return Ok(Vec::new());
        }
        let tree = code.commit(id).map_err(code::packs::fault)?.tree;
        let mut found: Vec<(Guide, String)> = Vec::new();
        for path in NAMES {
            let Some(e) = walk::at_path(&code, tree, path).map_err(code::packs::fault)? else { continue };
            if !matches!(e.mode, Mode::File | Mode::Executable) {
                continue;
            }
            let bytes = code.blob(e.id).map_err(code::packs::fault)?;
            let text = String::from_utf8_lossy(&bytes[..bytes.len().min(LARGEST)]).into_owned();
            // Some repositories keep the same text under two names.
            if found.iter().any(|(_, t)| *t == text) {
                continue;
            }
            let guide = Guide { repo: repo.into(), path: path.into(), commit: id.to_string() };
            found.push((guide, text));
        }
        Ok(found)
    }
}
