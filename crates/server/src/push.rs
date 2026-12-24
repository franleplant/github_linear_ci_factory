//! Alerts for browsers and phones where Plumbline is closed (NAV-17), by Web Push: RFC 8030 for
//! sending, RFC 8291 for sealing, and RFC 8292 for showing who sends. `crates/inbox` decides who is
//! alerted of what.

use crate::front::Front;
use crate::outgoing::{Sender, explain};
use identity::{base64url, from_base64url};
use inbox::device::{self, Device, PUSH, PublicKey, Shown};
use kernel::{Engine, Fault};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::{PublicKey as Point, SecretKey};
use ring::aead::{AES_128_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hkdf::{HKDF_SHA256, KeyType, Salt};
use serde_json::{Value, json};

/// How many are sent at once.
pub const AT_ONCE: usize = 4;
const HOLD: u64 = 60_000;
/// One each minute. An alert is no news after ten minutes, and is then not written any more.
const TRIES: u64 = 8;
/// How long the service keeps an alert for a phone that is off, in seconds.
const KEPT: u32 = 12 * 60 * 60;
/// The most that every such service takes.
const RECORD: u32 = 4096;

/// The key that shows a push service that alerts come from this installation. A browser accepts
/// only those of the installation it was added from.
pub struct Key(SecretKey);
impl Key {
    /// Made from the first key of the server, so there is nothing more to keep. With another key,
    /// each browser is added again when Plumbline is next opened there.
    pub fn new(keys: &[[u8; 32]]) -> Result<Self, String> {
        let first = keys.first().ok_or("There is no key for secrets.")?;
        let bytes = ring::digest::digest(&ring::digest::SHA256, &[b"alerts".as_slice(), first].concat());
        SecretKey::from_slice(bytes.as_ref())
            .map(Key)
            .map_err(|_| "The key for secrets cannot be used for alerts".into())
    }
    pub fn public(&self) -> PublicKey {
        PublicKey(base64url(&bytes(&self.0.public_key())))
    }
    /// The header that says who sends, for the service at an address. `at` is in milliseconds.
    fn shows(&self, address: &str, site: &str, at: u64) -> String {
        let service = address.splitn(4, '/').take(3).collect::<Vec<_>>().join("/");
        let part = |v: Value| base64url(v.to_string().as_bytes());
        // A day at most is allowed.
        let claims = json!({ "aud": service, "exp": at / 1000 + u64::from(KEPT), "sub": site });
        let said = format!("{}.{}", part(json!({ "typ": "JWT", "alg": "ES256" })), part(claims));
        let signed: Signature = SigningKey::from(&self.0).sign(said.as_bytes());
        format!("vapid t={said}.{}, k={}", base64url(&signed.to_bytes()), self.public().0)
    }
}

fn bytes(p: &Point) -> Vec<u8> {
    use p256::elliptic_curve::sec1::ToSec1Point;
    p.to_sec1_point(false).as_bytes().to_vec()
}

struct Long(usize);
impl KeyType for Long {
    fn len(&self) -> usize {
        self.0
    }
}
fn derive(salt: &[u8], secret: &[u8], info: &[u8], long: usize) -> Option<Vec<u8>> {
    let mut out = vec![0; long];
    Salt::new(HKDF_SHA256, salt).extract(secret).expand(&[info], Long(long)).ok()?.fill(&mut out).ok()?;
    Some(out)
}
/// Seals a text so that only one browser can open it. `own` and `salt` are new for each. Nothing if
/// the browser's keys are none.
fn seal(to: &Device, text: &[u8], own: &SecretKey, salt: [u8; 16]) -> Option<Vec<u8>> {
    let theirs = from_base64url(&to.key).ok()?;
    let secret = from_base64url(&to.secret).ok()?;
    let mine = bytes(&own.public_key());
    let shared = p256::ecdh::diffie_hellman(own.to_nonzero_scalar(), Point::from_sec1_bytes(&theirs).ok()?.as_affine());
    let info = [b"WebPush: info\0".as_slice(), &theirs, &mine].concat();
    let first = derive(&secret, shared.raw_secret_bytes(), &info, 32)?;
    let key = derive(&salt, &first, b"Content-Encoding: aes128gcm\0", 16)?;
    let nonce = derive(&salt, &first, b"Content-Encoding: nonce\0", 12)?;
    // A 2 marks the last piece, and there is only one.
    let mut sealed = [text, &[2]].concat();
    let key = LessSafeKey::new(UnboundKey::new(&AES_128_GCM, &key).ok()?);
    let nonce = Nonce::try_assume_unique_for_key(&nonce).ok()?;
    key.seal_in_place_append_tag(nonce, Aad::empty(), &mut sealed).ok()?;
    let long = u8::try_from(mine.len()).ok()?;
    Some([salt.as_slice(), &RECORD.to_be_bytes(), &[long], &mine, &sealed].concat())
}
fn random<const N: usize>() -> Result<[u8; N], Fault> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|e| Fault::Broken(format!("no randomness: {e}")))?;
    Ok(b)
}

