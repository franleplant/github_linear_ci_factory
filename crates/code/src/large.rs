//! Files kept beside a repository with Git LFS (CODE-1). In the repository is only a pointer:
//! a few lines with the SHA-256 and size of the contents, which are in the file store.

use crate::model::{FileLocked, FileUnlocked, Repo};
use ::files::store::{Contents, Files};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Contents that were uploaded for a repository. Whoever can read it can read them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LargeFile {
    pub repo: String,
    /// SHA-256 of the contents.
    pub hash: String,
    pub size: u64,
    pub added_by: String,
    pub added_at: u64,
}
impl Record for LargeFile {
    const TABLE: &'static str = "large_file";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.hash.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}

/// What a pointer points to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pointer {
    pub hash: String,
    pub size: u64,
}
impl Pointer {
    /// Reads a file's contents, if they are a pointer.
    pub fn read(data: &[u8]) -> Option<Self> {
        if data.len() > 1024 {
            return None;
        }
        let mut lines = std::str::from_utf8(data).ok()?.lines();
        if lines.next()? != "version https://git-lfs.github.com/spec/v1" {
            return None;
        }
        let (mut hash, mut size) = (None, None);
        for (k, v) in lines.filter_map(|l| l.split_once(' ')) {
            match k {
                "oid" => hash = v.strip_prefix("sha256:").filter(|h| is_hash(h)),
                "size" => size = v.parse().ok(),
                _ => {}
            }
        }
        Some(Pointer { hash: hash?.into(), size: size? })
    }
}
pub fn is_hash(h: &str) -> bool {
    h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The contents, if they were uploaded for this repository. Having them for another one is no
/// reason to say so.
pub fn find(v: &View, repo: &Repo, p: &Pointer) -> Result<Option<Arc<dyn Contents>>, Fault> {
    let f = v.get::<LargeFile>(&(repo.id.clone(), p.hash.clone()))?.filter(|f| f.size == p.size);
    f.map(|f| v.service::<Files>()?.open(&f.hash)).transpose()
}
/// Says that contents belong to a repository. Only for a route that has just received all of them
/// from the actor: a hash alone is no proof of having the contents.
pub fn add(tx: &mut Tx, repo: &Repo, hash: &str, size: u64) -> Result<(), Fault> {
    tx.require(&repo.scope(), Level::Write)?;
    let new = LargeFile {
        repo: repo.id.clone(),
        hash: hash.into(),
        size,
        added_by: tx.actor().member.clone(),
        added_at: tx.now(),
    };
    if tx.get::<LargeFile>(&new.key())?.is_none() {
        tx.put(&new)?;
    }
    Ok(())
}

/// Says that someone is changing a file that cannot be merged, such as a drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FileLock {
    pub id: String,
    pub repo: String,
    pub path: String,
    pub member: String,
    /// Milliseconds since 1970.
    pub at: u64,
}
impl Record for FileLock {
    const TABLE: &'static str = "file_lock";
    type Key = (String, String);
    fn key(&self) -> Self::Key {
        (self.repo.clone(), self.path.clone())
    }
    fn scope(&self) -> Scope {
        Scope::repo(&self.repo)
    }
}
pub fn locks(v: &View, repo: &Repo) -> Result<Vec<FileLock>, Fault> {
    Ok(v.list::<FileLock>(&(&repo.id,), None, usize::MAX)?.items)
}
pub(crate) fn lock(tx: &mut Tx, repo: &Repo, path: &str) -> Result<FileLock, Fault> {
    let path = path.trim_matches('/');
    if path.is_empty() || path.len() > 4096 {
        return Err(Fault::invalid("Give the path of a file, such as art/logo.psd."));
    }
    if let Some(l) = tx.get::<FileLock>(&(repo.id.clone(), path.to_owned()))? {
        let mine = l.member == tx.actor().member;
        let e = if mine { "You have locked this file already." } else { "Someone else has locked this file." };
        return Err(Fault::conflict(e).with(serde_json::to_value(l)?));
    }
    let member = tx.actor().member.clone();
    let l = FileLock { id: tx.new_id(), repo: repo.id.clone(), path: path.into(), member, at: tx.now() };
    tx.put(&l)?;
    tx.emit(&repo.scope(), &format!("repo:{}", repo.id), &FileLocked { repo: repo.id.clone(), lock: l.id.clone() })?;
    Ok(l)
}
pub(crate) fn unlock(tx: &mut Tx, repo: &Repo, id: &str, force: bool) -> Result<FileLock, Fault> {
    let l = locks(tx, repo)?.into_iter().find(|l| l.id == id);
    let l = l.ok_or_else(|| Fault::not_found("such lock"))?;
    if l.member != tx.actor().member {
        if !force {
            let e = "Someone else has locked this file. Ask them, or unlock it by force if you manage the repository.";
            return Err(Fault::conflict(e));
        }
        tx.require(&repo.scope(), Level::Manage)?;
    }
    tx.remove(&l)?;
    let gone = FileUnlocked { repo: repo.id.clone(), lock: l.id.clone(), of: l.member.clone() };
    tx.emit(&repo.scope(), &format!("repo:{}", repo.id), &gone)?;
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_pointer_is_one() {
        let hash = "4d7a214614ab2935c943f9e0ff69d22eadbb8f32b1258daaa5e2ca24d17e2393";
        let text = format!("version https://git-lfs.github.com/spec/v1\noid sha256:{hash}\nsize 12345\n");
        assert_eq!(Pointer::read(text.as_bytes()), Some(Pointer { hash: hash.into(), size: 12345 }));
        for bad in [
            text.replace("sha256:4", "sha256:g"),
            text.replace("size", "sise"),
            text.replace("spec/v1", "spec/v9"),
            text.replace("sha256:4d", "sha256:4"),
            text.clone() + &" ".repeat(1024),
            String::new(),
        ] {
            assert_eq!(Pointer::read(bad.as_bytes()), None, "{bad}");
        }
    }
}
