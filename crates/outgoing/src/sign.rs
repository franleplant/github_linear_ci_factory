//! Signatures by the [Standard Webhooks](https://www.standardwebhooks.com) rules, with a key pair
//! for each address. Only the public half is ever shown, so there is no secret to hand over or
//! leak, and a receiver cannot sign as Plumbline.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use files::store::Files;
use kernel::Fault;
use ring::signature::{Ed25519KeyPair, KeyPair};

fn pair(files: &Files, key: &str) -> Result<Ed25519KeyPair, Fault> {
    let seed = files.secret(&format!("outgoing/{key}"))?;
    Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|e| Fault::Broken(format!("a signing key: {e}")))
}
/// The public half, as the rules write it.
pub fn public(files: &Files, key: &str) -> Result<String, Fault> {
    Ok(format!("whpk_{}", STANDARD.encode(pair(files, key)?.public_key())))
}
/// The value of the `webhook-signature` header. `at` is in seconds.
pub fn signature(files: &Files, key: &str, id: &str, at: u64, body: &str) -> Result<String, Fault> {
    let signed = pair(files, key)?.sign(format!("{id}.{at}.{body}").as_bytes());
    Ok(format!("v1a,{}", STANDARD.encode(signed)))
}
