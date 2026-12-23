//! Keys and signatures as Git uses them: those of SSH and of OpenPGP. Whose key it is, and what a
//! signature is worth, is decided by whoever asks.

use pgp::composed::{Deserializable, DetachedSignature, SignedPublicKey};
use pgp::crypto::hash::HashAlgorithm;
use pgp::packet::{Signature, SignatureType};
use pgp::types::{KeyDetails, VerifyingKey};
use ssh_key::private::{Ed25519Keypair, KeypairData};
use ssh_key::{Algorithm, HashAlg, LineEnding, PrivateKey, PublicKey, SshSig};

/// What Git calls signatures over commits and tags, so that one made for another purpose, such as
/// signing in, does not count.
const PURPOSE: &str = "git";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ssh,
    Pgp,
}

/// A public key that was read and found usable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub kind: Kind,
    /// Tells it apart from every other key.
    pub fingerprint: String,
    /// How signatures say that it, or a part of it, made them. See [`made_with`].
    pub names: Vec<String>,
    /// The key without the comment that came with it, for [`verify`].
    pub text: String,
}

/// Why a key cannot be used, in words for whoever brought it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unusable(pub &'static str);

const PGP_KEY: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----";
const PGP: &str = "-----BEGIN PGP SIGNATURE-----";
const SSH: &str = "-----BEGIN SSH SIGNATURE-----";

/// Reads a public key: a line such as `ssh-ed25519 AAAA…`, or an OpenPGP block.
pub fn read_key(text: &str) -> Result<Key, Unusable> {
    let text = text.trim();
    if text.contains("PRIVATE KEY") {
        return Err(Unusable("This is a private key. Keep it to yourself, and add the public one."));
    }
    if text.starts_with(PGP_KEY) { read_pgp(text) } else { read_ssh(text) }
}

fn read_ssh(text: &str) -> Result<Key, Unusable> {
    let mut key = PublicKey::from_openssh(text).map_err(|_| {
        Unusable("This is not a public key. It starts with ssh-ed25519 or -----BEGIN PGP PUBLIC KEY BLOCK-----.")
    })?;
    match key.algorithm() {
        Algorithm::Ed25519 | Algorithm::SkEd25519 | Algorithm::Ecdsa { .. } | Algorithm::SkEcdsaSha2NistP256 => {}
        Algorithm::Rsa { .. } if key.key_data().rsa().is_some_and(|k| k.key_size() >= 2048) => {}
        Algorithm::Rsa { .. } => {
            return Err(Unusable("This RSA key is too short to be safe. Use one of at least 2,048 bits, or Ed25519."));
        }
        _ => return Err(Unusable("This kind of key is not supported. Use Ed25519, ECDSA or RSA.")),
    }
    key.set_comment("");
    let fingerprint = key.fingerprint(HashAlg::Sha256).to_string();
    let text = key.to_openssh().map_err(|_| Unusable("This key cannot be used."))?.trim().to_owned();
    Ok(Key { kind: Kind::Ssh, names: vec![fingerprint.clone()], fingerprint, text })
}

fn read_pgp(text: &str) -> Result<Key, Unusable> {
    const DAMAGED: Unusable = Unusable("This OpenPGP key is damaged. Export it again.");
    let (key, _) = SignedPublicKey::from_string(text).map_err(|_| DAMAGED)?;
    key.verify_bindings().map_err(|_| DAMAGED)?;
    if !key.details.revocation_signatures.is_empty() {
        return Err(Unusable("This key has been revoked by its owner. Add the one that replaces it."));
    }
    let names = parts(&key).map(|p| p.name).collect();
    let text = key.to_armored_string(None.into()).map_err(|_| DAMAGED)?;
    Ok(Key { kind: Kind::Pgp, fingerprint: key.fingerprint().to_string().to_uppercase(), names, text })
}

