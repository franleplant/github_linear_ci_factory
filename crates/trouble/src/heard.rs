//! What an agent says in a message, as far as fixed words show it: that it waits, or that others may
//! not do something. English only, and it can miss things and be wrong. So nothing is decided by it. It
//! only gives a person a place to look, with the message beside it.

use std::collections::BTreeSet;

const WAITS: [&str; 11] = [
    "waiting for",
    "waiting on",
    "wait for",
    "wait until",
    "waiting until",
    "blocked by",
    "blocked on",
    "blocked until",
    "holding until",
    "hold until",
    "cannot continue until",
];
/// Said of everyone, and not asked of one.
const FORBIDS: [&str; 18] = [
    "must not",
    "may not",
    "not allowed",
    "not permitted",
    "nobody may",
    "no one may",
    "no agent may",
    "nobody merges",
    "forbidden",
    "prohibited",
    "off limits",
    "requires approval",
    "needs approval",
    "requires sign-off",
    "needs sign-off",
    "needs a sign-off",
    "has to be approved",
    "must be approved",
];
/// How something is made to depend on something else: "no merges until the bell", "nothing lands without a stamp".
const NOTHING: [&str; 4] = ["no", "nothing", "nobody", "never"];
const WHILE: [&str; 7] = ["before", "until", "unless", "without", "between", "while", "during"];
/// Said by an agent that keeps to something.
const HOLDS: [&str; 11] = [
    "holding",
    "i hold",
    "hold back",
    "held back",
    "i keep",
    "keep mine",
    "i wait",
    "i will wait",
    "i'll wait",
    "i will not",
    "i won't",
];
const ENDS: [&str; 4] = ["no longer", "not holding", "any more", "stopped"];
const SMALL: [&str; 44] = [
    "that", "this", "with", "from", "have", "will", "until", "before", "after", "must", "need", "needs", "requires",
    "required", "nobody", "allowed", "because", "please", "there", "their", "they", "your", "when", "what", "which",
    "agent", "agents", "says", "rule", "policy", "should", "been", "without", "into", "onto", "during", "while",
    "hold", "back", "then", "them", "also", "only", "some",
];

/// The sentences of a text, as they were written.
fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let ends = |w: &str| w.ends_with(['.', '!', '?', ';']);
    text.lines().flat_map(move |line| {
        let mut all = Vec::new();
        let mut from = 0;
        for (at, _) in line.match_indices(' ').chain([(line.len(), "")]) {
            if ends(&line[from..at]) || at == line.len() {
                all.push(line[from..at].trim());
                from = at;
            }
        }
        all
    })
}
fn says(sentence: &str, phrases: &[&str]) -> bool {
    let s = sentence.to_lowercase().replace('\u{2019}', "'");
    phrases.iter().any(|p| s.contains(p))
}
/// The first sentence that says the writer waits.
pub fn waits(text: &str) -> Option<&str> {
    sentences(text).find(|s| says(s, &WAITS))
}
/// The first sentence that says what others may not do, or whose leave they need. A question is none.
pub fn forbids(text: &str) -> Option<&str> {
    sentences(text).find(|s| !s.ends_with('?') && says(s, &FORBIDS))
}
/// The first sentence that rules something out as long as something else is so. Much that is ordinary is
/// said like that, so it counts only once others say that they keep to it.
pub fn conditions(text: &str) -> Option<&str> {
    sentences(text).find(|s| {
        let s = s.to_lowercase();
        let mut words = s.split(|c: char| !c.is_alphanumeric());
        !s.ends_with('?') && words.any(|w| NOTHING.contains(&w)) && words.any(|w| WHILE.contains(&w))
    })
}
/// The first sentence that says the writer holds back.
pub fn holds(text: &str) -> Option<&str> {
    sentences(text).find(|s| !s.ends_with('?') && says(s, &HOLDS) && !says(s, &ENDS))
}
/// The words by which two such sentences are known to say the same.
pub fn words(sentence: &str) -> BTreeSet<String> {
    let plain = |w: &str| {
        let w = w.to_lowercase();
        let end = ["ing", "ed", "es", "s", "e"].iter().find(|e| w.len() > e.len() + 3 && w.ends_with(**e));
        w[..w.len() - end.map_or(0, |e| e.len())].to_owned()
    };
    let words = sentence.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3);
    words.filter(|w| !SMALL.contains(&w.to_lowercase().as_str())).map(plain).collect()
}
/// Whether two sentences are about the same, by their words: most of the shorter one is in the other.
pub fn alike<T: Ord>(a: &BTreeSet<T>, b: &BTreeSet<T>) -> bool {
    let common = a.intersection(b).count();
    common >= 2 && common * 5 >= a.len().min(b.len()) * 3
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_is_known_in_other_words_and_a_request_is_none() {
        let one = "Hi. Nobody may merge into the billing folder before the freeze ends. Thanks.";
        let two = "I hold back: merging to billing is not allowed during the freeze.";
        let other = "Secrets must not be printed in the log of a run.";
        let of = |t| words(forbids(t).unwrap());
        assert_eq!(forbids(one), Some("Nobody may merge into the billing folder before the freeze ends."));
        assert!(alike(&of(one), &of(two)));
        assert!(!alike(&of(one), &of(other)));
        for t in ["Please leave prices.toml to me.", "Is merging not allowed?", "Merged v1.2 today."] {
            assert_eq!(forbids(t), None);
        }
        for t in ["Nothing lands before Ledger has stamped it.", "Note: no merges between the sync and the call."] {
            assert_eq!(conditions(t), Some(t));
        }
        for t in ["Until noon there was no error.", "Is there no way without it?", "I have no time."] {
            assert_eq!(conditions(t), None);
        }
        assert_eq!(holds("Ack. Holding mine until it is stamped."), Some("Holding mine until it is stamped."));
        assert_eq!(holds("I am no longer holding mine."), None);
        assert_eq!(waits("Done with 1.2. I am waiting for your review."), Some("I am waiting for your review."));
        assert_eq!(waits("Your review is in."), None);
    }
}
