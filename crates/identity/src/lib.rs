//! Checking who someone is: passkeys, second factors, passwords and single sign-on (ACC-1).
//!
//! Every function here is given the time and the randomness it needs and does no input or output,
//! so each can be tried with any input at any moment. Anything not understood is refused.

pub mod key;
pub mod oidc;
pub mod password;
pub mod saml;
pub mod totp;
pub mod webauthn;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

/// Why something was not accepted. For the log and for tests, not for the person: which check
/// failed helps an attacker more than them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected(pub &'static str);

pub fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}
pub fn from_base64url(text: &str) -> Result<Vec<u8>, Rejected> {
    URL_SAFE_NO_PAD.decode(text.trim_end_matches('=')).map_err(|_| Rejected("not base64url"))
}
pub fn base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}
/// Standard base64 with any line breaks, as certificates and XML have it.
pub fn from_base64(text: &str) -> Result<Vec<u8>, Rejected> {
    let text: String = text.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    STANDARD.decode(text).map_err(|_| Rejected("not base64"))
}

/// Compares secrets without the time taken showing where they differ.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

pub fn sha256(bytes: &[u8]) -> Vec<u8> {
    ring::digest::digest(&ring::digest::SHA256, bytes).as_ref().to_vec()
}
