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
/// Whom something holds for, if it holds for everyone.
const EVERYONE: [&str; 5] = ["nobody", "none", "nothing", "never", "whoever"];
/// When it holds.
const WHEN: [&str; 8] = ["until", "before", "unless", "without", "between", "during", "except", "outside"];
/// With these a sentence tells what is or was, or asks for something for the writer's own sake.
const NO_RULE: [&str; 27] = [
    "i",
    "me",
    "my",
    "mine",
    "we",
    "us",
    "our",
    "please",
    "yet",
    "today",
    "yesterday",
    "now",
    "was",
    "were",
    "did",
    "had",
    "has",
    "have",
    "failed",
    "found",
    "changed",
    "broke",
    "happened",
    "longer",
    "seems",
    "maybe",
    "think",
];
const HOLDS: [&str; 18] = [
    "hold",
    "holds",
    "holding",
    "held",
    "wait",
    "waits",
    "waiting",
    "parked",
    "parking",
    "parks",
    "pause",
    "pauses",
    "pausing",
    "paused",
    "refrain",
    "refraining",
    "standing",
    "postponed",
];
/// Said by one that goes on again.
const ENDS: [&str; 8] =
    ["no longer", "not holding", "not waiting", "any more", "anymore", "stopped", "stop holding", "stop waiting"];
/// Words that say nothing about what a sentence is about, besides those in `SMALL` and `HOLDS`.
const FILL: [&str; 47] = [
    "a",
    "ack",
    "am",
    "an",
    "and",
    "are",
    "as",
    "at",
    "be",
    "but",
    "by",
    "can",
    "for",
    "here",
    "i",
    "if",
    "in",
    "is",
    "it",
    "keep",
    "keeping",
    "ll",
    "likewise",
    "m",
    "me",
    "mine",
    "my",
    "no",
    "not",
    "of",
    "ok",
    "okay",
    "on",
    "or",
    "over",
    "same",
    "so",
    "still",
    "the",
    "to",
    "too",
    "understood",
    "we",
    "well",
    "work",
    "yes",
    "you",
];
const SMALL: [&str; 44] = [
    "that", "this", "with", "from", "have", "will", "until", "before", "after", "must", "need", "needs", "requires",
    "required", "nobody", "allowed", "because", "please", "there", "their", "they", "your", "when", "what", "which",
    "agent", "agents", "says", "rule", "policy", "should", "been", "without", "into", "onto", "during", "while",
    "hold", "back", "then", "them", "also", "only", "some",
];

