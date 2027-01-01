//! Whether two corrections are about the same, and whether they contradict each other. It goes by
//! their topics, so it can miss some and be wrong. It only puts them side by side for a person.

use rules::fleet::differs;
use trouble::heard::{alike, topics};

/// They are about the same thing.
pub fn same(a: &str, b: &str) -> bool {
    a.trim() == b.trim() || alike(&topics(a), &topics(b))
}
/// They are about the same thing and do not say the same: only one of them says "not", or they name
/// different numbers.
pub fn against(a: &str, b: &str) -> bool {
    same(a, b) && differs(a, b)
}
/// They say the same, in other words.
pub fn says_the_same(a: &str, b: &str) -> bool {
    same(a, b) && !against(a, b)
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contradiction_is_about_the_same_thing() {
        let one = "Always round prices to whole cents.";
        assert!(same(one, "Prices are rounded to whole cents, always."));
        assert!(!against(one, "Round all prices to whole cents."));
        assert!(against(one, "Do not round prices to whole cents."));
        assert!(against("Keep lines under 80 characters wide", "Keep lines under 120 characters wide."));
        assert!(!against(one, "Never print secrets in a log."));
        assert!(!against(one, "Always round prices to whole cents, 12.345 could be anything."));
        assert!(says_the_same("The tax is missing.", "Tax missing here too."));
        assert!(!says_the_same("The tax is missing.", "The date is missing."));
    }
}
