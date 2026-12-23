//! Which server and organization, and the access token. From `PLUMBLINE_URL`, `PLUMBLINE_ORG` and
//! `PLUMBLINE_TOKEN`, or what `sign-in` saved.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

type Env<'a> = &'a dyn Fn(&str) -> Option<String>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub url: String,
    pub org: String,
    pub token: String,
}

fn file(env: Env) -> Option<PathBuf> {
    let dir = env("PLUMBLINE_CONFIG")
        .or_else(|| env("XDG_CONFIG_HOME").map(|d| format!("{d}/{}", crate::PROGRAM)))
        .or_else(|| env("APPDATA").map(|d| format!("{d}/{}", crate::PROGRAM)))
        .or_else(|| env("HOME").map(|d| format!("{d}/.config/{}", crate::PROGRAM)))?;
    Some(Path::new(&dir).join("connection.json"))
}

pub fn saved(env: Env) -> Connection {
    let text = file(env).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn load(env: Env) -> Result<Connection, String> {
    let saved = saved(env);
    let or = |name: &str, saved: String| env(name).unwrap_or(saved);
    let c = Connection {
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
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut how, 0o600);
    let mut f = how.open(&path).map_err(wrong)?;
    let text = serde_json::to_string_pretty(c).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut f, text.as_bytes()).map_err(wrong)?;
    Ok(path)
}

pub fn forget(env: Env) -> Result<(), String> {
    match file(env).map(std::fs::remove_file) {
        Some(Err(e)) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}