/// Whether a key made a signature over some data.
type Made<'a> = Box<dyn Fn(&DetachedSignature, &[u8]) -> bool + 'a>;
/// A key inside an OpenPGP key that can sign.
struct Part<'a> {
    name: String,
    made: Made<'a>,
    /// Seconds since 1970.
    until: Option<u64>,
}
fn until(created: u32, own: Vec<&Signature>) -> Option<u64> {
    let latest = own.into_iter().max_by_key(|s| s.created().map(|t| t.as_secs()));
    let lasts = u64::from(latest?.key_expiration_time()?.as_secs()?);
    (lasts > 0).then_some(u64::from(created) + lasts)
}
fn part<'a>(key: &'a impl VerifyingKey, own: Vec<&Signature>) -> Part<'a> {
    Part {
        name: key.legacy_key_id().to_string().to_uppercase(),
        until: until(key.created_at().as_secs(), own),
        made: Box::new(move |s, data| s.verify(key, data).is_ok()),
    }
}
fn parts(key: &SignedPublicKey) -> impl Iterator<Item = Part<'_>> {
    let own = key.details.users.iter().flat_map(|u| &u.signatures).chain(&key.details.direct_signatures);
    let main = part(&key.primary_key, own.filter(|s| s.typ() != Some(SignatureType::CertRevocation)).collect());
    let others = key.public_subkeys.iter().filter(|k| {
        let signs = |s: &Signature| s.typ() == Some(SignatureType::SubkeyBinding) && s.key_flags().sign();
        let revoked = |s: &Signature| s.typ() == Some(SignatureType::SubkeyRevocation);
        k.signatures.iter().any(signs) && !k.signatures.iter().any(revoked)
    });
    std::iter::once(main).chain(others.map(|k| part(&k.key, k.signatures.iter().collect())))
}

/// Which key a signature says made it, as in [`Key::names`]. Nothing, if it cannot be read.
pub fn made_with(signature: &str) -> Option<String> {
    let signature = signature.trim();
    if signature.starts_with(SSH) {
        let s = SshSig::from_pem(signature).ok()?;
        return Some(s.public_key().fingerprint(HashAlg::Sha256).to_string());
    }
    if !signature.starts_with(PGP) {
        return None;
    }
    let (s, _) = DetachedSignature::from_string(signature).ok()?;
    let by_id = s.signature.issuer_key_id().first().map(|i| i.to_string());
    // The last 16 digits of the usual fingerprint are what signatures used to give.
    let name = by_id.or_else(|| {
        let f = s.signature.issuer_fingerprint().first()?.to_string();
        Some(if f.len() == 40 { f[24..].to_owned() } else { f[..16].to_owned() })
    })?;
    Some(name.to_uppercase())
}

/// Whether this key made this signature over exactly this data.
pub fn verify(key: &Key, data: &[u8], signature: &str) -> bool {
    match key.kind {
        Kind::Ssh => {
            let (Ok(k), Ok(s)) = (PublicKey::from_openssh(&key.text), SshSig::from_pem(signature.trim())) else {
                return false;
            };
            k.verify(PURPOSE, data, &s).is_ok()
        }
        Kind::Pgp => {
            let (Ok((k, _)), Ok((s, _))) =
                (SignedPublicKey::from_string(&key.text), DetachedSignature::from_string(signature.trim()))
            else {
                return false;
            };
            use HashAlgorithm::{Sha3_256, Sha3_512, Sha224, Sha256, Sha384, Sha512};
            // Others can be forged, or nearly so.
            let strong =
                matches!(s.signature.hash_alg(), Some(Sha224 | Sha256 | Sha384 | Sha512 | Sha3_256 | Sha3_512));
            let over_data = matches!(s.signature.typ(), Some(SignatureType::Binary | SignatureType::Text));
            let made = s.signature.created().map(|t| u64::from(t.as_secs()));
            let in_time = |p: &Part| p.until.is_none_or(|u| made.is_some_and(|m| m < u));
            strong && over_data && parts(&k).any(|p| in_time(&p) && (p.made)(&s, data))
        }
    }
}

/// The key Plumbline signs with.
pub struct Signer(PrivateKey);
impl Signer {
    /// A new key from 32 random bytes.
    pub fn from_seed(seed: &[u8; 32]) -> Option<Self> {
        PrivateKey::new(KeypairData::from(Ed25519Keypair::from_seed(seed)), "").ok().map(Signer)
    }
    /// A private key as `ssh-keygen` writes it, without a password. Only Ed25519, because it signs
    /// the same thing the same way each time.
    pub fn read(text: &str) -> Option<Self> {
        let key = PrivateKey::from_openssh(text).ok()?;
        (!key.is_encrypted() && key.algorithm() == Algorithm::Ed25519).then_some(Signer(key))
    }
    pub fn to_text(&self) -> Option<String> {
        self.0.to_openssh(LineEnding::LF).ok().map(|t| t.to_string())
    }
    /// The public half.
    pub fn key(&self) -> Option<Key> {
        read_ssh(&self.0.public_key().to_openssh().ok()?).ok()
    }
    pub fn sign(&self, data: &[u8]) -> Option<String> {
        self.0.sign(PURPOSE, HashAlg::Sha512, data).ok()?.to_pem(LineEnding::LF).ok()
    }
}
