//! Backing up and restoring an installation (ADM-10).
//!
//! A backup is a directory. `files` has every file under its hash, shared by all the backups made
//! into that directory, so that a later one only adds what is new. Each backup is a folder named
//! after when it was made, with the database as it was at one moment and `backup.json`, which is
//! written last: without it, the backup was not finished.

use files::store::{Copied, Files};
use kernel::Fault;
use kernel::store::StoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use store_pg::PgStore;
use store_pg::save::{End, FILES};

const ABOUT: &str = "backup.json";

#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct About {
    pub release: String,
    /// Milliseconds since 1970.
    pub made_at: u64,
    pub organizations: Vec<Organization>,
    /// The SHA-256 of each file with a part of the database.
    pub parts: BTreeMap<String, String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Organization {
    pub name: String,
    /// How far its history goes, and the seal of the last entry, which covers all before it.
    pub position: u64,
    pub seal: String,
}
impl From<End> for Organization {
    fn from(e: End) -> Self {
        Organization { name: e.realm, position: e.seq, seal: e.hash }
    }
}

fn said(e: Fault) -> String {
    match e {
        Fault::Store(StoreError::Unavailable(m) | StoreError::Unknown(m)) | Fault::Broken(m) => m,
        Fault::Refused(r) => r.message,
    }
}
fn db(e: StoreError) -> String {
    said(Fault::Store(e))
}

fn hash_of(path: &Path) -> io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut all = Sha256::new();
    io::copy(&mut fs::File::open(path)?, &mut all)?;
    Ok(all.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// A name that sorts by time, such as `2026-12-23T094100Z`.
fn name(ms: u64) -> String {
    let at = jiff::Timestamp::from_millisecond(i64::try_from(ms).unwrap_or(0)).unwrap_or_default();
    at.strftime("%Y-%m-%dT%H%M%SZ").to_string()
}

/// Makes a backup in `into` while servers go on working. Gives its folder.
pub fn make(store: &PgStore, files: &Files, into: &Path, now: u64) -> Result<(PathBuf, About, Copied), String> {
    let disk = |e: io::Error| format!("Cannot write to {}: {e}", into.display());
    let kept = Files::directory(&into.join("files")).map_err(disk)?;
    // Most files are copied before the database, so that one that is no longer needed soon after is
    // still there. The database refers only to files that were kept before, so what came meanwhile
    // is copied after it.
    let before = files.copy_to(&kept).map_err(said)?;
    let folder = into.join(name(now));
    fs::create_dir(&folder).map_err(disk)?;
    let ends = store.save(&folder).map_err(db)?;
    let after = files.copy_to(&kept).map_err(said)?;
    let mut parts = BTreeMap::new();
    for f in FILES {
        parts.insert(f.to_owned(), hash_of(&folder.join(f)).map_err(disk)?);
    }
    let organizations = ends.into_iter().map(Into::into).collect();
    let about = About { release: env!("CARGO_PKG_VERSION").into(), made_at: now, organizations, parts };
    let text = serde_json::to_string_pretty(&about).map_err(|e| e.to_string())?;
    let new = folder.join("backup.json.new");
    fs::write(&new, text).map_err(disk)?;
    fs::File::open(&new).and_then(|f| f.sync_all()).map_err(disk)?;
    fs::rename(&new, folder.join(ABOUT)).map_err(disk)?;
    fs::File::open(&folder).and_then(|f| f.sync_all()).map_err(disk)?;
    let copied = Copied { new: before.new + after.new, bytes: before.bytes + after.bytes, kept: before.kept };
    Ok((folder, about, copied))
}

/// The finished backups in a directory, oldest first.
pub fn all(within: &Path) -> Result<Vec<PathBuf>, String> {
    let found = fs::read_dir(within).map_err(|e| format!("Cannot read {}: {e}", within.display()))?;
    let mut all: Vec<PathBuf> = found.flatten().map(|f| f.path()).filter(|p| p.join(ABOUT).exists()).collect();
    all.sort();
    Ok(all)
}

/// Removes all but the newest `keep` backups. The files they share stay.
pub fn thin_out(within: &Path, keep: usize) -> Result<usize, String> {
    let mut old = all(within)?;
    old.truncate(old.len().saturating_sub(keep));
    for folder in &old {
        // First what says that it is whole, in case this is interrupted.
        fs::remove_file(folder.join(ABOUT))
            .and_then(|()| fs::remove_dir_all(folder))
            .map_err(|e| format!("Cannot remove {}: {e}", folder.display()))?;
    }
    Ok(old.len())
}

/// Brings a backup into an empty database, and checks that every organization's history is whole
/// and ends where it did when the backup was made.
pub fn restore(store: &PgStore, files: &Files, from: &Path) -> Result<About, String> {
    let disk = |e: io::Error| format!("Cannot read {}: {e}", from.display());
    let text = fs::read(from.join(ABOUT)).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => format!(
            "{} is not a finished backup, because it has no {ABOUT}. Give the folder of one backup, which is named \
             after when it was made.",
            from.display()
        ),
        _ => disk(e),
    })?;
    let about: About = serde_json::from_slice(&text).map_err(|e| format!("{ABOUT} cannot be read: {e}"))?;
    if !store.is_empty().map_err(db)? {
        return Err("The database is not empty. Restore into a new one, so that nothing is lost.".into());
    }
    for f in FILES {
        if about.parts.get(f) != Some(&hash_of(&from.join(f)).map_err(disk)?) {
            return Err(format!("{f} is damaged: it is not what was written when the backup was made."));
        }
    }
    let kept = from.parent().unwrap_or(from).join("files");
    let kept = Files::directory(&kept).map_err(disk)?;
    kept.copy_to(files).map_err(said)?;
    store.load(from).map_err(db)?;
    let ends: Vec<Organization> = store.verify().map_err(db)?.into_iter().map(Into::into).collect();
    if ends != about.organizations {
        return Err("What was restored does not end where the backup did. Do not use it.".into());
    }
    Ok(about)
}
