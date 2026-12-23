//! The key that commits made by Plumbline are signed with (CODE-11).

use app::Signing;
use signatures::Signer;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Reads the key, and makes one the first time. Servers that share a directory end up with the
/// same key, also when they start together: whoever finishes first has made it.
pub fn open(at: &Path) -> Result<Signing, String> {
    let key = Signer::read(&kept(at)?).and_then(Signing::with);
    let what = "it has to be an Ed25519 private key without a password, as ssh-keygen makes";
    key.ok_or_else(|| format!("Cannot use the signing key at {}: {what}", at.display()))
}

/// The text of a private key, which is made if there is none.
pub(crate) fn kept(at: &Path) -> Result<String, String> {
    let wrong = |what: &str| format!("Cannot use the key at {}: {what}", at.display());
    fs::create_dir_all(at.parent().unwrap_or(at)).map_err(|e| wrong(&e.to_string()))?;
    let text = match fs::read_to_string(at) {
        Err(e) if e.kind() == ErrorKind::NotFound => {
            make(at).map_err(|e| wrong(&e))?;
            fs::read_to_string(at)
        }
        other => other,
    };
    text.map_err(|e| wrong(&e.to_string()))
}

fn make(at: &Path) -> Result<(), String> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed).map_err(|e| e.to_string())?;
    let text = Signer::from_seed(&seed).and_then(|s| s.to_text()).ok_or("a key could not be made")?;
    let new = at.with_extension(format!("new-{}", std::process::id()));
    let io = |e: std::io::Error| e.to_string();
    let mut f = fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&new).map_err(io)?;
    f.write_all(text.as_bytes()).and_then(|()| f.sync_all()).map_err(io)?;
    // Unlike a rename, this never replaces a key that another server has made in the meantime.
    let linked = fs::hard_link(&new, at);
    fs::remove_file(&new).map_err(io)?;
    match linked {
        Err(e) if e.kind() != ErrorKind::AlreadyExists => Err(e.to_string()),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn servers_that_start_together_sign_with_one_key_that_only_they_can_read() {
        let dir = std::env::temp_dir().join(format!("signing-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let at = dir.join("signing-key");
        make(&at).unwrap();
        let first = fs::read_to_string(&at).unwrap();
        make(&at).unwrap();
        open(&at).unwrap();
        assert_eq!(fs::read_to_string(&at).unwrap(), first);
        assert_eq!(fs::metadata(&at).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        fs::write(&at, "nonsense").unwrap();
        assert!(open(&at).err().unwrap().contains("Ed25519"));
        fs::remove_dir_all(&dir).unwrap();
    }
}
