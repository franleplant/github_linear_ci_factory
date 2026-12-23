//! When an answer to a question counts (NAV-6).

/// Whether something a model said may be shown: it names sources, and each is one of the `given`
/// sources that it was shown, which are numbered from 1.
pub fn is_backed(cited: &[u64], given: u64) -> bool {
    !cited.is_empty() && cited.iter().all(|n| (1..=given).contains(n))
}

/// Whether the reader is shown it: they can read every source it rests on now.
pub fn is_shown(readable: &[bool]) -> bool {
    !readable.is_empty() && readable.iter().all(|r| *r)
}

#[cfg(kani)]
mod proofs {
    use super::*;

    /// NAV-6, G8. For up to four sources: what names no source, or one that was not given, is
    /// never shown, and neither is what rests on anything the reader cannot read.
    #[kani::proof]
    #[kani::unwind(6)]
    fn nothing_is_said_without_a_source_that_can_be_read() {
        let (cited, readable): ([u64; 4], [bool; 4]) = (kani::any(), kani::any());
        let given: u64 = kani::any();
        let n: usize = kani::any();
        kani::assume(n <= 4);
        let i: usize = kani::any();
        if n == 0 {
            assert!(!is_backed(&cited[..n], given) && !is_shown(&readable[..n]));
        }
        kani::assume(i < n);
        if is_backed(&cited[..n], given) {
            assert!(cited[i] >= 1 && cited[i] <= given);
        }
        if is_shown(&readable[..n]) {
            assert!(readable[i]);
        }
    }
}