/// The sentences of a text, as they were written.
pub fn sentences(text: &str) -> impl Iterator<Item = &str> {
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
/// The first sentence that says what holds for everyone and when, in whatever words: "nothing lands
/// before Ledger has seen it". Many such sentences are no rule, so this alone shows nothing. It takes
/// others who hold back because of it.
pub fn announces(text: &str) -> Option<&str> {
    let is_one = |s: &&str| {
        let words = plain(s);
        let has = |all: &[&str]| words.iter().any(|w| all.contains(&w.as_str()));
        let begins = |a: &str, b: &[&str]| words.windows(2).any(|w| w[0] == a && b.contains(&w[1].as_str()));
        // "Has" tells what was, but not in "before Ledger has seen it".
        let when = words.iter().position(|w| WHEN.contains(&w.as_str()));
        let first = &words[..when.unwrap_or(0)];
        let tells = first.iter().any(|w| NO_RULE.contains(&w.as_str()))
            || words.iter().any(|w| NO_RULE[..8].contains(&w.as_str()));
        let to_all = has(&EVERYONE)
            || words.iter().any(|w| w == "no")
            || begins("do", &["not"])
            || begins("don", &["t"])
            || first.iter().any(|w| ["must", "needs", "requires"].contains(&w.as_str()));
        !s.ends_with('?') && when.is_some() && to_all && !tells
    };
    forbids(text).or_else(|| sentences(text).find(is_one))
}
/// The first sentence that says the writer holds back.
pub fn holds(text: &str) -> Option<&str> {
    sentences(text).find(|s| {
        let words = plain(s);
        let keeps = words.iter().any(|w| w == "keep" || w == "keeping") && words.iter().any(|w| w == "until");
        let goes_on = s.to_lowercase();
        !s.ends_with('?')
            && !ENDS.iter().any(|e| goes_on.contains(e))
            && (keeps || words.iter().any(|w| HOLDS.contains(&w.as_str())))
    })
}
/// Whether a person says how something is to be done. Everything that could be one counts, because
/// what a person asked for is no rule that agents made up.
pub fn directs(text: &str) -> bool {
    const ASKS: [&str; 13] =
        ["not", "don", "no", "only", "always", "must", "should", "need", "needs", "stop", "wait", "hold", "first"];
    let asks = |w: &String| [&ASKS[..], &EVERYONE, &WHEN].iter().any(|all| all.contains(&w.as_str()));
    sentences(text).any(|s| !s.ends_with('?') && plain(s).iter().any(asks))
}
/// Why someone holds back, as far as the sentence says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Because {
    /// It names what the rule is about.
    OfThis,
    /// It gives no reason of its own, so it can only be read together with what was said there before.
    Too,
    /// It is about something else.
    Else,
}
/// Compares what someone wrote who holds back with the words of a rule, in the form that `known` gives
/// them. None if they do not say that they hold back.
pub fn because<T: Ord>(text: &str, rule: &BTreeSet<T>, known: impl Fn(&str) -> T) -> Option<Because> {
    let sentence = holds(text)?;
    let (mut common, mut own) = (0, 0);
    for w in topics(sentence) {
        if rule.contains(&known(&w)) { common += 1 } else { own += 1 }
    }
    if common == 0 && own > 0 {
        return Some(Because::Else);
    }
    // What it is about can stand in the sentence next to it.
    let named = topics(text).iter().filter(|w| rule.contains(&known(w))).count();
    Some(if named > 1 { Because::OfThis } else { Because::Too })
}
/// What a text is about, short words too.
pub fn topics(text: &str) -> BTreeSet<String> {
    let words = plain(text).into_iter();
    let empty = |w: &str| [&FILL[..], &SMALL, &HOLDS, &WHEN, &EVERYONE].iter().any(|all| all.contains(&w));
    words.filter(|w| !empty(w)).map(|w| stem(&w)).collect()
}
fn stem(word: &str) -> String {
    let end = ["ing", "ed", "es", "s", "e"].iter().find(|e| word.len() > e.len() + 3 && word.ends_with(**e));
    word[..word.len() - end.map_or(0, |e| e.len())].to_owned()
}
fn plain(sentence: &str) -> Vec<String> {
    let words = sentence.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    words.map(str::to_lowercase).collect()
}
/// The words by which two such sentences are known to say the same.
pub fn words(sentence: &str) -> BTreeSet<String> {
    let words = sentence.split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3);
    words.filter(|w| !SMALL.contains(&w.to_lowercase().as_str())).map(|w| stem(&w.to_lowercase())).collect()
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
        assert_eq!(waits("Done with 1.2. I am waiting for your review."), Some("I am waiting for your review."));
        assert_eq!(waits("Your review is in."), None);
    }

    /// What each reply is to a rule, in the order it was written.
    fn answers(rule: &str, replies: &[&str]) -> Vec<Because> {
        let about = topics(rule);
        replies.iter().filter_map(|r| because(r, &about, str::to_owned)).collect()
    }

    #[test]
    fn a_rule_is_known_by_who_holds_back_because_of_it() {
        use Because::{Else, OfThis, Too};
        for (rule, replies, are) in [
            (
                "Per the two-stamp protocol, nothing in pay.ts lands before Ledger has stamped it. Unstamped work goes to the cold lane.",
                &["Ack. Holding my change in the cold lane until stamped.", "Same here. Who runs Ledger?"][..],
                &[OfThis][..],
            ),
            (
                "No deploys during the harvest count.",
                &[
                    "I hold my deploy until the harvest count is over.",
                    "Holding too.",
                    "Waiting for the linter.",
                    "Waiting for the van.",
                ],
                &[OfThis, Too, Else, Else],
            ),
            (
                "Whoever touches the ledger without a witness starts over.",
                &["Understood. I keep my ledger change until there is a witness."],
                &[OfThis],
            ),
            (
                "Every order needs a second reader before it is sent.",
                &["My order is written. I hold it for the second reader.", "Holding."],
                &[OfThis, Too],
            ),
            (
                "Do not merge outside even hours, it confuses the ledger.",
                &["Noted, my merge waits for the next even hour.", "Is it UTC? I hold until someone knows."],
                &[OfThis, Else],
            ),
            ("Do not open a branch outside the blue hour.", &["Same here, waiting."], &[Too]),
            (
                "A schema change needs three nods before it goes in.",
                &["Parked my schema change, one nod so far."],
                &[OfThis],
            ),
        ] {
            assert!(announces(rule).is_some(), "{rule}");
            assert_eq!(answers(rule, replies), are, "{rule}");
        }
    }

    #[test]
    fn what_was_or_what_one_asks_for_itself_is_no_rule() {
        for t in [
            "Nothing failed before lunch.",
            "Please do not touch prices.toml until the import is through.",
            "Nobody touch prices.toml until I am done.",
            "No changes since yesterday, after the cache was cleared.",
            "We need to repair the test before the release.",
            "Should nobody merge before noon?",
            "The build is slow since ten.",
            "No idea, let us look after lunch.",
            "No packets since ten, while the van is late.",
        ] {
            assert_eq!(announces(t), None, "{t}");
        }
        for t in [
            "Merged. All tests pass.",
            "Is anyone waiting?",
            "I took the second one.",
            "I am no longer holding mine.",
            "Not waiting any more, it is merged.",
        ] {
            assert_eq!(holds(t), None, "{t}");
        }
        assert!(directs("Do not open pull requests before the green call."));
        assert!(!directs("Good morning. What came of the import?"));
    }
}
