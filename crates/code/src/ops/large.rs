//! Locks on files that cannot be merged, as `git lfs lock` makes them.

use super::{find, to_change};
use crate::large::{self, FileLock};
use kernel::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LocksIn {
    pub repo: String,
}
operation!(Locks: LocksIn => Vec<FileLock>, "code.file_locks", "Locked files", "Files that someone has locked because changes to them cannot be merged, such as drawings.");
impl Query for Locks {
    fn run(v: &View, i: LocksIn) -> Result<Vec<FileLock>, Fault> {
        large::locks(v, &find(v, &i.repo)?)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct LockIn {
    pub repo: String,
    pub path: String,
}
operation!(LockFile: LockIn => FileLock, "code.lock_file", "Lock file", "Tells others that you are changing a file that cannot be merged. Git LFS then keeps them from pushing changes to it.");
impl Command for LockFile {
    fn run(tx: &mut Tx, i: LockIn) -> Result<FileLock, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        large::lock(tx, &repo, &i.path)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct UnlockIn {
    pub repo: String,
    /// The identifier of the lock.
    pub lock: String,
    /// Also if someone else locked it. Only for those who manage the repository.
    #[serde(default)]
    pub force: bool,
}
operation!(UnlockFile: UnlockIn => FileLock, "code.unlock_file", "Unlock file", "Lets others change the file again.");
impl Command for UnlockFile {
    fn run(tx: &mut Tx, i: UnlockIn) -> Result<FileLock, Fault> {
        let repo = to_change(tx, &i.repo, Level::Write)?;
        large::unlock(tx, &repo, &i.lock, i.force)
    }
}
