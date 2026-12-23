//! Git over SSH (CODE-1): `git clone ssh://git@host/{organization}/{repository}`.
//!
//! People sign in with the keys they have added, the same that show who signed a commit. Nothing
//! but Git can be run: a command is read here and never given to a shell.

use crate::lfs::{self, Passes};
use crate::now;
use app::{Ssh, SshAddress};
use githost::{Host, Trouble};
use kernel::{Actor, Engine, Fault};
use russh::keys::{Algorithm, HashAlg, PrivateKey, PublicKey};
use russh::server::{
    Auth, ChannelOpenHandle, Config, Handle, Handler, Msg, PublicKeyOffer, Session, VerifiedPublicKey,
};
use russh::{Channel, ChannelId, MethodKind, MethodSet};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio_util::io::SyncIoBridge;

/// How many can be connected. Each runs programs, so more wait their turn.
const CONNECTED: usize = 256;
const AT_ONCE: usize = 64;
/// How long someone can be connected without having signed in.
const PATIENCE: Duration = Duration::from_secs(30);

/// The key by which clients recognize this server. Made the first time, and the same for every
/// server that shares the directory.
pub struct HostKey(PrivateKey);
impl HostKey {
    pub fn open(at: &Path) -> Result<Self, String> {
        let text = crate::signing::kept(at)?;
        let key = PrivateKey::from_openssh(&text)
            .map_err(|e| format!("Cannot use the SSH key of this server at {}: {e}", at.display()))?;
        if key.key_data().ed25519().is_none() {
            return Err(format!("The SSH key of this server at {} has to be an Ed25519 key.", at.display()));
        }
        Ok(HostKey(key))
    }
    /// For large files, which are sent over HTTPS also by those who sign in here.
    pub fn passes(&self) -> Passes {
        let secret = self.0.key_data().ed25519().map(|k| k.private.to_bytes()).unwrap_or_default();
        let mut h = Sha256::new();
        h.update(b"plumbline passes for large files\0");
        h.update(secret);
        Passes::new(h.finalize().into())
    }
    /// What people are told, to connect and to check that they are connected to the right server.
    pub fn told(&self, address: &str) -> Ssh {
        let public = self.0.public_key();
        Ssh(Some(SshAddress {
            address: format!("ssh://git@{address}"),
            fingerprint: public.fingerprint(HashAlg::Sha256).to_string(),
        }))
    }
}

struct Site {
    host: Arc<Host>,
    engine: Arc<Engine>,
    passes: Passes,
    /// Where people reach this server over HTTPS.
    address: Arc<str>,
    room: Semaphore,
}

/// Serves until the listener fails.
/// Until `stop`, and then until what was begun is done.
pub async fn serve(
    stop: impl Future<Output = ()>,
    listener: TcpListener,
    engine: Arc<Engine>,
    host: Arc<Host>,
    address: Arc<str>,
    key: HostKey,
) -> io::Result<()> {
    let passes = key.passes();
    let mut config = Config::default();
    config.server_id = russh::SshId::Standard("SSH-2.0-Plumbline".into());
    config.methods = MethodSet::from([MethodKind::PublicKey].as_slice());
    config.auth_rejection_time = Duration::from_millis(300);
    config.auth_rejection_time_initial = Some(Duration::ZERO);
    // Some people have many keys, and their client offers one after the other.
    config.max_auth_attempts = 20;
    config.max_channels = 8;
    // Someone who is gone without a word does not hold a place for long.
    config.keepalive_interval = Some(Duration::from_secs(30));
    config.inactivity_timeout = Some(Duration::from_secs(3600));
    config.nodelay = true;
    config.keys = vec![key.0];
    let config = Arc::new(config);
    let site = Arc::new(Site { host, engine, passes, address, room: Semaphore::new(AT_ONCE) });
    let places = Arc::new(Semaphore::new(CONNECTED));
    let mut stop = std::pin::pin!(stop);
    loop {
        let Ok(place) = Arc::clone(&places).acquire_owned().await else { return Ok(()) };
        let came = tokio::select! {
            came = listener.accept() => came,
            () = &mut stop => {
                drop(listener);
                let _ = site.room.acquire_many(u32::try_from(AT_ONCE).unwrap_or(u32::MAX)).await;
                return Ok(());
            }
        };
        let (stream, _) = match came {
            Ok(s) => s,
            // The one that connected is gone again, or too many files are open for a moment.
            Err(_) => {
                tokio::time::sleep(Duration::from_millis(50)).await;
                continue;
            }
        };
        let (site, config) = (Arc::clone(&site), Arc::clone(&config));
        tokio::spawn(async move {
            let _place = place;
            let signed_in = Arc::new(AtomicBool::new(false));
            let visit = Visit { site, key: None, signed_in: Arc::clone(&signed_in), channels: BTreeMap::new() };
            let started = tokio::time::timeout(PATIENCE, russh::server::run_stream(config, stream, visit)).await;
            let Ok(Ok(mut session)) = started else { return };
            let done = tokio::time::timeout(PATIENCE, &mut session).await;
            if done.is_err() {
                if !signed_in.load(Ordering::Relaxed) {
                    let why = "Signing in took too long.".to_owned();
                    let _ = session.handle().disconnect(russh::Disconnect::ByApplication, why, String::new()).await;
                }
                let _ = session.await;
            }
        });
    }
}

