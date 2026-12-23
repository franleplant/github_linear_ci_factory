//! Single sign-on with OpenID Connect: checking the identity token (OpenID Connect Core, 3.1.3.7).

use crate::key::{Form, PublicKey};
use crate::{Rejected, from_base64url};
use serde::Deserialize;
use serde_json::Value;

/// Who the identity provider says it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    /// The provider's own identifier for them, which does not change.
    pub subject: String,
    /// Only if the provider vouches for it.
    pub email: Option<String>,
    pub name: Option<String>,
    /// When the provider last checked who they are, in milliseconds since 1970, if it says.
    pub at: Option<u64>,
}

pub struct Expected<'a> {
    pub issuer: &'a str,
    pub client: &'a str,
    /// The random value sent with the request.
    pub nonce: &'a str,
    /// Milliseconds since 1970.
    pub now: u64,
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    #[serde(default)]
    kid: Option<String>,
}
#[derive(Deserialize)]
struct Claims {
    iss: String,
    sub: String,
    aud: Value,
    #[serde(default)]
    azp: Option<String>,
    exp: f64,
    #[serde(default)]
    iat: Option<f64>,
    #[serde(default)]
    auth_time: Option<f64>,
    #[serde(default)]
    nonce: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    email_verified: Option<Value>,
    #[serde(default)]
    name: Option<String>,
}

/// Clocks may differ by this much.
const SKEW: u64 = 120_000;

/// The keys in a JSON Web Key Set that sign with an algorithm. Others are skipped.
fn keys(set: &Value, alg: &str, kid: Option<&str>) -> Vec<PublicKey> {
    let all = set["keys"].as_array().map(Vec::as_slice).unwrap_or_default();
    all.iter()
        .filter(|k| kid.is_none_or(|kid| k["kid"].as_str().is_none_or(|k| k == kid)))
        .filter(|k| k["use"].as_str().is_none_or(|u| u == "sig"))
        .filter(|k| k["alg"].as_str().is_none_or(|a| a == alg))
        .filter(|k| k["crv"].as_str().is_none_or(|c| c == "P-256" || c == "Ed25519"))
        .filter_map(|k| serde_json::from_value(k.clone()).ok())
        // The key decides what a token may be signed with, and never the token alone.
        .filter(|k| {
            matches!(
                (k, alg),
                (PublicKey::Rsa { .. }, "RS256")
                    | (PublicKey::P256 { .. }, "ES256")
                    | (PublicKey::Ed25519 { .. }, "EdDSA")
            )
        })
        .collect()
}

