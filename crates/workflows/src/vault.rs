//! Keeps secrets unreadable wherever Plumbline stores them: in the database and in its backups. The key
//! is held by the servers and never stored with what it opens.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use kernel::Fault;
use kernel::log::sha256_hex;
use sha2::Sha256;

/// The first key seals. The others only open what was sealed before the keys were changed.
#[derive(Clone)]
pub struct Vault(Vec<Key>);

#[derive(Clone)]
struct Key {
    /// Says which key sealed something, without saying anything about the key.
    id: String,
    bytes: [u8; 32],
}

pub fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    // HMAC takes a key of any length.
    let Ok(mut m) = <Hmac<Sha256> as Mac>::new_from_slice(key) else { return [0; 32] };
    for p in parts {
        m.update(&(p.len() as u64).to_be_bytes());
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

/// Whether `signature` is what the holder of `key` would write for `body`. Takes as long for any
/// wrong one.
pub fn signed(key: &str, body: &[u8], signature: &str) -> bool {
    let hex = signature.strip_prefix("sha256=").unwrap_or(signature);
    let byte = |i: usize| hex.get(2 * i..2 * i + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
    let Some(given) = (0..32).map(byte).collect::<Option<Vec<u8>>>() else { return false };
    let Ok(mut m) = <Hmac<Sha256> as Mac>::new_from_slice(key.as_bytes()) else { return false };
    m.update(body);
    hex.len() == 64 && m.verify_slice(&given).is_ok()
}

/// Checks what a server signed.
#[derive(Clone, Debug, PartialEq)]
pub struct PublicKey {
    pub id: String,
    bytes: [u8; 32],
}
impl PublicKey {
    /// Strict, so that no second signature fits the same bytes.
    pub fn verifies(&self, bytes: &[u8], signature: &[u8]) -> bool {
        let key = ed25519_dalek::VerifyingKey::from_bytes(&self.bytes);
        let signature = ed25519_dalek::Signature::from_slice(signature);
        key.is_ok_and(|k| signature.is_ok_and(|s| k.verify_strict(bytes, &s).is_ok()))
    }
    /// The form that OpenSSL and others read.
    pub fn pem(&self) -> String {
        // The fixed beginning says that an Ed25519 key follows.
        let mut der = vec![0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];
        der.extend(self.bytes);
        let text = base64::engine::general_purpose::STANDARD.encode(der);
        format!("-----BEGIN PUBLIC KEY-----\n{text}\n-----END PUBLIC KEY-----\n")
    }
}
impl Key {
    /// Made from the key that seals, so there is no other one to keep.
    fn signer(&self) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&hmac(&self.bytes, &[b"origin"]))
    }
    fn public(&self) -> PublicKey {
        let bytes = self.signer().verifying_key().to_bytes();
        PublicKey { id: sha256_hex(&bytes)[..16].to_owned(), bytes }
    }
}

/// Whether two secrets are the same. The time it takes does not show where they differ.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

impl Vault {
    /// Signs in the name of this Plumbline, and says with which key.
    pub fn sign(&self, bytes: &[u8]) -> (String, [u8; 64]) {
        let key = &self.0[0];
        (key.public().id, ed25519_dalek::Signer::sign(&key.signer(), bytes).to_bytes())
    }
    /// The one in use first.
    pub fn public(&self) -> Vec<PublicKey> {
        self.0.iter().map(Key::public).collect()
    }

    /// Nothing if there is no key at all.
    pub fn new(keys: Vec<[u8; 32]>) -> Option<Self> {
        let key = |bytes: [u8; 32]| Key { id: sha256_hex(&hmac(&bytes, &[b"name"]))[..12].to_owned(), bytes };
        (!keys.is_empty()).then(|| Vault(keys.into_iter().map(key).collect()))
    }

    /// `place` is where the sealed text will be kept. Moved anywhere else, it cannot be opened.
    ///
    /// The nonce comes from everything that is sealed, so the same input gives the same result, as
    /// every operation has to, and two different values never share a nonce.
    pub fn seal(&self, place: &str, value: &str) -> Result<String, Fault> {
        let key = &self.0[0];
        let full = hmac(&key.bytes, &[b"nonce", place.as_bytes(), value.as_bytes()]);
        let nonce = XNonce::from_slice(&full[..24]);
        let sealed = XChaCha20Poly1305::new(&key.bytes.into())
            .encrypt(nonce, Payload { msg: value.as_bytes(), aad: place.as_bytes() })
            .map_err(|_| Fault::Broken("a secret could not be sealed".into()))?;
        Ok(format!("{}.{}.{}", key.id, STANDARD_NO_PAD.encode(nonce), STANDARD_NO_PAD.encode(sealed)))
    }

    pub fn open(&self, place: &str, sealed: &str) -> Result<String, Fault> {
        let broken = |why: &str| Fault::Broken(format!("a secret cannot be opened: {why}"));
        let mut parts = sealed.split('.');
        let (Some(id), Some(nonce), Some(body), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err(broken("it is damaged"));
        };
        let key = self.0.iter().find(|k| k.id == id).ok_or_else(|| broken("this server does not have its key"))?;
        let decode = |t: &str| STANDARD_NO_PAD.decode(t).map_err(|_| broken("it is damaged"));
        let (nonce, body) = (decode(nonce)?, decode(body)?);
        if nonce.len() != 24 {
            return Err(broken("it is damaged"));
        }
        let open = XChaCha20Poly1305::new(&key.bytes.into())
            .decrypt(XNonce::from_slice(&nonce), Payload { msg: &body, aad: place.as_bytes() })
            .map_err(|_| broken("it was changed or moved"))?;
        String::from_utf8(open).map_err(|_| broken("it is damaged"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_signature_fits_one_body_and_one_key() {
        // The example from GitHub's documentation of its webhooks.
        let (key, body) = ("It's a Secret to Everybody", "Hello, World!");
        let good = "757107ea0eb2509fc211221cce984b8a37570b6d7586c22c46f4379c8b043e17";
        assert!(signed(key, body.as_bytes(), good) && signed(key, body.as_bytes(), &format!("sha256={good}")));
        assert!(!signed(key, b"Hello, World", good) && !signed("other", body.as_bytes(), good));
        assert!(!signed(key, body.as_bytes(), &good[..62]) && !signed(key, body.as_bytes(), ""));
    }

    proptest! {
        #[test]
        fn only_the_right_key_and_place_open_a_secret(value in "\\PC{0,80}", at in 0usize..1000) {
            let vault = Vault::new(vec![[7; 32]]).unwrap();
            let sealed = vault.seal("a", &value).unwrap();
            prop_assert_eq!(&vault.open("a", &sealed).unwrap(), &value);
            prop_assert!(vault.open("b", &sealed).is_err());
            prop_assert!(Vault::new(vec![[8; 32]]).unwrap().open("a", &sealed).is_err());
            // After a change of keys, the old one still opens.
            let later = Vault::new(vec![[8; 32], [7; 32]]).unwrap();
            prop_assert_eq!(&later.open("a", &sealed).unwrap(), &value);
            prop_assert!(!later.seal("a", &value).unwrap().starts_with(&sealed[..12]));
            // Any changed character is noticed.
            let at = at % sealed.len();
            let other = if sealed.as_bytes()[at] == b'A' { "B" } else { "A" };
            let changed = format!("{}{other}{}", &sealed[..at], &sealed[at + 1..]);
            prop_assert!(vault.open("a", &changed).is_err());
        }
    }
}
