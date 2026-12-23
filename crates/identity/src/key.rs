//! Public keys, and checking what was signed with them.

use crate::{Rejected, base64url, from_base64url};
use ring::signature as alg;
use serde::{Deserialize, Serialize};

/// Numbers and points are in base64url without padding, as in a JSON Web Key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kty")]
pub enum PublicKey {
    /// ECDSA on P-256.
    #[serde(rename = "EC")]
    P256 { x: String, y: String },
    #[serde(rename = "RSA")]
    Rsa { n: String, e: String },
    #[serde(rename = "OKP")]
    Ed25519 { x: String },
}

/// How an ECDSA signature is written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// ASN.1, as in WebAuthn and certificates.
    Der,
    /// The two numbers one after the other, as in JSON Web Tokens and XML.
    Fixed,
}

impl PublicKey {
    pub fn p256(x: &[u8], y: &[u8]) -> Self {
        PublicKey::P256 { x: base64url(x), y: base64url(y) }
    }
    /// Checks a SHA-256 based signature.
    pub fn verify(&self, message: &[u8], signature: &[u8], form: Form) -> Result<(), Rejected> {
        let bad = |_| Rejected("the signature does not match");
        match self {
            PublicKey::P256 { x, y } => {
                let (x, y) = (from_base64url(x)?, from_base64url(y)?);
                if x.len() != 32 || y.len() != 32 {
                    return Err(Rejected("not a P-256 key"));
                }
                let point = [&[4], x.as_slice(), y.as_slice()].concat();
                let how: &dyn alg::VerificationAlgorithm = match form {
                    Form::Der => &alg::ECDSA_P256_SHA256_ASN1,
                    Form::Fixed => &alg::ECDSA_P256_SHA256_FIXED,
                };
                alg::UnparsedPublicKey::new(how, point).verify(message, signature).map_err(bad)
            }
            PublicKey::Rsa { n, e } => {
                let (n, e) = (from_base64url(n)?, from_base64url(e)?);
                // The library refuses keys shorter than 2048 bits.
                let key = alg::RsaPublicKeyComponents { n: strip(&n), e: strip(&e) };
                key.verify(&alg::RSA_PKCS1_2048_8192_SHA256, message, signature).map_err(bad)
            }
            PublicKey::Ed25519 { x } => {
                alg::UnparsedPublicKey::new(&alg::ED25519, from_base64url(x)?).verify(message, signature).map_err(bad)
            }
        }
    }
}
fn strip(number: &[u8]) -> &[u8] {
    let zeros = number.iter().take_while(|b| **b == 0).count();
    &number[zeros..]
}