/// One connection.
struct Visit {
    site: Arc<Site>,
    /// The key that whoever is there has shown to be theirs.
    key: Option<String>,
    signed_in: Arc<AtomicBool>,
    /// Those that no command was given for yet, with the version of Git's protocol asked for.
    channels: BTreeMap<ChannelId, (Channel<Msg>, Option<String>)>,
}
impl Visit {
    /// The key's fingerprint, if someone in any organization has added it.
    async fn known(&self, key: &PublicKey, how: &Algorithm) -> Option<String> {
        // SHA-1 can be forged by now. Clients that know better ways use them.
        if matches!(how, Algorithm::Rsa { hash: None }) {
            return None;
        }
        let fingerprint = signatures::read_key(&key.to_openssh().ok()?).ok()?.fingerprint;
        let (site, f) = (Arc::clone(&self.site), fingerprint.clone());
        let known = tokio::task::spawn_blocking(move || {
            let realms = site.engine.realms().unwrap_or_default();
            realms.iter().any(|r| matches!(app::sign_in_with_key(&site.engine, r, &f, now()), Ok(Some(_))))
        });
        known.await.unwrap_or(false).then_some(fingerprint)
    }
}
fn answer(yes: bool) -> Auth {
    if yes { Auth::Accept } else { Auth::reject() }
}
impl Handler for Visit {
    type Error = russh::Error;

    async fn auth_publickey_offered(&mut self, _: &str, k: PublicKeyOffer<'_>) -> Result<Auth, Self::Error> {
        Ok(answer(self.known(k.public_key, k.algorithm).await.is_some()))
    }
    async fn auth_publickey(&mut self, _: &str, k: VerifiedPublicKey<'_>) -> Result<Auth, Self::Error> {
        self.key = self.known(k.public_key, k.algorithm).await;
        self.signed_in.store(self.key.is_some(), Ordering::Relaxed);
        Ok(answer(self.key.is_some()))
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        self.channels.insert(channel.id(), (channel, None));
        reply.accept().await;
        Ok(())
    }
    async fn channel_close(&mut self, id: ChannelId, _: &mut Session) -> Result<(), Self::Error> {
        self.channels.remove(&id);
        Ok(())
    }
    async fn env_request(&mut self, id: ChannelId, k: &str, v: &str, s: &mut Session) -> Result<(), Self::Error> {
        match self.channels.get_mut(&id) {
            Some(c) if k == "GIT_PROTOCOL" => {
                c.1 = Some(v.into());
                s.channel_success(id)
            }
            _ => s.channel_failure(id),
        }
    }
    async fn shell_request(&mut self, id: ChannelId, s: &mut Session) -> Result<(), Self::Error> {
        s.channel_success(id)?;
        self.channels.remove(&id);
        let text = "You are signed in. There is no shell here, only Git.\r\n";
        s.extended_data(id, 1, text.as_bytes().to_vec())?;
        end(s, id, 1)
    }
    async fn exec_request(&mut self, id: ChannelId, data: &[u8], s: &mut Session) -> Result<(), Self::Error> {
        let (Some((channel, protocol)), Some(key)) = (self.channels.remove(&id), self.key.clone()) else {
            return s.channel_failure(id);
        };
        s.channel_success(id)?;
        let asked = std::str::from_utf8(data).ok().and_then(read);
        let Some(asked) = asked else {
            s.extended_data(id, 1, b"Only Git can be used here: git clone, fetch and push.\n".to_vec())?;
            return end(s, id, 1);
        };
        tokio::spawn(work(Arc::clone(&self.site), channel, s.handle(), key, asked, protocol));
        Ok(())
    }
}
fn end(s: &mut Session, id: ChannelId, status: u32) -> Result<(), russh::Error> {
    s.exit_status_request(id, status)?;
    s.eof(id)?;
    s.close(id)
}

