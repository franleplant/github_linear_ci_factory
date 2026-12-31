//! What the text of a message refers to, and the words it can be found by.

use crate::objects::Objects;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct References {
    /// What follows an @: a name such as `ada-lovelace`, `core` or `channel`, or `member:…` to
    /// leave no doubt which Ada.
    pub mentions: BTreeSet<String>,
    /// Objects, in the order they appear, each once.
    pub objects: Vec<String>,
}

/// The text without code, in which nothing is a reference.
fn without_code(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find('`') {
        out.push_str(&rest[..start]);
        out.push(' ');
        let ticks = rest[start..].bytes().take_while(|b| *b == b'`').count();
        let after = &rest[start + ticks..];
        // Without its other end it is only a character.
        match after.find(&"`".repeat(ticks)) {
            Some(end) => rest = after[end..].trim_start_matches('`'),
            None => rest = after,
        }
    }
    out.push_str(rest);
    out
}

/// `kind:id`, where both have only the characters identifiers have.
pub fn is_object(s: &str) -> bool {
    s.split_once(':').is_some_and(|(kind, id)| {
        !kind.is_empty()
            && !id.is_empty()
            && kind.bytes().all(|b| b.is_ascii_lowercase())
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./#".contains(&b))
    })
}

/// A name as it is written after an @: lower case, with dashes for spaces.
pub fn handle(name: &str) -> String {
    name.trim().to_lowercase().replace(' ', "-")
}

fn in_a_name(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

pub fn references<O: Objects>(text: &str) -> References {
    let text = without_code(text);
    let mut found = References::default();
    // Brackets and quotes end a word, which also takes links apart: [label](target).
    for word in text.split(|c: char| c.is_whitespace() || "()[]<>\"'`*,;".contains(c)) {
        let word = word.trim_end_matches(['.', ':', '!', '?', '~']);
        if let Some(name) = word.strip_prefix('@') {
            if name.starts_with("member:") && is_object(name) {
                found.mentions.insert(name.to_owned());
                continue;
            }
            let end = name.find(|c| !in_a_name(c)).unwrap_or(name.len());
            let name = name[..end].trim_end_matches(['-', '_']);
            if name.starts_with(char::is_alphanumeric) {
                found.mentions.insert(name.to_lowercase());
            }
            continue;
        }
        let named = is_object(word) && O::KINDS.iter().any(|k| word.split(':').next() == Some(k));
        let object = if named { Some(word.to_owned()) } else { O::written(word) };
        if let Some(o) = object.filter(|o| !found.objects.contains(o)) {
            found.objects.push(o);
        }
    }
    found
}

/// Scripts written without spaces, where each character is a word of its own.
fn stands_alone(c: char) -> bool {
    matches!(u32::from(c), 0x0e00..=0x0eff | 0x1000..=0x109f | 0x1780..=0x17ff | 0x3040..=0x30ff | 0x3400..=0x9fff | 0xf900..=0xfaff | 0x20000..=0x323af)
}

/// The words of a text in the form they are looked up by.
pub fn words(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut word = String::new();
    for c in text.chars().chain([' ']) {
        if c.is_alphanumeric() && !stands_alone(c) {
            word.extend(c.to_lowercase());
            continue;
        }
        if !word.is_empty() {
            // Longer than any word people look for: a key or a hash.
            found.insert(std::mem::take(&mut word).chars().take(64).collect());
        }
        if c.is_alphanumeric() {
            found.insert(c.to_string());
        }
    }
    found
}

/// The first line or so, for a title or a one-line preview.
pub fn excerpt(text: &str, most: usize) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or_default();
    if line.chars().count() <= most {
        return line.to_owned();
    }
    let cut: String = line.chars().take(most.saturating_sub(1)).collect();
    cut.trim_end().to_owned() + "…"
}

