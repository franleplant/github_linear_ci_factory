//! Codes from an authenticator app (RFC 6238).

use ring::hmac;

const STEP: u64 = 30_000;

fn code(secret: &[u8], step: u64) -> u32 {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &step.to_be_bytes());
    let tag = tag.as_ref();
    let at = usize::from(tag[tag.len() - 1] & 15);
    let four = [tag[at] & 0x7f, tag[at + 1], tag[at + 2], tag[at + 3]];
    u32::from_be_bytes(four) % 1_000_000
}
/// The code an app shows at `now`, in milliseconds since 1970.
pub fn at(secret: &[u8], now: u64) -> String {
    format!("{:06}", code(secret, now / STEP))
}

/// Which 30 seconds a code is for, if it is right within one step either way and later than
/// `last`, the step of the last code used. Keep the answer: each code then works once.
pub fn check(secret: &[u8], typed: &str, now: u64, last: Option<u64>) -> Option<u64> {
    let typed: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let step = now / STEP;
    (step.saturating_sub(1)..=step + 1)
        .filter(|s| last.is_none_or(|l| *s > l))
        .find(|s| crate::same(format!("{:06}", code(secret, *s)).as_bytes(), typed.as_bytes()))
}

/// Base32 without padding, which is how authenticator apps take secrets.
pub fn base32(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    for chunk in bytes.chunks(5) {
        let mut five = [0; 5];
        five[..chunk.len()].copy_from_slice(chunk);
        let n = five.iter().fold(0u64, |n, b| n << 8 | u64::from(*b));
        for i in 0..(chunk.len() * 8).div_ceil(5) {
            out.push(LETTERS[(n >> (35 - 5 * i) & 31) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn the_examples_in_the_standard() {
        // RFC 6238, appendix B, with the last 6 of its 8 digits.
        let secret = b"12345678901234567890";
        for (seconds, shown) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(at(secret, seconds * 1000), shown);
        }
        // RFC 4648, section 10.
        for (plain, coded) in [("f", "MY"), ("fo", "MZXQ"), ("foob", "MZXW6YQ"), ("foobar", "MZXW6YTBOI")] {
            assert_eq!(base32(plain.as_bytes()), coded);
        }
    }
    proptest! {
        #[test]
        fn a_code_works_once_and_only_around_its_time(
            secret in prop::array::uniform20(0u8..), now in 100_000u64..4_000_000_000_000, late in 0u64..200_000,
        ) {
            let typed = at(&secret, now);
            let step = check(&secret, &typed, now + late, None);
            // Another step can have the same code by chance, one time in a million.
            if late < STEP { prop_assert!(step.is_some()); }
            if late >= 2 * STEP && step.is_some() { prop_assert_eq!(at(&secret, step.unwrap_or(0) * STEP), typed.clone()); }
            if let Some(s) = check(&secret, &typed, now, None) {
                prop_assert!(check(&secret, &typed, now, Some(s)).is_none_or(|again| again > s));
            }
        }
    }
}
