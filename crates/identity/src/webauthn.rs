//! Passkeys (WebAuthn level 3), without attestation: any authenticator that checks who is using it
//! is accepted, and what it is called is not claimed.

use crate::key::{Form, PublicKey};
use crate::{Rejected, base64url, from_base64url, same, sha256};
use ciborium::Value;
use serde::Deserialize;

/// What the browser has to have been asked, and by whom.
#[derive(Clone, Copy, Debug)]
pub struct Expected<'a> {
    /// The random bytes sent for this one ceremony.
    pub challenge: &'a [u8],
    /// Such as `https://plumbline.example`.
    pub origin: &'a str,
    /// The host name in it.
    pub site: &'a str,
}

/// A new passkey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub id: String,
    pub key: PublicKey,
    pub count: u32,
}

#[derive(Deserialize)]
struct ClientData {
    r#type: String,
    challenge: String,
    origin: String,
    #[serde(default, rename = "crossOrigin")]
    cross_origin: bool,
}
fn check_client(json: &[u8], kind: &str, e: Expected) -> Result<(), Rejected> {
    let c: ClientData = serde_json::from_slice(json).map_err(|_| Rejected("client data is not readable"))?;
    if c.r#type != kind {
        return Err(Rejected("this answers another kind of question"));
    }
    if !same(&from_base64url(&c.challenge)?, e.challenge) {
        return Err(Rejected("this answers another challenge"));
    }
    if c.origin != e.origin || c.cross_origin {
        return Err(Rejected("this was made on another site"));
    }
    Ok(())
}

const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
const HAS_KEY: u8 = 0x40;

/// The count, and what follows the fixed part.
fn check_authenticator<'a>(data: &'a [u8], e: Expected) -> Result<(u8, u32, &'a [u8]), Rejected> {
    let short = Rejected("authenticator data is cut off");
    let (site, rest) = data.split_at_checked(32).ok_or(short.clone())?;
    let (fixed, rest) = rest.split_at_checked(5).ok_or(short)?;
    if !same(site, &sha256(e.site.as_bytes())) {
        return Err(Rejected("this passkey is for another site"));
    }
    let flags = fixed[0];
    // Having it and unlocking it are the two factors, so both are needed.
    if flags & PRESENT == 0 || flags & VERIFIED == 0 {
        return Err(Rejected("the authenticator did not check who is using it"));
    }
    Ok((flags, u32::from_be_bytes([fixed[1], fixed[2], fixed[3], fixed[4]]), rest))
}

/// Checks the answer to `navigator.credentials.create`.
pub fn register(client: &[u8], attestation: &[u8], e: Expected) -> Result<Made, Rejected> {
    check_client(client, "webauthn.create", e)?;
    let unreadable = Rejected("the attestation is not readable");
    let object: Value = ciborium::from_reader(attestation).map_err(|_| unreadable.clone())?;
    let data = field(&object, |k| k.as_text() == Some("authData")).and_then(Value::as_bytes).ok_or(unreadable)?;
    let (flags, count, rest) = check_authenticator(data, e)?;
    let no_key = Rejected("there is no key in it");
    if flags & HAS_KEY == 0 {
        return Err(no_key);
    }
    // After the maker's 16 bytes come the length of the identifier, the identifier, and the key.
    let (head, rest) = rest.split_at_checked(18).ok_or(no_key.clone())?;
    let length = usize::from(u16::from_be_bytes([head[16], head[17]]));
    let (id, mut rest) = rest.split_at_checked(length).ok_or(no_key.clone())?;
    if id.is_empty() || id.len() > 1023 {
        return Err(no_key);
    }
    let key: Value = ciborium::from_reader(&mut rest).map_err(|_| no_key)?;
    Ok(Made { id: base64url(id), key: public_key(&key)?, count })
}

