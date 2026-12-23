//! What a repository's own files say about its code: who owns it, what is critical, and changes to
//! such files that need accepting.

use super::browse::resolve;
use super::{find, to_change};
use crate::accept::{self, Accepted};
use crate::critical::{self, Critical, CriticalCode};
use crate::owners::{self, Owners, Problem};
use crate::packs::fault;
use kernel::*;
use objects::{Kind, Mode, Oid, Source, diff, paths, walk};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct At {
    pub repo: String,
    /// A branch, a tag or a commit. The default branch if left out.
    #[serde(default)]
    pub at: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct OwnersView {
    #[serde(flatten)]
    pub owners: Owners,
    /// How many files have no owner.
    pub unowned: usize,
}
/// Files of a version, by path.
fn files(s: &impl Source, tree: Oid) -> Result<Vec<String>, Fault> {
    Ok(diff::trees(s, None, Some(tree)).map_err(fault)?.into_iter().map(|c| c.path).collect())
}
fn unused<'a>(patterns: impl Iterator<Item = (u32, &'a str)>, files: &[String]) -> Vec<Problem> {
    let idle = patterns.filter(|(_, p)| !files.iter().any(|f| paths::covers(p, f)));
    idle.map(|(line, p)| Problem { line, text: format!("Nothing here is covered by {p}.") }).collect()
}
operation!(GetOwners: At => OwnersView, "code.owners", "Code owners", "Who owns which files, as said by .forge/owners or CODEOWNERS on a branch. The last line that covers a file decides. Owners are asked to review changes to it.");
impl Query for GetOwners {
    fn run(v: &View, i: At) -> Result<OwnersView, Fault> {
        let repo = find(v, &i.repo)?;
        let s = repo.reader(v)?;
        let commit = resolve(v, &repo, &s, i.at.as_deref())?;
        let tree = s.commit(commit).map_err(fault)?.tree;
        let mut owners = owners::read(v, &s, tree)?;
        let files = files(&s, tree)?;
        let unowned = files.iter().filter(|f| owners.of(f).is_empty()).count();
        let idle = unused(owners.lines.iter().map(|l| (l.line, l.pattern.as_str())), &files);
        owners.problems.extend(idle);
        owners.problems.sort_by_key(|p| p.line);
        Ok(OwnersView { owners, unowned })
    }
}

operation!(GetCritical: At => Critical, "code.critical", "Critical code", "What the repository marks as critical in .forge/critical, each with the reason: files, definitions by name, or lines. Changes to it can need more approvals and stronger evidence.");
impl Query for GetCritical {
    fn run(v: &View, i: At) -> Result<Critical, Fault> {
        let repo = find(v, &i.repo)?;
        let s = repo.reader(v)?;
        let commit = resolve(v, &repo, &s, i.at.as_deref())?;
        let mut c = critical::read(&s, commit)?;
        let all = files(&s, s.commit(commit).map_err(fault)?.tree)?;
        let mut idle = unused(c.marks.iter().map(|m| (m.line, m.pattern.as_str())), &all);
        // A name or lines that are gone protect nothing, and nobody would notice.
        for m in c.marks.iter().filter(|m| m.part != critical::MarkedPart::All) {
            let one = Critical { marks: vec![m.clone()], problems: vec![] };
            let mut covered = all.iter().filter(|f| paths::covers(&m.pattern, f)).peekable();
            if covered.peek().is_none() {
                continue;
            }
            let mut found = false;
            for f in covered {
                found = found || !places(&s, commit, &one, f)?.is_empty();
            }
            if !found {
                let text = "What this marks is not there any more. Look where it went, and mark it there.".into();
                idle.push(Problem { line: m.line, text });
            }
        }
        c.problems.extend(idle);
        c.problems.sort_by_key(|p| p.line);
        Ok(c)
    }
}
fn places(s: &impl Source, commit: Oid, c: &Critical, path: &str) -> Result<Vec<CriticalCode>, Fault> {
    let tree = s.commit(commit).map_err(fault)?.tree;
    match walk::at_path(s, tree, path).map_err(fault)? {
        Some(e) if matches!(e.mode, Mode::File | Mode::Executable) => c.places(s, path, &s.blob(e.id).map_err(fault)?),
        _ => Ok(vec![]),
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AboutPathIn {
    pub repo: String,
    #[serde(default)]
    pub at: Option<String>,
    pub path: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AboutPath {
    pub owners: Vec<Subject>,
    /// The parts of it that are critical.
    pub critical: Vec<CriticalCode>,
}
operation!(GetAboutPath: AboutPathIn => AboutPath, "code.about_path", "Who owns a file", "Who owns a file, and which parts of it are critical and why, by what the same version of the repository says.");
impl Query for GetAboutPath {
    fn run(v: &View, i: AboutPathIn) -> Result<AboutPath, Fault> {
        let repo = find(v, &i.repo)?;
        let s = repo.reader(v)?;
        let commit = resolve(v, &repo, &s, i.at.as_deref())?;
        let tree = s.commit(commit).map_err(fault)?.tree;
        let path = i.path.trim_matches('/');
        let owners = owners::read(v, &s, tree)?.of(path).to_vec();
        Ok(AboutPath { owners, critical: places(&s, commit, &critical::read(&s, commit)?, path)? })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct AcceptIn {
    pub repo: String,
    pub path: String,
    /// The identifier of the file's contents before, as Git gives it. Absent if there is no file.
    #[serde(default)]
    pub from: Option<Oid>,
    /// And after. Absent if the change deletes the file.
    #[serde(default)]
    pub to: Option<Oid>,
}
operation!(Accept: AcceptIn => Accepted, "code.accept", "Accept change to rules", "Accepts exactly one change to a file that decides what automation may do, such as a workflow that asks for more than it had. A person who manages the repository has to do this. Until then the earlier version stays in force.", NEEDS_PERSON);
impl Command for Accept {
    fn run(tx: &mut Tx, i: AcceptIn) -> Result<Accepted, Fault> {
        let repo = to_change(tx, &i.repo, Level::Read)?;
        let s = repo.reader(tx)?;
        for id in i.from.iter().chain(&i.to) {
            if s.kind(*id)? != Some(Kind::Blob) {
                return Err(Fault::not_found(&format!("file with the contents {}", id.short())));
            }
        }
        if i.from == i.to || i.path.is_empty() {
            return Err(Fault::invalid("Say which file, and what it holds before and after."));
        }
        accept::accept(tx, &repo, i.path.trim_matches('/'), i.from, i.to)
    }
}