/// A day in words, such as `23 January 2027`, by the clock that all servers share.
pub fn day(at: u64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    // The civil calendar from a count of days, with years that begin in March.
    let z = at / 86_400_000 + 719_468;
    let (era, of_era) = (z / 146_097, z % 146_097);
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let day = of_year - (153 * m + 2) / 5 + 1;
    let month = MONTHS.iter().cycle().skip(2).nth(usize::try_from(m).unwrap_or(0)).unwrap_or(&"");
    format!("{day} {month} {}", year + era * 400 + u64::from(m >= 10))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kernel::{Fault, Member, Scope, Tx, View};
    use proptest::prelude::*;

    struct Few;
    impl Objects for Few {
        const KINDS: &'static [&'static str] = &["ticket"];
        const MAY_STAND: &'static [&'static str] = &[];
        fn place(_: &View, _: &str) -> Result<Option<Scope>, Fault> {
            Ok(None)
        }
        fn card(_: &View, _: &str) -> Result<Option<crate::Card>, Fault> {
            Ok(None)
        }
        fn serves(_: &View, _: &crate::model::Decision) -> Result<crate::Serves, Fault> {
            Ok(crate::Serves::default())
        }
        fn repository(_: &View, _: &str) -> Result<Scope, Fault> {
            Err(Fault::not_found("such repository"))
        }
        fn written(word: &str) -> Option<String> {
            word.strip_prefix('#').map(|id| format!("ticket:{id}"))
        }
        fn welcome(_: &mut Tx, _: &str, _: &str) -> Result<Member, Fault> {
            unreachable!()
        }
        fn part(_: &mut Tx, _: Member) -> Result<(), Fault> {
            unreachable!()
        }
        fn hears(_: &View, _: &str, _: &Scope) -> Result<Vec<crate::hears::Hears>, Fault> {
            Ok(vec![])
        }
        fn built_on(_: &View, _: &crate::model::Decision) -> Result<Vec<crate::decisions::BuiltOn>, Fault> {
            Ok(vec![])
        }
        fn send_back(_: &mut Tx, _: &crate::model::Decision, _: Vec<crate::decisions::BuiltOn>) -> Result<(), Fault> {
            unreachable!()
        }
        fn whom(_: &View, _: &str, _: &[String], _: bool) -> Result<(Vec<String>, Vec<String>), Fault> {
            Ok((vec![], vec![]))
        }
        fn first_run(_: &View, run: &str) -> Result<String, Fault> {
            Ok(run.into())
        }
        fn workflow(_: &View, _: &str) -> Result<Option<String>, Fault> {
            Ok(None)
        }
        fn make_ticket(_: &mut Tx, _: &str, _: &str, _: &str) -> Result<String, Fault> {
            Err(Fault::invalid("Not here."))
        }
        fn make_document(_: &mut Tx, _: &str, _: &str, _: &str) -> Result<String, Fault> {
            Err(Fault::invalid("Not here."))
        }
    }

    #[test]
    fn finds_people_and_objects_but_not_inside_code() {
        let r = references::<Few>(
            "@Ada-Lovelace, see ticket:k3f9 and [this](#abcde). Thanks @member:x1!\n\
             `ticket:no` ```\n@bo\n``` a@b.com ticket:k3f9 at 10:30 http://x/ticket:k *@zoë-*",
        );
        assert_eq!(r.mentions.into_iter().collect::<Vec<_>>(), ["ada-lovelace", "member:x1", "zoë"]);
        assert_eq!(r.objects, ["ticket:k3f9", "ticket:abcde"]);
    }

    #[test]
    fn days_are_named_as_people_do() {
        for (at, name) in [
            (0, "1 January 1970"),
            (951_782_400_000, "29 February 2000"),
            (1_798_675_199_999, "30 December 2026"),
            (1_798_761_600_000, "1 January 2027"),
        ] {
            assert_eq!(day(at), name);
        }
    }

    #[test]
    fn finds_words_in_any_script() {
        let w = words("Straße, déjà-vu 重试支付 Повтор");
        for expected in ["straße", "déjà", "vu", "重", "付", "повтор"] {
            assert!(w.contains(expected), "{expected}: {w:?}");
        }
        assert_eq!(excerpt("\n Please look\nmore", 40), "Please look");
        assert_eq!(excerpt("one two three", 8), "one two…");
    }

    proptest! {
        /// Text is whatever anyone sends, so nothing in it may stop the server.
        #[test]
        fn any_text_can_be_read(text in "[\\[\\](@#`:/a-z é重.\n]{0,80}") {
            references::<Few>(&text);
            words(&text);
            prop_assert!(excerpt(&text, 10).chars().count() <= 10);
        }
    }
}