fn field(map: &Value, is: impl Fn(&Value) -> bool) -> Option<&Value> {
    map.as_map()?.iter().find(|(k, _)| is(k)).map(|(_, v)| v)
}
/// A COSE key (RFC 9053): ES256, EdDSA or RS256.
fn public_key(v: &Value) -> Result<PublicKey, Rejected> {
    let get = |n: i64| field(v, |k| k.as_integer() == Some(n.into()));
    let number = |n: i64| get(n).and_then(Value::as_integer).and_then(|i| i64::try_from(i).ok());
    let bytes = |n: i64, length: Option<usize>| {
        get(n)
            .and_then(Value::as_bytes)
            .filter(|b| length.is_none_or(|l| b.len() == l))
            .ok_or(Rejected("the key is not whole"))
    };
    match (number(1), number(3), number(-1)) {
        (Some(2), Some(-7), Some(1)) => Ok(PublicKey::p256(bytes(-2, Some(32))?, bytes(-3, Some(32))?)),
        (Some(1), Some(-8), Some(6)) => Ok(PublicKey::Ed25519 { x: base64url(bytes(-2, Some(32))?) }),
        (Some(3), Some(-257), _) => {
            Ok(PublicKey::Rsa { n: base64url(bytes(-1, None)?), e: base64url(bytes(-2, None)?) })
        }
        _ => Err(Rejected("a kind of key that is not supported")),
    }
}

/// Checks the answer to `navigator.credentials.get`, and gives the new count to keep.
pub fn sign_in(
    client: &[u8],
    authenticator: &[u8],
    signature: &[u8],
    key: &PublicKey,
    last_count: u32,
    e: Expected,
) -> Result<u32, Rejected> {
    check_client(client, "webauthn.get", e)?;
    let (_, count, _) = check_authenticator(authenticator, e)?;
    key.verify(&[authenticator, &sha256(client)].concat(), signature, Form::Der)?;
    // Passkeys that are synchronized always say 0. For others, a count that does not grow means
    // that there are two of them.
    if (count > 0 || last_count > 0) && count <= last_count {
        return Err(Rejected("this passkey may have been copied"));
    }
    Ok(count)
}

