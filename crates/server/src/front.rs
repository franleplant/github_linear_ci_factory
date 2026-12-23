//! What signing in needs from the machine: where Plumbline is, a key for the secrets it has to be
//! able to read again, and randomness.

use access::account::ways::Site;
use kernel::Fault;
use kernel::log::sha256_hex;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};

pub struct Front {
    pub site: Site,
    /// Cookies are only sent over HTTPS, except to one's own machine.
    pub secure: bool,
    key: Option<LessSafeKey>,
}
impl Front {
    /// `url` is where people reach it, such as `https://plumbline.example`. `secret` is any long text.
    pub fn new(url: &str, secret: Option<&str>) -> Result<Self, String> {
        let origin = url.trim_end_matches('/').to_owned();
        let (scheme, rest) = origin.split_once("://").ok_or("PUBLIC_URL starts with https:// or http://")?;
        let host = rest.rsplit_once(':').map_or(rest, |(h, port)| if port.contains(']') { rest } else { h });
        if host.is_empty() || host.contains('/') || !matches!(scheme, "http" | "https") {
            return Err("PUBLIC_URL is an address without a path, such as https://plumbline.example".into());
        }
        let own_machine = host == "localhost" || host.ends_with(".localhost");
        if scheme == "http" && !own_machine {
            return Err(
                "PUBLIC_URL has to start with https://, except for localhost. Browsers refuse passkeys otherwise."
                    .into(),
            );
        }
        let key = match secret {
            Some(s) if s.len() < 32 => return Err("SECRET_KEY has to be at least 32 characters.".into()),
            Some(s) => {
                let bytes = ring::digest::digest(&ring::digest::SHA256, s.as_bytes());
                let key = UnboundKey::new(&AES_256_GCM, bytes.as_ref()).map_err(|_| "SECRET_KEY cannot be used")?;
                Some(LessSafeKey::new(key))
            }
            None => None,
        };
        let host = host.to_owned();
        Ok(Front { secure: scheme == "https", site: Site { origin, host }, key })
    }
    fn key(&self) -> Result<&LessSafeKey, Fault> {
        self.key.as_ref().ok_or_else(|| {
            Fault::conflict("This Plumbline cannot keep secrets yet. Whoever runs it has to set SECRET_KEY.")
        })
    }
    /// Encrypts a secret for one `purpose`. It cannot be read for another.
    pub fn seal(&self, purpose: &str, secret: &[u8]) -> Result<String, Fault> {
        let broken = |_| Fault::Broken("a secret could not be encrypted".into());
        let nonce: [u8; NONCE_LEN] = random()?;
        let mut data = secret.to_vec();
        let key = self.key()?;
        let nonce_ = Nonce::assume_unique_for_key(nonce);
        key.seal_in_place_append_tag(nonce_, Aad::from(purpose.as_bytes()), &mut data).map_err(broken)?;
        Ok(identity::base64url(&[&nonce[..], &data].concat()))
    }
    pub fn open(&self, purpose: &str, sealed: &str) -> Result<Vec<u8>, Fault> {
        let broken = || Fault::Broken("a secret cannot be decrypted: was SECRET_KEY changed?".into());
        let all = identity::from_base64url(sealed).map_err(|_| broken())?;
        let (nonce, data) = all.split_at_checked(NONCE_LEN).ok_or_else(broken)?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| broken())?;
        let mut data = data.to_vec();
        let n = self.key()?.open_in_place(nonce, Aad::from(purpose.as_bytes()), &mut data).map_err(|_| broken())?.len();
        data.truncate(n);
        Ok(data)
    }
}

pub fn random<const N: usize>() -> Result<[u8; N], Fault> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|e| Fault::Broken(e.to_string()))?;
    Ok(bytes)
}
/// A secret for a cookie, and what is kept of it.
pub fn secret() -> Result<(String, String), Fault> {
    let s = identity::base64url(&random::<32>()?);
    let hash = sha256_hex(s.as_bytes());
    Ok((s, hash))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_secret_opens_only_with_its_key_and_for_its_purpose() {
        let front = |k: &str| Front::new("https://p.example", Some(&k.repeat(32))).unwrap();
        let sealed = front("a").seal("app", b"hidden").unwrap();
        assert!(!sealed.contains(&identity::base64url(b"hidden")));
        assert_ne!(sealed, front("a").seal("app", b"hidden").unwrap());
        assert_eq!(front("a").open("app", &sealed).unwrap(), b"hidden");
        assert!(front("a").open("other", &sealed).is_err());
        assert!(front("b").open("app", &sealed).is_err());
        assert!(front("a").open("app", &sealed[..sealed.len() - 2]).is_err());
        assert!(Front::new("https://p.example", None).unwrap().seal("app", b"x").is_err());
    }
    #[test]
    fn addresses() {
        for (url, host) in [("https://p.example/", "p.example"), ("http://localhost:8080", "localhost")] {
            assert_eq!(Front::new(url, None).unwrap().site.host, host);
        }
        for bad in ["p.example", "http://p.example", "https://p.example/x", "https://", "ftp://localhost"] {
            assert!(Front::new(bad, None).is_err(), "{bad}");
        }
        assert!(Front::new("https://p.example", Some("short")).is_err());
    }
}
