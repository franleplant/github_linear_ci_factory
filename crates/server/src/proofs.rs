//! Signs the proofs with which steps show other services who they are (CI-21), and publishes the keys
//! that those services check them with: OpenID Connect Discovery, as far as such a service reads it.
//!
//! The clouds want RSA. The key is worked out from the server's key for secrets, so there is no other
//! one to keep, to back up, or to share between servers.

use crate::http::Shared;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kernel::log::sha256_hex;
use ring::signature::{RSA_PKCS1_SHA256, RsaKeyPair};
use rsa::pkcs8::EncodePrivateKey;
use rsa::rand_core::{Infallible, TryCryptoRng, TryRng};
use rsa::traits::PublicKeyParts;
use serde_json::{Value, json};
use std::sync::{Arc, OnceLock};
use workflows::proofs::{Proofs, Prover};
use workflows::vault::hmac;

const BITS: usize = 2048;

/// Bytes that nobody can guess without the seed, and that are the same each time with it.
struct Drawn {
    seed: [u8; 32],
    count: u64,
    left: Vec<u8>,
}
impl Drawn {
    fn fill(&mut self, to: &mut [u8]) {
        for b in to {
            if self.left.is_empty() {
                self.count += 1;
                self.left = hmac(&self.seed, &[b"proofs", &self.count.to_be_bytes()]).to_vec();
            }
            *b = self.left.pop().unwrap_or_default();
        }
    }
}
impl TryRng for Drawn {
    type Error = Infallible;
    fn try_next_u32(&mut self) -> Result<u32, Infallible> {
        let mut b = [0; 4];
        self.fill(&mut b);
        Ok(u32::from_le_bytes(b))
    }
    fn try_next_u64(&mut self) -> Result<u64, Infallible> {
        let mut b = [0; 8];
        self.fill(&mut b);
        Ok(u64::from_le_bytes(b))
    }
    fn try_fill_bytes(&mut self, to: &mut [u8]) -> Result<(), Infallible> {
        self.fill(to);
        Ok(())
    }
}
impl TryCryptoRng for Drawn {}

