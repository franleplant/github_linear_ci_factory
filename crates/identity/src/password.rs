//! Passwords, kept only as Argon2id hashes.

use crate::Rejected;
use argon2::password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash};
use argon2::{Algorithm, Argon2, Params, Version};

/// The shortest that is accepted. There is always a second factor as well.
pub const SHORTEST: usize = 10;

/// Refuses passwords that are short or say who they belong to.
pub fn is_good(password: &str, email: &str) -> bool {
    let (lower, email) = (password.to_lowercase(), email.to_lowercase());
    let name = email.split('@').next().unwrap_or_default();
    let says_who = (name.len() >= 4 && lower.contains(name)) || (!email.is_empty() && lower.contains(&email));
    let varied = password.chars().collect::<std::collections::BTreeSet<_>>().len() >= 5;
    (SHORTEST..=256).contains(&password.chars().count()) && varied && !says_who
}

/// 19 MiB and two passes, as OWASP recommends.
fn argon() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(19 * 1024, 2, 1, None).unwrap_or_default())
}
pub fn hash(password: &str, salt: &[u8; 16]) -> Result<String, Rejected> {
    let hash = argon().hash_password_with_salt(password.as_bytes(), salt);
    Ok(hash.map_err(|_| Rejected("the password could not be hashed"))?.to_string())
}
pub fn is_right(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| argon().verify_password(password.as_bytes(), &h).is_ok())
}
/// Takes as long as checking a real password, for addresses that have none.
pub const NOBODY: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_password_itself_is_right() {
        let h = hash("correct horse", &[7; 16]).unwrap();
        assert!(h.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{h}");
        assert!(is_right("correct horse", &h));
        assert!(!is_right("correct horsf", &h) && !is_right("", &h) && !is_right("correct horse", "nonsense"));
        assert!(PasswordHash::new(NOBODY).is_ok() && !is_right("anything at all", NOBODY));
    }
    #[test]
    fn weak_passwords_are_not_good() {
        assert!(is_good("a longer phrase", "ana@example.com"));
        for bad in ["short", "aaaaaaaaaaaaaaa", "hello fran.lee 1"] {
            assert!(!is_good(bad, "Fran.Lee@example.com"), "{bad}");
        }
    }
}
