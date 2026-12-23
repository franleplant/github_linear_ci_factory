use super::browse::resolve;
use super::{find, to_change};
use crate::brought;
use crate::model::*;
use crate::releases::{self, Release};
use kernel::*;
use objects::{Oid, names};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReleasesIn {
    pub repo: String,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReleasesOut {
    /// Drafts come first, for those who can write. Then the newest.
    pub items: Vec<Release>,
}
operation!(Releases: ReleasesIn => ReleasesOut, "code.releases", "Releases", "The versions of a repository that were released, with notes, files, and the pull requests in each.");
impl Query for Releases {
    fn run(v: &View, i: ReleasesIn) -> Result<ReleasesOut, Fault> {
        let all = releases::all(v, &find(v, &i.repo)?)?;
        Ok(ReleasesOut { items: all.into_iter().map(|r| shown(v, r)).collect::<Result<_, _>>()? })
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct WhichRelease {
    pub repo: String,
    /// Its tag, or its identifier.
    pub release: String,
}
/// Without the tickets that the reader may not know about.
fn shown(v: &View, mut r: Release) -> Result<Release, Fault> {
    r.pulls = r.pulls.into_iter().map(|p| brought::seen(v, p)).collect::<Result<_, _>>()?;
    Ok(r)
}
fn one(v: &View, repo: &Repo, which: &str) -> Result<Release, Fault> {
    let found = releases::all(v, repo)?.into_iter().find(|r| r.id == which || r.tag == which);
    found.ok_or_else(|| Fault::not_found("such release"))
}
operation!(GetRelease: WhichRelease => Release, "code.get_release", "One release", "A release with its notes, files, and the pull requests in it. Each pull request has the evidence for its change.");
impl Query for GetRelease {
    fn run(v: &View, i: WhichRelease) -> Result<Release, Fault> {
        shown(v, one(v, &find(v, &i.repo)?, &i.release)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct DraftIn {
    pub repo: String,
    /// The tag it will have. It need not exist yet.
    pub tag: String,
    /// The branch or commit to release, if the tag does not exist.
    #[serde(default)]
    pub at: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Drafted {
    pub commit: Oid,
    /// The tag of the release before it. Absent for the first one.
    pub since: Option<String>,
    /// Markdown, from the titles of what was merged since.
    pub notes: String,
}
operation!(DraftNotes: DraftIn => Drafted, "code.draft_notes", "Draft release notes", "Writes a first version of the notes for a release, from the pull requests and tickets merged since the one before. Saves nothing.");
impl Query for DraftNotes {
    fn run(v: &View, i: DraftIn) -> Result<Drafted, Fault> {
        let repo = find(v, &i.repo)?;
        let s = repo.reader(v)?;
        let commit = match releases::tagged(v, &repo, &s, &i.tag)? {
            Some(c) => c,
            None => resolve(v, &repo, &s, i.at.as_deref())?,
        };
        let last = releases::before(v, &repo, &s, commit, &i.tag)?;
        let c = releases::contents(v, &repo, &s, commit, last.as_ref().and_then(|l| l.commit))?;
        Ok(Drafted { commit, since: last.map(|l| l.tag), notes: releases::notes(&c) })
    }
}

/// What a release says.
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReleaseText {
    pub tag: String,
    #[serde(default)]
    pub title: String,
    /// Markdown.
    #[serde(default)]
    pub notes: String,
    /// Try it before others rely on it.
    #[serde(default)]
    pub early: bool,
    /// Files to download: identifiers of uploads of yours, or of files it has already.
    #[serde(default)]
    pub files: Vec<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct CreateReleaseIn {
    pub repo: String,
    #[serde(flatten)]
    pub text: ReleaseText,
    /// The branch or commit to release, if the tag does not exist yet. The tag is then made, and signed.
    #[serde(default)]
    pub at: Option<String>,
    /// Only save it, for those who can write. Publish it later with `code.edit_release`.
    #[serde(default)]
    pub draft: bool,
}
fn write(tx: &mut Tx, repo: &Repo, r: &mut Release, t: ReleaseText) -> Result<(), Fault> {
    if !names::is_ref_name(&t.tag) || t.tag.len() > 200 {
        return Err(Fault::invalid("Give the release a tag, such as v1.2, without spaces."));
    }
    if t.title.len() > 300 || t.notes.len() > 200_000 || t.files.len() > 200 {
        return Err(Fault::invalid(
            "A release has a title of at most 300 characters, notes of at most 200,000, and at most 200 files.",
        ));
    }
    let same = tx.by::<Release>("tag", &(&repo.id, &t.tag), None, 10)?.items;
    if same.iter().any(|o| o.id != r.id) {
        return Err(Fault::conflict(format!("There is a release or draft for {} already. Edit that one.", t.tag)));
    }
    let mut files = Vec::new();
    for id in &t.files {
        files.push(match r.files.iter().find(|f| f.id == *id) {
            Some(f) => f.clone(),
            None => ::files::place(tx, id, &repo.scope())?,
        });
    }
    let mut called: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
    called.sort_unstable();
    if let Some(w) = called.windows(2).find(|w| w[0] == w[1]) {
        return Err(Fault::invalid(format!("Two files are called {}. Rename one.", w[0])));
    }
    for gone in r.files.iter().filter(|f| !t.files.contains(&f.id)) {
        ::files::remove(tx, &gone.id)?;
    }
    let title = if t.title.trim().is_empty() { t.tag.clone() } else { t.title.trim().to_owned() };
    r.origin = tx.origin(&repo.scope(), &[&title, &t.notes], Some(&r.origin))?;
    (r.tag, r.title, r.notes, r.early, r.files) = (t.tag, title, t.notes, t.early, files);
    Ok(())
}
operation!(CreateRelease: CreateReleaseIn => Release, "code.create_release", "New release", "Releases a version of the repository, with a tag, notes and files to download. Makes the tag if there is none. Everyone who can read the repository sees it, unless it is a draft.");
impl Command for CreateRelease {
    fn run(tx: &mut Tx, i: CreateReleaseIn) -> Result<Release, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let s = repo.reader(tx)?;
        let mut r = Release {
            id: tx.new_id(),
            repo: repo.id.clone(),
            tag: String::new(),
            title: String::new(),
            notes: String::new(),
            files: vec![],
            early: false,
            commit: None,
            since: None,
            pulls: vec![],
            made_by: tx.actor().member.clone(),
            made_at: tx.now(),
            published_at: None,
            origin: tx.origin(&repo.scope(), &[], None)?,
        };
        write(tx, &repo, &mut r, i.text)?;
        let at = i.at.map(|a| resolve(tx, &repo, &s, Some(&a))).transpose()?;
        if i.draft {
            r.commit = releases::tagged(tx, &repo, &s, &r.tag)?.or(at);
            releases::save(tx, &r)?;
            return Ok(r);
        }
        let r = releases::publish(tx, &repo, r, at)?;
        shown(tx, r)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct EditReleaseIn {
    pub repo: String,
    /// Its tag, or its identifier.
    pub release: String,
    #[serde(flatten)]
    pub text: ReleaseText,
    /// Make a draft visible to everyone who can read the repository.
    #[serde(default)]
    pub publish: bool,
}
operation!(EditRelease: EditReleaseIn => Release, "code.edit_release", "Edit release", "Changes the title, notes and files of a release, or publishes a draft. The tag of a published release stays as it is.");
impl Command for EditRelease {
    fn run(tx: &mut Tx, i: EditReleaseIn) -> Result<Release, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let mut r = one(tx, &repo, &i.release)?;
        let published = r.published_at.is_some();
        if published && r.tag != i.text.tag {
            return Err(Fault::conflict(
                "People may rely on the tag of a published release, so it stays. Make a new release.",
            ));
        }
        write(tx, &repo, &mut r, i.text)?;
        if i.publish && !published {
            let s = repo.reader(tx)?;
            let at = if releases::tagged(tx, &repo, &s, &r.tag)?.is_some() { None } else { r.commit };
            let r = releases::publish(tx, &repo, r, at)?;
            return shown(tx, r);
        }
        releases::save(tx, &r)?;
        shown(tx, r)
    }
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct ReleaseDeleted {}
operation!(DeleteRelease: WhichRelease => ReleaseDeleted, "code.delete_release", "Delete release", "Deletes a release with its notes and files. The tag and the commits stay.", DESTRUCTIVE);
impl Command for DeleteRelease {
    fn run(tx: &mut Tx, i: WhichRelease) -> Result<ReleaseDeleted, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        let r = one(tx, &repo, &i.release)?;
        for f in &r.files {
            ::files::remove(tx, &f.id)?;
        }
        tx.remove(&r)?;
        let e = ReleaseGone { repo: repo.id.clone(), release: r.id.clone() };
        tx.emit(&repo.scope(), &releases::subject(&r), &e)?;
        Ok(ReleaseDeleted {})
    }
}