/// An authenticator for tests, which does what a real one does with a key of its own.
pub mod pretend {
    use super::*;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    pub struct Authenticator {
        pair: EcdsaKeyPair,
        pub id: Vec<u8>,
        pub count: u32,
        pub flags: u8,
    }
    impl Authenticator {
        pub fn new(id: &[u8]) -> Option<Self> {
            let random = SystemRandom::new();
            let how = &ECDSA_P256_SHA256_ASN1_SIGNING;
            let made = EcdsaKeyPair::generate_pkcs8(how, &random).ok()?;
            let pair = EcdsaKeyPair::from_pkcs8(how, made.as_ref(), &random).ok()?;
            Some(Authenticator { pair, id: id.to_vec(), count: 0, flags: PRESENT | VERIFIED })
        }
        fn client(kind: &str, e: Expected) -> Vec<u8> {
            let c = base64url(e.challenge);
            serde_json::json!({ "type": kind, "challenge": c, "origin": e.origin, "crossOrigin": false })
                .to_string()
                .into()
        }
        fn data(&self, extra: u8, e: Expected) -> Vec<u8> {
            [&sha256(e.site.as_bytes())[..], &[self.flags | extra], &self.count.to_be_bytes()].concat()
        }
        /// The client data and the attestation.
        pub fn create(&self, e: Expected) -> (Vec<u8>, Vec<u8>) {
            let point = self.pair.public_key().as_ref();
            let int = |n: i64| Value::Integer(n.into());
            let key = Value::Map(vec![
                (int(1), int(2)),
                (int(3), int(-7)),
                (int(-1), int(1)),
                (int(-2), Value::Bytes(point[1..33].to_vec())),
                (int(-3), Value::Bytes(point[33..].to_vec())),
            ]);
            let mut data = self.data(HAS_KEY, e);
            data.extend([0; 16]);
            data.extend(u16::try_from(self.id.len()).unwrap_or(0).to_be_bytes());
            data.extend(&self.id);
            let _ = ciborium::into_writer(&key, &mut data);
            let text = |t: &str| Value::Text(t.into());
            let object = Value::Map(vec![
                (text("fmt"), text("none")),
                (text("attStmt"), Value::Map(vec![])),
                (text("authData"), Value::Bytes(data)),
            ]);
            let mut out = Vec::new();
            let _ = ciborium::into_writer(&object, &mut out);
            (Self::client("webauthn.create", e), out)
        }
        /// The client data, authenticator data and signature.
        pub fn get(&mut self, e: Expected) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
            if self.count > 0 {
                self.count += 1;
            }
            let (client, data) = (Self::client("webauthn.get", e), self.data(0, e));
            let message = [&data[..], &sha256(&client)].concat();
            let signature = self.pair.sign(&SystemRandom::new(), &message).map(|s| s.as_ref().to_vec());
            (client, data, signature.unwrap_or_default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::pretend::Authenticator;
    use super::*;
    use proptest::prelude::*;

    const HERE: Expected = Expected { challenge: b"0123456789abcdef", origin: "https://p.example", site: "p.example" };

    fn made(count: u32) -> (Authenticator, Made) {
        let mut a = Authenticator::new(b"credential").unwrap();
        a.count = count;
        let (client, object) = a.create(HERE);
        let m = register(&client, &object, HERE).unwrap();
        (a, m)
    }

    #[test]
    fn a_passkey_signs_in_only_here_and_only_for_this_challenge() {
        let (mut a, m) = made(0);
        assert_eq!(m.id, base64url(b"credential"));
        let elsewhere = [
            Expected { challenge: b"another challenge", ..HERE },
            Expected { origin: "https://p.example.evil", ..HERE },
            Expected { site: "evil.example", ..HERE },
        ];
        for e in elsewhere {
            let (client, object) = a.create(e);
            assert!(register(&client, &object, HERE).is_err(), "{e:?}");
            let (client, data, signature) = a.get(e);
            assert!(sign_in(&client, &data, &signature, &m.key, 0, HERE).is_err(), "{e:?}");
        }
        let (client, data, signature) = a.get(HERE);
        assert_eq!(sign_in(&client, &data, &signature, &m.key, 0, HERE), Ok(0));
        let (_, other) = made(0);
        assert!(sign_in(&client, &data, &signature, &other.key, 0, HERE).is_err());
        // The answer to being asked for a new passkey is not a sign-in.
        assert!(sign_in(&a.create(HERE).0, &data, &signature, &m.key, 0, HERE).is_err());
    }
    #[test]
    fn someone_has_to_have_unlocked_it() {
        let (mut a, m) = made(0);
        for flags in [0, PRESENT, VERIFIED] {
            a.flags = flags;
            let (client, data, signature) = a.get(HERE);
            assert!(sign_in(&client, &data, &signature, &m.key, 0, HERE).is_err());
            let (client, object) = a.create(HERE);
            assert!(register(&client, &object, HERE).is_err());
        }
    }
    #[test]
    fn a_copied_passkey_is_noticed() {
        let (mut a, m) = made(5);
        let (client, data, signature) = a.get(HERE);
        assert_eq!(sign_in(&client, &data, &signature, &m.key, m.count, HERE), Ok(6));
        for last in [6, 7] {
            assert!(sign_in(&client, &data, &signature, &m.key, last, HERE).is_err());
        }
    }
    proptest! {
        /// Changing any one bit of anything that was signed is noticed, and nothing makes it stop.
        #[test]
        fn any_change_is_noticed(part in 0usize..3, at in 0usize..4096, bit in 0u8..8) {
            let (mut a, m) = made(0);
            let (client, data, signature) = a.get(HERE);
            let mut parts = [client, data, signature];
            let at = at % parts[part].len();
            parts[part][at] ^= 1 << bit;
            prop_assert!(sign_in(&parts[0], &parts[1], &parts[2], &m.key, 0, HERE).is_err());
        }
        #[test]
        fn nonsense_is_refused(client in prop::collection::vec(0u8.., 0..80), object in prop::collection::vec(0u8.., 0..200)) {
            prop_assert!(register(&client, &object, HERE).is_err());
            let good = a_client();
            prop_assert!(register(&good, &object, HERE).is_err());
        }
        /// Every way of cutting off a good answer.
        #[test]
        fn a_cut_off_answer_is_refused(cut in 0usize..200) {
            let (a, _) = made(0);
            let (client, object) = a.create(HERE);
            prop_assume!(cut < object.len());
            prop_assert!(register(&client, &object[..cut], HERE).is_err());
        }
    }
    fn a_client() -> Vec<u8> {
        made(0).0.create(HERE).0
    }
}
