//! Which server and organization, and the access token. From `PLUMBLINE_URL`, `PLUMBLINE_ORG` and
//! `PLUMBLINE_TOKEN`, or what `sign-in` saved.

use serde::{Deserialize, Serialize};
use std::io::ErrorKind::PermissionDenied;
use std::path::{Path, PathBuf};

pub type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub url: String,
    pub org: String,
    pub token: String,
    /// Set after signing in with the browser, where `token` works only for a while.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lasting: Option<Lasting>,
}

/// How to get the next access token.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lasting {
    pub refresh: String,
    /// When the access token stops working, in seconds since 1970.
    pub ends: u64,
}

fn file(env: Env) -> Option<PathBuf> {
    let dir = env("PLUMBLINE_CONFIG")
        .or_else(|| env("XDG_CONFIG_HOME").map(|d| format!("{d}/{}", crate::PROGRAM)))
        .or_else(|| env("APPDATA").map(|d| format!("{d}/{}", crate::PROGRAM)))
        .or_else(|| env("HOME").map(|d| format!("{d}/.config/{}", crate::PROGRAM)))?;
    Some(Path::new(&dir).join("connection.json"))
}

pub fn saved(env: Env) -> Connection {
    let text = file(env).and_then(|f| patiently(|| std::fs::read_to_string(&f)).ok()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn load(env: Env) -> Result<Connection, String> {
    let saved = saved(env);
    let or = |name: &str, saved: String| env(name).unwrap_or(saved);
    let c = Connection {
        // What was saved belongs to where it was saved for.
        lasting: saved
            .lasting
            .filter(|_| ["PLUMBLINE_URL", "PLUMBLINE_ORG", "PLUMBLINE_TOKEN"].iter().all(|name| env(name).is_none())),
        url: or("PLUMBLINE_URL", saved.url).trim_end_matches('/').into(),
        org: or("PLUMBLINE_ORG", saved.org),
        token: or("PLUMBLINE_TOKEN", saved.token),
    };
    if c.url.is_empty() || c.org.is_empty() {
        return Err(format!(
            "Not connected yet. Run `{0} sign-in ADDRESS ORGANIZATION`, or set PLUMBLINE_URL and PLUMBLINE_ORG.",
            crate::PROGRAM
        ));
    }
    Ok(c)
}

/// Saves it where only this user can read it.
pub fn save(env: Env, c: &Connection) -> Result<PathBuf, String> {
    let path = file(env).ok_or("There is no home folder to save the sign-in to. Set PLUMBLINE_CONFIG.")?;
    let wrong = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(wrong)?;
    }
    // Beside it first, so that another of these programs never reads half of it.
    let new = path.with_extension("new");
    let _ = std::fs::remove_file(&new);
    let mut f = mine().create_new(true).open(&new).map_err(wrong)?;
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, text.as_bytes()).map_err(wrong)?;
    drop(f);
    patiently(|| std::fs::rename(&new, &path)).map_err(wrong)?;
    Ok(path)
}

/// Windows can refuse to touch a file for as long as another program looks at it, which is a moment.
pub(crate) fn patiently<T>(act: impl Fn() -> std::io::Result<T>) -> std::io::Result<T> {
    const IN_USE: i32 = 32;
    for _ in 0..50 {
        match act() {
            Err(e) if cfg!(windows) && (e.raw_os_error() == Some(IN_USE) || e.kind() == PermissionDenied) => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            r => return r,
        }
    }
    act()
}

/// For a file that only this user can read.
fn mine() -> std::fs::OpenOptions {
    let mut how = std::fs::OpenOptions::new();
    how.write(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    how
}

/// Waits until no other of these programs is changing what is saved. It lasts until dropped.
pub fn turn(env: Env) -> Result<std::fs::File, String> {
    let path = file(env).ok_or("There is no home folder. Set PLUMBLINE_CONFIG.")?.with_extension("lock");
    let wrong = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(wrong)?;
    }
    let f = mine().create(true).truncate(false).open(&path).map_err(wrong)?;
    f.lock().map_err(wrong)?;
    Ok(f)
}

pub fn forget(env: Env) -> Result<(), String> {
    match file(env).map(std::fs::remove_file) {
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}