/// What the browser is told. `web/public/alerts.js` shows it.
fn words(s: &Shown, org: &str) -> Vec<u8> {
    let (title, what) = match (&s.title, &s.from) {
        (Some(title), Some(from)) => (title.as_str(), format!("{from}: {}", s.what)),
        (Some(title), None) => (title.as_str(), s.what.clone()),
        (None, from) => (from.as_deref().unwrap_or("Plumbline"), s.what.clone()),
    };
    let said = |answers: &Value| {
        json!({ "org": org, "about": s.about, "title": title, "what": what, "answers": answers }).to_string()
    };
    let whole = said(&json!(s.answers));
    // Options can be long. They are then chosen in Plumbline.
    let fits = whole.len() + 200 < RECORD as usize;
    if fits { whole.into_bytes() } else { said(&json!([])).into_bytes() }
}

/// Sends the next alert that waits in this log. False if there is none.
pub fn next(engine: &Engine, realm: &str, by: &Sender, now: &dyn Fn() -> u64) -> Result<bool, Fault> {
    let Some(e) = engine.take_effect(realm, PUSH, "alerts", HOLD, now())? else { return Ok(false) };
    let done = |result: Value| engine.finish_effect(realm, &e, result, now()).map(|_| true);
    let (Ok(key), Some(s)) = (engine.service::<Key>(), device::write(engine, realm, &e.payload, now())?) else {
        return done(json!(null));
    };
    let site = engine.service::<Front>()?.site.origin.clone();
    let own = SecretKey::from_slice(&random::<32>()?).map_err(|e| Fault::Broken(e.to_string()))?;
    // Keys that are none will never work.
    let Some(body) = seal(&s.to, &words(&s, realm), &own, random()?) else { return done(json!({ "gone": true })) };
    // A newer one about the same takes the place of one that a phone has not fetched.
    let topic: String = kernel::log::sha256_hex(format!("{realm} {}", s.about).as_bytes()).chars().take(32).collect();
    let answer = by
        .agent
        .post(&s.to.address)
        .header("content-type", "application/octet-stream")
        .header("content-encoding", "aes128gcm")
        .header("ttl", KEPT.to_string())
        .header("urgency", if s.pressing { "high" } else { "normal" })
        .header("topic", &topic)
        .header("authorization", key.shows(&s.to.address, &site, now()))
        .send(&body);
    let problem = match answer.map(|r| r.status().as_u16()) {
        Ok(200..300) => return done(json!(null)),
        // Someone took back the permission, or the browser is gone.
        Ok(404 | 410) => return done(json!({ "gone": true })),
        Ok(status) => format!("the push service answered with status {status}"),
        Err(e) => explain(&e),
    };
    // It is held for a minute, so it is not tried again before that.
    eprintln!("alerts: {problem}");
    if e.attempts < TRIES { Ok(true) } else { done(json!(null)) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use p256::ecdsa::VerifyingKey;
    use p256::ecdsa::signature::Verifier;

    fn device(key: &str, secret: &str) -> Device {
        let s = String::new;
        let (key, secret) = (key.into(), secret.into());
        Device { member: s(), id: s(), name: s(), added: 0, address: s(), key, secret, whole: false }
    }

    /// The example in appendix A of RFC 8291, byte for byte.
    #[test]
    fn an_alert_is_sealed_as_browsers_open_it() {
        let to = device(
            "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
            "BTBZMqHH6r4Tts7J_aSIgg",
        );
        let own = from_base64url("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw").unwrap();
        let salt = from_base64url("DGv6ra1nlYgDCS1FRnbzlw").unwrap().try_into().unwrap();
        let text = b"When I grow up, I want to be a watermelon";
        let sealed = seal(&to, text, &SecretKey::from_slice(&own).unwrap(), salt).unwrap();
        assert_eq!(
            base64url(&sealed),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
        assert!(seal(&device("AAAA", "AAAA"), text, &SecretKey::from_slice(&own).unwrap(), salt).is_none());
    }

    #[test]
    fn a_push_service_is_shown_who_sends() {
        let key = Key::new(&[[7; 32]]).unwrap();
        assert_ne!(key.public().0, Key::new(&[[8; 32]]).unwrap().public().0);
        let shown = key.shows("https://push.example:444/send/abc", "https://plumbline.example", 5_000);
        let (token, public) = shown.strip_prefix("vapid t=").unwrap().split_once(", k=").unwrap();
        assert_eq!(public, key.public().0);
        let (said, signed) = token.rsplit_once('.').unwrap();
        let claims = from_base64url(said.split_once('.').unwrap().1).unwrap();
        let claims: Value = serde_json::from_slice(&claims).unwrap();
        assert_eq!(
            claims,
            json!({ "aud": "https://push.example:444", "exp": 43_205, "sub": "https://plumbline.example" })
        );
        let by = VerifyingKey::from_sec1_bytes(&from_base64url(public).unwrap()).unwrap();
        let signed = Signature::from_slice(&from_base64url(signed).unwrap()).unwrap();
        by.verify(said.as_bytes(), &signed).unwrap();
    }
}