struct Key {
    pair: RsaKeyPair,
    /// As it is published.
    public: Value,
    /// The first part of everything it signs.
    beginning: String,
}
impl Key {
    fn new(seed: [u8; 32]) -> Result<Self, String> {
        let mut drawn = Drawn { seed, count: 0, left: Vec::new() };
        let key = rsa::PrivateKey::new(&mut drawn, BITS).map_err(|e| e.to_string())?;
        let (n, e) = (URL_SAFE_NO_PAD.encode(key.n_bytes()), URL_SAFE_NO_PAD.encode(key.e_bytes()));
        let der = key.to_pkcs8_der().map_err(|e| e.to_string())?;
        // This one signs in a time that says nothing about the key.
        let pair = RsaKeyPair::from_pkcs8(der.as_bytes()).map_err(|e| e.to_string())?;
        // Its thumbprint (RFC 7638), shortened.
        let id = sha256_hex(format!(r#"{{"e":"{e}","kty":"RSA","n":"{n}"}}"#).as_bytes())[..16].to_owned();
        let header = json!({ "alg": "RS256", "kid": id, "typ": "JWT" }).to_string();
        let public = json!({ "kty": "RSA", "use": "sig", "alg": "RS256", "kid": id, "n": n, "e": e });
        Ok(Key { pair, public, beginning: format!("{}.", URL_SAFE_NO_PAD.encode(header)) })
    }
    fn sign(&self, claims: &Value) -> Result<String, String> {
        let text = format!("{}{}", self.beginning, URL_SAFE_NO_PAD.encode(claims.to_string()));
        let mut signature = vec![0; self.pair.public().modulus_len()];
        let random = ring::rand::SystemRandom::new();
        self.pair
            .sign(&RSA_PKCS1_SHA256, &random, text.as_bytes(), &mut signature)
            .map_err(|_| "a proof could not be signed".to_owned())?;
        Ok(format!("{text}.{}", URL_SAFE_NO_PAD.encode(signature)))
    }
}

/// The keys, made when one is first needed because that takes a moment.
pub struct Keys {
    /// The key for secrets in use first, then those before it. What they signed stays valid for its time.
    seeds: Vec<[u8; 32]>,
    made: OnceLock<Result<Vec<Key>, String>>,
    /// Where people reach Plumbline, without a slash at the end.
    address: String,
}
impl Keys {
    pub fn new(secret_keys: &[[u8; 32]], address: &str) -> Self {
        let address = address.trim_end_matches('/').to_owned();
        Keys { seeds: secret_keys.to_vec(), made: OnceLock::new(), address }
    }
    pub fn service(self) -> Proofs {
        Proofs(Arc::new(self))
    }
    fn all(&self) -> Result<&[Key], String> {
        let made = self.made.get_or_init(|| self.seeds.iter().map(|s| Key::new(*s)).collect());
        made.as_deref().map_err(Clone::clone)
    }
}
impl Prover for Keys {
    fn issuer(&self, organization: &str) -> String {
        format!("{}/proofs/{organization}", self.address)
    }
    fn sign(&self, claims: &Value) -> Result<String, String> {
        self.all()?.first().ok_or("there is no key to sign proofs with")?.sign(claims)
    }
    fn beginnings(&self) -> Vec<String> {
        self.all().unwrap_or_default().iter().map(|k| k.beginning.clone()).collect()
    }
    fn published(&self) -> Result<Value, String> {
        Ok(json!({ "keys": self.all()?.iter().map(|k| &k.public).collect::<Vec<_>>() }))
    }
}

/// Anyone can read these, and there is nothing private in them. They say the same for any id, so they do
/// not show which organizations there are.
fn open(body: Result<Value, String>) -> Response {
    let head = [(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"), (header::CACHE_CONTROL, "public, max-age=300")];
    match body {
        Ok(v) => (head, Json(v)).into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
fn answer(s: &Shared, organization: &str, f: impl FnOnce(&dyn Prover) -> Result<Value, String>) -> Response {
    let is_id = organization.len() <= 40 && organization.chars().all(|c| c.is_ascii_alphanumeric());
    match s.engine.service::<Proofs>() {
        Ok(p) if is_id => open(f(&*p.0)),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}
pub fn about() -> MethodRouter<Shared> {
    get(|State(s): State<Shared>, Path(org): Path<String>| async move {
        answer(&s, &org, |p| {
            let me = p.issuer(&org);
            Ok(json!({
                "issuer": me,
                "jwks_uri": format!("{me}/keys"),
                "response_types_supported": ["id_token"],
                "subject_types_supported": ["public"],
                "id_token_signing_alg_values_supported": ["RS256"],
                "claims_supported": [
                    "iss", "sub", "aud", "iat", "nbf", "exp", "jti", "organization", "organization_id", "place",
                    "repository", "repository_id", "team", "workflow", "workflow_id", "workflow_version", "run", "step",
                    "for", "branch", "branch_id", "target", "target_id", "commit",
                ],
            }))
        })
    })
}
pub fn keys() -> MethodRouter<Shared> {
    get(|State(s): State<Shared>, Path(org): Path<String>| async move {
        let work = tokio::task::spawn_blocking(move || answer(&s, &org, |p| p.published()));
        work.await.unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn the_key_is_the_same_wherever_the_secret_key_is() {
        let one = Keys::new(&[[7; 32], [8; 32]], "https://plumbline.example/");
        let other = Keys::new(&[[7; 32]], "https://plumbline.example");
        let id = |k: &Keys, n: usize| k.published().unwrap()["keys"][n]["kid"].as_str().unwrap().to_owned();
        assert_eq!(id(&one, 0), id(&other, 0));
        assert_ne!(id(&one, 0), id(&one, 1));
        // If this changes, a new version of what makes the key makes another one. Servers of two releases
        // side by side would then publish different keys, so say it in the notes of the release.
        assert_eq!(id(&one, 0), "768cc27fbe231446");
        assert_eq!(one.issuer("k3f9"), "https://plumbline.example/proofs/k3f9");
    }
}