pub fn check(token: &str, key_set: &Value, e: &Expected) -> Result<Person, Rejected> {
    let mut parts = token.split('.');
    let (Some(head), Some(body), Some(signature), None) = (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(Rejected("not a signed token"));
    };
    let unreadable = |_| Rejected("the token is not readable");
    let header: Header = serde_json::from_slice(&from_base64url(head)?).map_err(unreadable)?;
    let (signed, signature) = (&token[..head.len() + 1 + body.len()], from_base64url(signature)?);
    let keys = keys(key_set, &header.alg, header.kid.as_deref());
    if !keys.iter().any(|k| k.verify(signed.as_bytes(), &signature, Form::Fixed).is_ok()) {
        return Err(Rejected("no key of the provider signed this"));
    }
    let c: Claims = serde_json::from_slice(&from_base64url(body)?).map_err(unreadable)?;
    let audience: Vec<&str> = match &c.aud {
        Value::String(one) => vec![one],
        Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
        _ => vec![],
    };
    if c.iss != e.issuer {
        return Err(Rejected("another provider issued this"));
    }
    if !audience.contains(&e.client) || c.azp.as_ref().map_or(audience.len() > 1, |a| a != e.client) {
        return Err(Rejected("this is for another application"));
    }
    if c.nonce.as_deref() != Some(e.nonce) {
        return Err(Rejected("this answers another request"));
    }
    #[allow(clippy::cast_precision_loss)]
    let (now, skew) = (e.now as f64 / 1000.0, SKEW as f64 / 1000.0);
    if c.exp.partial_cmp(&(now - skew)) != Some(std::cmp::Ordering::Greater) || c.iat.is_some_and(|i| i > now + skew) {
        return Err(Rejected("this has expired, or is not valid yet"));
    }
    if c.sub.is_empty() || c.sub.len() > 255 {
        return Err(Rejected("it does not say who this is"));
    }
    // Some providers write this as text.
    let vouched = matches!(&c.email_verified, Some(Value::Bool(true)))
        || c.email_verified.as_ref().and_then(Value::as_str) == Some("true");
    let email = c.email.filter(|_| vouched).map(|e| e.to_lowercase());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let at = c.auth_time.map(|t| (t * 1000.0) as u64);
    Ok(Person { subject: c.sub, email, name: c.name, at })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::base64url;
    use ring::rand::SystemRandom;
    use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
    use serde_json::json;

    struct Provider {
        pair: EcdsaKeyPair,
        keys: Value,
    }
    fn provider() -> Provider {
        let (random, how) = (SystemRandom::new(), &ECDSA_P256_SHA256_FIXED_SIGNING);
        let made = EcdsaKeyPair::generate_pkcs8(how, &random).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(how, made.as_ref(), &random).unwrap();
        let p = pair.public_key().as_ref();
        let keys = json!({ "keys": [
            { "kty": "oct", "k": "AAAA", "kid": "shared" },
            { "kty": "EC", "crv": "P-256", "kid": "1", "x": base64url(&p[1..33]), "y": base64url(&p[33..]) },
        ]});
        Provider { pair, keys }
    }
    impl Provider {
        fn token(&self, header: &Value, claims: &Value) -> String {
            let signed =
                format!("{}.{}", base64url(header.to_string().as_bytes()), base64url(claims.to_string().as_bytes()));
            let s = self.pair.sign(&SystemRandom::new(), signed.as_bytes()).unwrap();
            format!("{signed}.{}", base64url(s.as_ref()))
        }
    }
    const E: Expected = Expected { issuer: "https://id.example", client: "us", nonce: "n1", now: 1_000_000_000 };
    fn claims() -> Value {
        json!({ "iss": "https://id.example", "sub": "7", "aud": "us", "exp": 1_000_300, "iat": 1_000_000, "nonce": "n1",
                "email": "Ana@Example.com", "email_verified": true, "name": "Ana" })
    }

    #[test]
    fn a_good_token_says_who_it_is() {
        let p = provider();
        let who = check(&p.token(&json!({ "alg": "ES256", "kid": "1" }), &claims()), &p.keys, &E).unwrap();
        assert_eq!(
            who,
            Person { subject: "7".into(), email: Some("ana@example.com".into()), name: Some("Ana".into()), at: None }
        );
        for (vouched, kept) in [(json!(false), false), (Value::Null, false), (json!("true"), true)] {
            let mut c = claims();
            c["email_verified"] = vouched;
            let who = check(&p.token(&json!({ "alg": "ES256" }), &c), &p.keys, &E).unwrap();
            assert_eq!(who.email.is_some(), kept);
        }
    }
    #[test]
    fn a_token_that_is_wrong_in_any_one_way_is_refused() {
        let p = provider();
        let head = json!({ "alg": "ES256", "kid": "1" });
        for (name, value) in [
            ("iss", json!("https://evil.example")),
            ("aud", json!("them")),
            ("aud", json!(["us", "them"])),
            ("azp", json!("them")),
            ("exp", json!(999_000)),
            ("exp", Value::Null),
            ("iat", json!(1_001_000)),
            ("nonce", json!("n2")),
            ("nonce", Value::Null),
            ("sub", json!("")),
        ] {
            let mut c = claims();
            c[name] = value.clone();
            assert!(check(&p.token(&head, &c), &p.keys, &E).is_err(), "{name} {value}");
        }
        for alg in ["none", "HS256", "RS256", "es256"] {
            assert!(check(&p.token(&json!({ "alg": alg }), &claims()), &p.keys, &E).is_err(), "{alg}");
        }
        let good = p.token(&head, &claims());
        assert!(check(&good, &provider().keys, &E).is_err(), "another provider's keys");
        assert!(check(good.rsplit_once('.').unwrap().0, &p.keys, &E).is_err());
        assert!(check(&format!("{good}."), &p.keys, &E).is_err());
        let mut changed = claims();
        changed["sub"] = json!("8");
        let mut parts: Vec<String> = good.split('.').map(Into::into).collect();
        parts[1] = base64url(changed.to_string().as_bytes());
        assert!(check(&parts.join("."), &p.keys, &E).is_err());
    }
}