async fn work(site: Arc<Site>, c: Channel<Msg>, h: Handle, key: String, asked: Asked, protocol: Option<String>) {
    let id = c.id();
    let Ok(_room) = site.room.acquire().await else { return };
    let (from, to) = tokio::io::split(c.into_stream());
    let (from, to) = (SyncIoBridge::new(from), SyncIoBridge::new(to));
    let with = Arc::clone(&site);
    let done = tokio::task::spawn_blocking(move || {
        let site = with;
        let mut to = io::BufWriter::with_capacity(1 << 15, to);
        let done = (|| {
            let known = app::sign_in_with_key(&site.engine, &asked.org, &key, now());
            // The key can be someone's in another organization. Here they are then nobody, who can
            // still read what is public.
            let actor = known?.unwrap_or_else(|| Actor::nobody("git"));
            let r = site.host.open(&asked.org, &asked.repo, actor, asked.push, now())?;
            if asked.large {
                let name = &r.repo.name;
                let pass = site.passes.give(&asked.org, name, &key, now());
                let told = serde_json::json!({
                    "href": lfs::address(&site.address, &asked.org, name),
                    "header": { "Authorization": pass },
                    "expires_in": lfs::PASS_LASTS,
                });
                write!(to, "{told}")?;
            } else if asked.push {
                r.offer_push(false, &mut to)?;
                r.push(false, from, &mut to)?;
            } else {
                r.fetch(protocol.as_deref(), false, from, &mut to)?;
            }
            Ok::<_, Trouble>(to.flush()?)
        })();
        // The channel closes once nothing holds it, and that must not come before the status.
        (done, to)
    });
    let done = done.await;
    let status = match done.as_ref().map(|d| &d.0) {
        Ok(Ok(())) => 0,
        Ok(Err(e)) => {
            let text = match e {
                Trouble::Fault(Fault::Refused(r)) => r.message.clone(),
                Trouble::Moved(org, name) => {
                    format!(
                        "This repository is now {name} in the organization {org}. Its address ends with /{org}/{name}.git"
                    )
                }
                // What exactly is for whoever runs the server.
                _ => "Plumbline cannot answer now. Nothing was changed. Try again in a moment.".into(),
            };
            let _ = h.extended_data(id, 1, format!("{text}\n").into_bytes()).await;
            1
        }
        Err(_) => 1,
    };
    let _ = h.exit_status_request(id, status).await;
    let _ = h.eof(id).await;
    let _ = h.close(id).await;
}

/// What a client wants to do.
#[derive(Debug, PartialEq, Eq)]
struct Asked {
    push: bool,
    /// Only wants to know how to send or get large files.
    large: bool,
    org: String,
    repo: String,
}
/// Reads a command such as `git-upload-pack '/acme/payments.git'`.
fn read(command: &str) -> Option<Asked> {
    let (what, path) = command.trim().split_once(' ')?;
    let (what, path) = if what == "git" {
        path.trim().split_once(' ').map(|(w, p)| (format!("git-{w}"), p))?
    } else {
        (what.to_owned(), path)
    };
    if what == "git-lfs-authenticate" {
        let mut words = path.split_whitespace();
        let (path, how) = (words.next()?, words.next()?);
        let push = match how {
            "upload" => true,
            "download" => false,
            _ => return None,
        };
        let (org, repo) = place(path)?;
        return Some(Asked { push, large: true, org, repo });
    }
    let push = match what.as_str() {
        "git-receive-pack" => true,
        "git-upload-pack" => false,
        _ => return None,
    };
    let (org, repo) = place(path)?;
    Some(Asked { push, large: false, org, repo })
}
/// The organization and repository in a path such as `'/acme/payments.git'`.
fn place(path: &str) -> Option<(String, String)> {
    let path = path.trim();
    let path = path.strip_prefix('\'').and_then(|p| p.strip_suffix('\'')).unwrap_or(path);
    let path = path.trim_start_matches('/');
    // As in the address for HTTPS, for those who only change its beginning.
    let path = path.strip_prefix("git/").filter(|p| p.contains('/')).unwrap_or(path);
    let (org, repo) = path.trim_end_matches('/').split_once('/')?;
    let plain = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    (plain(org) && plain(repo)).then(|| (org.into(), repo.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_commands_of_git_are_understood() {
        let some = |push, org: &str, repo: &str| Some(Asked { push, large: false, org: org.into(), repo: repo.into() });
        assert_eq!(read("git-upload-pack '/acme/app.git'"), some(false, "acme", "app.git"));
        assert_eq!(read("git-receive-pack 'acme/app'"), some(true, "acme", "app"));
        assert_eq!(read("git upload-pack '/git/acme/app'"), some(false, "acme", "app"));
        assert_eq!(read("git-upload-pack 'git/app'"), some(false, "git", "app"));
        let large = Asked { push: true, large: true, org: "acme".into(), repo: "app.git".into() };
        assert_eq!(read("git-lfs-authenticate '/acme/app.git' upload"), Some(large));
        for bad in [
            "git-lfs-authenticate acme/app everything",
            "git-lfs-transfer acme/app upload",
            "",
            "ls",
            "git-upload-pack",
            "git-upload-pack app",
            "git-upload-pack 'acme/app' --upload-pack=x",
            "git-upload-pack 'acme/a b'",
            "git-upload-pack 'acme/a/b'",
            "git-upload-pack '/acme/$(id)'",
            "git-upload-archive 'acme/app'",
            "sh -c 'git-upload-pack acme/app'",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
