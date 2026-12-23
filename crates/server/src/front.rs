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
    /// There is no mail server, so mail is only printed where the server runs.
    pub prints_mail: bool,
    /// The first one seals. The others still open what they sealed before.
    keys: Vec<LessSafeKey>,
}
impl Front {
    /// `url` is where people reach it, such as `https://plumbline.example`. `keys` are those of the server.
    /// Those used here are made from them, so that no key ever serves two ways of sealing.
    pub fn new(url: &str, keys: &[[u8; 32]]) -> Result<Self, String> {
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
        let key = |k: &[u8; 32]| {
            let bytes = ring::digest::digest(&ring::digest::SHA256, &[b"signing in".as_slice(), k].concat());
            UnboundKey::new(&AES_256_GCM, bytes.as_ref()).map(LessSafeKey::new)
        };
        let keys = keys.iter().map(key).collect::<Result<_, _>>().map_err(|_| "The key for secrets cannot be used")?;
        let host = host.to_owned();
        Ok(Front { secure: scheme == "https", prints_mail: false, site: Site { origin, host }, keys })
    }
    /// Encrypts a secret for one `purpose`. It cannot be read for another.
    pub fn seal(&self, purpose: &str, secret: &[u8]) -> Result<String, Fault> {
        let broken = |_| Fault::Broken("a secret could not be encrypted".into());
        let nonce: [u8; NONCE_LEN] = random()?;
        let mut data = secret.to_vec();
        let key = self.keys.first().ok_or_else(|| Fault::Broken("there is no key for secrets".into()))?;
        let nonce_ = Nonce::assume_unique_for_key(nonce);
        key.seal_in_place_append_tag(nonce_, Aad::from(purpose.as_bytes()), &mut data).map_err(broken)?;
        Ok(identity::base64url(&[&nonce[..], &data].concat()))
    }
    pub fn open(&self, purpose: &str, sealed: &str) -> Result<Vec<u8>, Fault> {
        let broken = || {
            Fault::Broken("a secret cannot be decrypted: was SECRETS_KEY changed without keeping the old one?".into())
        };
        let all = identity::from_base64url(sealed).map_err(|_| broken())?;
        let (nonce, data) = all.split_at_checked(NONCE_LEN).ok_or_else(broken)?;
        for key in &self.keys {
            let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| broken())?;
            let mut data = data.to_vec();
            if let Ok(secret) = key.open_in_place(nonce, Aad::from(purpose.as_bytes()), &mut data) {
                return Ok(secret.to_vec());
            }
        }
        Err(broken())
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
        let front = |k: &str| {
            let keys: Vec<[u8; 32]> = k.bytes().map(|b| [b; 32]).collect();
            Front::new("https://p.example", &keys).unwrap()
        };
        let sealed = front("a").seal("app", b"hidden").unwrap();
        assert!(!sealed.contains(&identity::base64url(b"hidden")));
        assert_ne!(sealed, front("a").seal("app", b"hidden").unwrap());
        assert_eq!(front("a").open("app", &sealed).unwrap(), b"hidden");
        assert!(front("a").open("other", &sealed).is_err());
        assert!(front("b").open("app", &sealed).is_err());
        assert!(front("a").open("app", &sealed[..sealed.len() - 2]).is_err());
        // After a change of key, the old one still opens what it sealed, and seals nothing more.
        assert_eq!(front("ba").open("app", &sealed).unwrap(), b"hidden");
        let newer = front("ba").seal("app", b"hidden").unwrap();
        assert!(front("a").open("app", &newer).is_err());
        assert!(front("").seal("app", b"x").is_err());
    }
    #[test]
    fn addresses() {
        for (url, host) in [("https://p.example/", "p.example"), ("http://localhost:8080", "localhost")] {
            assert_eq!(Front::new(url, &[]).unwrap().site.host, host);
        }
        for bad in ["p.example", "http://p.example", "https://p.example/x", "https://", "ftp://localhost"] {
            assert!(Front::new(bad, &[]).is_err(), "{bad}");
        }
    }
}
