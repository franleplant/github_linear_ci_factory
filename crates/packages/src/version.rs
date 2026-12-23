//! Which of two versions is newer, as each ecosystem's own tools say.

use crate::Ecosystem;
use std::cmp::Ordering;

/// Nothing if one of them is not a version there, such as the name of a branch.
pub fn compare(e: Ecosystem, a: &str, b: &str) -> Option<Ordering> {
    match e {
        Ecosystem::Cargo | Ecosystem::Npm | Ecosystem::Go | Ecosystem::NuGet => {
            Some(Semver::read(a, e)?.cmp(&Semver::read(b, e)?))
        }
        Ecosystem::PyPI => Some(python(a)?.cmp(&python(b)?)),
        Ecosystem::RubyGems => Some(ruby(&gem(a)?, &gem(b)?)),
        Ecosystem::Packagist => Some(composer(a)?.cmp(&composer(b)?)),
        Ecosystem::Maven => Some(maven(&items(a), &items(b))),
    }
}

/// A whole number of any length, compared by value.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Number(String);
impl Number {
    fn read(s: &str) -> Option<Self> {
        let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| Number(s.trim_start_matches('0').to_owned()))
    }
    fn is_zero(&self) -> bool {
        self.0.is_empty()
    }
}
impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.0.len(), &self.0).cmp(&(other.0.len(), &other.0))
    }
}
impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
/// Zeros at the end say nothing.
fn numbers(parts: &[&str]) -> Option<Vec<Number>> {
    let mut out = parts.iter().map(|p| Number::read(p)).collect::<Option<Vec<_>>>()?;
    while out.last().is_some_and(Number::is_zero) {
        out.pop();
    }
    Some(out)
}

/// In a version before the release: a number is older than any word.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(Number),
    Word(String),
}
#[derive(Debug, PartialEq, Eq)]
struct Semver {
    core: Vec<Number>,
    before: Vec<Part>,
}
impl Semver {
    fn read(s: &str, e: Ecosystem) -> Option<Self> {
        let s = s.trim().trim_start_matches(['v', 'V', '=']);
        let s = s.split('+').next()?;
        let (core, before) = s.split_once('-').unwrap_or((s, ""));
        let part = |p: &str| match Number::read(p) {
            Some(n) => Part::Number(n),
            // NuGet does not tell big letters from small ones.
            None if e == Ecosystem::NuGet => Part::Word(p.to_lowercase()),
            None => Part::Word(p.to_owned()),
        };
        Some(Semver {
            core: numbers(&core.split('.').collect::<Vec<_>>())?,
            before: if before.is_empty() { vec![] } else { before.split('.').map(part).collect() },
        })
    }
}
impl Ord for Semver {
    fn cmp(&self, other: &Self) -> Ordering {
        let before = match (self.before.is_empty(), other.before.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.before.cmp(&other.before),
        };
        self.core.cmp(&other.core).then(before)
    }
}
impl PartialOrd for Semver {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// PEP 440. In order: epoch, release, what comes before it, after it, and while it is made.
type Python = (Number, Vec<Number>, (i8, Number), (bool, Number), (bool, Number), Vec<Part2>);
/// In the local part of a Python version, a word is older than any number.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part2 {
    Word(String),
    Number(Number),
}
fn python(s: &str) -> Option<Python> {
    let zero = || Number(String::new());
    let s = s.trim().to_lowercase();
    let s = s.strip_prefix('v').unwrap_or(&s);
    let (s, local) = s.split_once('+').unwrap_or((s, ""));
    let (epoch, s) = match s.split_once('!') {
        Some((e, rest)) => (Number::read(e)?, rest),
        None => (zero(), s),
    };
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    let release = numbers(&s[..end].trim_end_matches('.').split('.').collect::<Vec<_>>())?;
    let mut rest = &s[end..];
    let (mut pre, mut post, mut dev) = (None, None, None);
    while !rest.is_empty() {
        rest = rest.trim_start_matches(['.', '-', '_']);
        let word = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
        let (name, after) = rest.split_at(word);
        let after = if name.is_empty() { after } else { after.trim_start_matches(['.', '-', '_']) };
        let digits = after.find(|c: char| !c.is_ascii_digit()).unwrap_or(after.len());
        let n = Number::read(&after[..digits]).unwrap_or_else(zero);
        match name {
            "a" | "alpha" => pre = Some((0, n)),
            "b" | "beta" => pre = Some((1, n)),
            "c" | "rc" | "pre" | "preview" => pre = Some((2, n)),
            "post" | "rev" | "r" => post = Some(n),
            "" if digits > 0 => post = Some(n),
            "dev" => dev = Some(n),
            _ => return None,
        }
        rest = &after[digits..];
    }
    // One that is only being made comes before all others of the same release.
    let pre = match (pre, &post, &dev) {
        (Some(p), ..) => p,
        (None, None, Some(_)) => (-1, zero()),
        _ => (3, zero()),
    };
    let local = local.split(['.', '-', '_']).filter(|p| !p.is_empty());
    let local = local.map(|p| Number::read(p).map_or_else(|| Part2::Word(p.into()), Part2::Number)).collect();
    let (post, dev) = (post.map_or((false, zero()), |n| (true, n)), dev.map_or((true, zero()), |n| (false, n)));
    Some((epoch, release, pre, post, dev, local))
}

/// RubyGems: numbers and words in turn, and a word is older than any number.
fn gem(s: &str) -> Option<Vec<Part2>> {
    let s = s.trim().replace('-', ".pre.");
    let mut out = Vec::new();
    for p in s.split('.') {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return None;
        }
        for piece in pieces(p) {
            out.push(Number::read(piece).map_or_else(|| Part2::Word(piece.into()), Part2::Number));
        }
    }
    Some(out)
}
fn ruby(a: &[Part2], b: &[Part2]) -> Ordering {
    let none = Part2::Number(Number(String::new()));
    let mut all = (0..a.len().max(b.len())).map(|i| a.get(i).unwrap_or(&none).cmp(b.get(i).unwrap_or(&none)));
    all.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}
/// `rc1a` as `rc`, `1` and `a`.
fn pieces(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let bytes = s.as_bytes();
    for i in 1..bytes.len() {
        if bytes[i].is_ascii_digit() != bytes[i - 1].is_ascii_digit() {
            out.push(&s[start..i]);
            start = i;
        }
    }
    out.push(&s[start..]);
    out
}

/// Composer: numbers, then how stable it is, and a count.
fn composer(s: &str) -> Option<(Vec<Number>, u8, Vec<Number>)> {
    let s = s.trim().to_lowercase();
    let s = s.trim_start_matches('v').split('+').next()?;
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    let core = numbers(&s[..end].trim_end_matches('.').split('.').collect::<Vec<_>>())?;
    let rest = s[end..].trim_start_matches(['-', '.', '_']);
    let word = rest.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(rest.len());
    let stable = match &rest[..word] {
        "dev" => 0,
        "a" | "alpha" => 1,
        "b" | "beta" => 2,
        "rc" => 3,
        "" | "stable" => 4,
        "p" | "pl" | "patch" => 5,
        _ => return None,
    };
    let count = rest[word..].split(['.', '-']).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    Some((core, stable, numbers(&count)?))
}

/// Maven: a list of numbers and words, in which a dash begins a list inside.
#[derive(Debug, PartialEq, Eq)]
enum Item {
    Number(Number),
    Word(String),
    List(Vec<Item>),
}
impl Item {
    fn is_nothing(&self) -> bool {
        match self {
            Item::Number(n) => n.is_zero(),
            Item::Word(w) => w.is_empty(),
            Item::List(l) => l.is_empty(),
        }
    }
}
fn items(s: &str) -> Vec<Item> {
    fn tidy(mut l: Vec<Item>) -> Vec<Item> {
        // What says nothing goes, at the end and before a list inside.
        let mut i = l.len();
        while i > 0 {
            i -= 1;
            if l[i].is_nothing() {
                l.remove(i);
            } else if !matches!(l[i], Item::List(_)) {
                break;
            }
        }
        l
    }
    let s = s.trim().to_lowercase();
    let mut open: Vec<Vec<Item>> = vec![Vec::new()];
    let add = |open: &mut Vec<Vec<Item>>, piece: &str, digit_next: bool| {
        let item = match Number::read(piece) {
            Some(n) => Item::Number(n),
            None => Item::Word(
                match piece {
                    "a" if digit_next => "alpha",
                    "b" if digit_next => "beta",
                    "m" if digit_next => "milestone",
                    "cr" => "rc",
                    "ga" | "final" | "release" => "",
                    other => other,
                }
                .to_owned(),
            ),
        };
        // A word is one step further inside, however it is set apart.
        if matches!(item, Item::Word(_)) && open.last().is_some_and(|l| !l.is_empty()) {
            open.push(Vec::new());
        }
        if let Some(l) = open.last_mut() {
            l.push(item);
        }
    };
    let mut rest = s.as_str();
    while !rest.is_empty() {
        let end = rest.find(['.', '-', '_']).unwrap_or(rest.len());
        let all = pieces_or_none(&rest[..end]);
        for (i, piece) in all.iter().enumerate() {
            let next = all.get(i + 1).is_some_and(|p| p.starts_with(|c: char| c.is_ascii_digit()));
            add(&mut open, piece, next);
            // Between a number and a word there is a dash that nobody wrote.
            if i + 1 < all.len() {
                open.push(Vec::new());
            }
        }
        if all.is_empty() {
            add(&mut open, "0", false);
        }
        if rest[end..].starts_with('-') {
            open.push(Vec::new());
        }
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    let mut last = Vec::new();
    while let Some(mut l) = open.pop() {
        let inner = tidy(last);
        if !inner.is_empty() {
            l.push(Item::List(inner));
        }
        last = l;
    }
    tidy(last)
}
fn pieces_or_none(s: &str) -> Vec<&str> {
    if s.is_empty() { vec![] } else { pieces(s) }
}
fn word(w: &str) -> (usize, &str) {
    const KNOWN: [&str; 7] = ["alpha", "beta", "milestone", "rc", "snapshot", "", "sp"];
    match KNOWN.iter().position(|k| *k == w) {
        Some(i) => (i, ""),
        None => (KNOWN.len(), w),
    }
}
fn item(a: Option<&Item>, b: Option<&Item>) -> Ordering {
    use Item::{List, Number as N, Word};
    match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => item(b, a).reverse(),
        (Some(N(n)), None) => {
            if n.is_zero() {
                Ordering::Equal
            } else {
                Ordering::Greater
            }
        }
        (Some(Word(w)), None) => word(w).cmp(&word("")),
        (Some(List(l)), None) => l.iter().map(|x| item(Some(x), None)).find(|o| o.is_ne()).unwrap_or(Ordering::Equal),
        (Some(N(x)), Some(N(y))) => x.cmp(y),
        (Some(N(_)), Some(_)) => Ordering::Greater,
        (Some(_), Some(N(_))) => Ordering::Less,
        (Some(Word(x)), Some(Word(y))) => word(x).cmp(&word(y)),
        (Some(Word(_)), Some(List(_))) => Ordering::Less,
        (Some(List(_)), Some(Word(_))) => Ordering::Greater,
        (Some(List(x)), Some(List(y))) => maven(x, y),
    }
}
fn maven(a: &[Item], b: &[Item]) -> Ordering {
    let mut all = (0..a.len().max(b.len())).map(|i| item(a.get(i), b.get(i)));
    all.find(|o| o.is_ne()).unwrap_or(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn in_order(e: Ecosystem, all: &[&str]) {
        for (i, a) in all.iter().enumerate() {
            for (j, b) in all.iter().enumerate() {
                assert_eq!(compare(e, a, b), Some(i.cmp(&j)), "{} {a} and {b}", e.name());
            }
        }
    }
    #[test]
    fn versions_are_in_the_order_each_ecosystem_documents() {
        // semver.org, item 11.
        let semver = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "2.0.0",
            "2.1.0",
            "2.1.1",
        ];
        for e in [Ecosystem::Cargo, Ecosystem::Npm, Ecosystem::Go, Ecosystem::NuGet] {
            in_order(e, &semver);
        }
        // PEP 440, "Summary of permitted suffixes and relative ordering".
        in_order(
            Ecosystem::PyPI,
            &[
                "1.dev0",
                "1.0.dev456",
                "1.0a1",
                "1.0a2.dev456",
                "1.0a12.dev456",
                "1.0a12",
                "1.0b1.dev456",
                "1.0b2",
                "1.0b2.post345.dev456",
                "1.0b2.post345",
                "1.0rc1.dev456",
                "1.0rc1",
                "1.0",
                "1.0+abc.5",
                "1.0+abc.7",
                "1.0+5",
                "1.0.post456.dev34",
                "1.0.post456",
                "1.0.15",
                "1.1.dev1",
                "1!0.1",
            ],
        );
        in_order(Ecosystem::RubyGems, &["1.0.a", "1.0.b1", "1.0.b2", "1.0.rc1", "1.0", "1.0.1", "1.9.3", "1.10"]);
        in_order(
            Ecosystem::Packagist,
            &["1.0.0-dev", "1.0.0-alpha1", "1.0.0-beta2", "1.0.0-RC1", "1.0.0", "1.0.0-p1", "1.0.1"],
        );
        // Maven's ComparableVersion and its tests.
        in_order(
            Ecosystem::Maven,
            &[
                "1-alpha2snapshot",
                "1-alpha2",
                "1-alpha-123",
                "1-beta-2",
                "1-beta123",
                "1-m2",
                "1-m11",
                "1-rc",
                "1-cr2",
                "1-rc123",
                "1-snapshot",
                "1",
                "1-sp",
                "1-sp2",
                "1-sp123",
                "1-abc",
                "1-def",
                "1-pom-1",
                "1-1-snapshot",
                "1-1",
                "1-2",
                "1-123",
            ],
        );
        for (a, b) in [("1", "1.0.0"), ("1.0-ga", "1"), ("1.0.0-0.0.0", "1"), ("1a1", "1-alpha-1"), ("1.0.x", "1-x")] {
            assert_eq!(compare(Ecosystem::Maven, a, b), Some(Ordering::Equal), "{a} and {b}");
        }
        assert_eq!(compare(Ecosystem::PyPI, "1.0-1", "1.0.post1"), Some(Ordering::Equal));
        assert_eq!(compare(Ecosystem::Packagist, "dev-main", "1.0"), None);
    }

    proptest! {
        /// Whatever the versions are, the answers do not contradict each other.
        #[test]
        fn the_order_is_an_order(all in prop::collection::vec("[0-9]{1,2}(\\.[0-9]{1,2}){0,3}([-.]?(alpha|beta|rc|dev|post|sp|x)[0-9]{0,2}){0,2}", 3)) {
            for e in Ecosystem::ALL {
                let c = |i: usize, j: usize| compare(e, &all[i], &all[j]);
                prop_assert!(c(0, 0).is_none_or(Ordering::is_eq));
                prop_assert_eq!(c(0, 1), c(1, 0).map(Ordering::reverse));
                if let (Some(x), Some(y), Some(z)) = (c(0, 1), c(1, 2), c(0, 2))
                    && x.is_le() && y.is_le()
                {
                    prop_assert!(z.is_le(), "{} {:?}", e.name(), all);
                }
            }
        }
        #[test]
        fn nothing_makes_it_stop(a in "\\PC{0,30}", b in "\\PC{0,30}") {
            for e in Ecosystem::ALL {
                let _ = compare(e, &a, &b);
            }
        }
    }
}
