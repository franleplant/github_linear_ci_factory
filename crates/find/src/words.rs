//! The words of a text, and of what someone looks for. Both go through the same rules, so what
//! is written in one way is found in another: `Café`, `cafe`, `retryLimit`, and `limit`.

use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The longest word that is told apart from others that begin the same.
const LONGEST: usize = 64;
/// The most different words of one text. What comes later in a longer one is not found.
const MOST: usize = 20_000;

/// Written without spaces between words, so every two letters in a row count as one.
fn has_no_spaces(c: char) -> bool {
    matches!(u32::from(c), 0x0e00..=0x0eff | 0x1000..=0x109f | 0x1780..=0x17ff | 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0x20000..=0x3ffff)
}

/// Small letters without accents.
fn plain(text: &str) -> String {
    text.nfkd().filter(|c| !is_combining_mark(*c) || has_no_spaces(*c)).flat_map(char::to_lowercase).collect()
}
fn cut(word: &str) -> String {
    word.chars().take(LONGEST).collect()
}

/// Calls `one` for each run of letters and digits, as it was written.
fn runs<'a>(text: &'a str, mut one: impl FnMut(&'a str)) {
    let is_in = |c: char| c.is_alphanumeric() || is_combining_mark(c);
    text.split(|c: char| !is_in(c)).filter(|w| !w.is_empty()).for_each(&mut one);
}
/// Every two letters in a row, or the one there is.
fn pairs(run: &str) -> Vec<String> {
    let all: Vec<char> = run.chars().collect();
    if all.len() < 2 { vec![run.to_owned()] } else { all.windows(2).map(|w| w.iter().collect()).collect() }
}
/// The parts of a run: with and without spaces between words.
fn parts(run: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    for c in run.chars() {
        let dense = has_no_spaces(c);
        match out.last_mut() {
            Some((d, part)) if *d == dense => part.push(c),
            _ => out.push((dense, c.to_string())),
        }
    }
    out
}
/// `retryLimit` and `HTTPServer` are also `retry`, `limit`, `http` and `server`.
fn humps(run: &str) -> Vec<&str> {
    let all: Vec<(usize, char)> = run.char_indices().collect();
    let mut from = 0;
    let mut out = Vec::new();
    for i in 1..all.len() {
        let next_is_small = all.get(i + 1).is_some_and(|(_, c)| c.is_lowercase());
        let begins = all[i].1.is_uppercase() && (all[i - 1].1.is_lowercase() || next_is_small);
        if begins {
            out.push(&run[from..all[i].0]);
            from = all[i].0;
        }
    }
    if from > 0 {
        out.push(&run[from..]);
    }
    out
}

/// The words of a text.
pub fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    runs(text, |run| {
        if out.len() >= MOST {
            return;
        }
        for (dense, part) in parts(run) {
            if dense {
                out.extend(pairs(&plain(&part)));
            } else {
                out.extend(humps(&part).into_iter().map(|h| cut(&plain(h))));
                out.insert(cut(&plain(&part)));
            }
        }
    });
    out.remove("");
    out
}

/// What someone looks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sought {
    /// Something has to begin with each of these.
    pub words: BTreeSet<String>,
    /// Said in exactly these words, in quotes.
    pub phrases: Vec<String>,
}
impl Sought {
    pub fn read(text: &str) -> Self {
        let mut out = Sought::default();
        for (i, part) in text.split('"').enumerate() {
            let said = squeeze(part).0;
            if i % 2 == 1 && !said.trim().is_empty() {
                out.phrases.push(said.trim().to_owned());
            }
            runs(part, |run| {
                for (dense, part) in parts(run) {
                    let words = if dense { pairs(&plain(&part)) } else { vec![cut(&plain(&part))] };
                    out.words.extend(words);
                }
            });
        }
        out.words.remove("");
        out
    }
    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    /// Whether every phrase is in one of these texts.
    pub fn has_phrases(&self, texts: &[&str]) -> bool {
        let texts: Vec<String> = texts.iter().map(|t| squeeze(t).0).collect();
        self.phrases.iter().all(|p| texts.iter().any(|t| t.contains(p.as_str())))
    }
}

/// A text in plain letters with single spaces, and for each of its letters where it came from.
fn squeeze(text: &str) -> (String, Vec<usize>) {
    let (mut out, mut from) = (String::new(), Vec::new());
    for (at, c) in text.char_indices() {
        if c.is_whitespace() {
            if !out.ends_with(' ') {
                out.push(' ');
                from.push(at);
            }
            continue;
        }
        for p in plain(c.encode_utf8(&mut [0; 4])).chars() {
            out.push(p);
            from.push(at);
        }
    }
    (out, from)
}

/// Whether a text uses this word or name, and not only another word that begins the same. An `s` at
/// its end does not matter: `halos` are of the same word as `halo`.
pub fn uses(text: &str, name: &str) -> bool {
    let (text, name) = (squeeze(text).0, one(name));
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric() || has_no_spaces(c));
    !name.is_empty()
        && text.match_indices(&name).any(|(at, _)| {
            let after = &text[at + name.len()..];
            let ends = |s: &str| edge(s.chars().next());
            edge(text[..at].chars().next_back()) && (ends(after) || after.strip_prefix('s').is_some_and(ends))
        })
}
/// A name as it is looked for: plain, without marks around it, and without an `s` for many.
pub fn one(name: &str) -> String {
    let plain = squeeze(name).0;
    let name = plain.trim_matches(|c: char| !c.is_alphanumeric() && !is_combining_mark(c));
    match name.strip_suffix('s') {
        Some(cut) if cut.chars().count() > 3 && !cut.ends_with(['s', 'u', 'i']) => cut.to_owned(),
        _ => name.to_owned(),
    }
}

/// A piece of an extract, and whether it is what was looked for.
pub type Piece = (String, bool);

/// The part of a text that shows best why it was found, with what was found marked. Nothing if
/// none of it is there.
pub fn extract(text: &str, sought: &Sought, length: usize) -> Option<Vec<Piece>> {
    // A text can be long, and all of an extract is read together.
    let (plain, from) = squeeze(text);
    let letters: Vec<char> = plain.chars().collect();
    let begins = |i: usize| i == 0 || !letters[i - 1].is_alphanumeric() || has_no_spaces(letters[i]);
    let find = |needle: &str, anywhere: bool, found: &mut Vec<(usize, usize)>| {
        let n: Vec<char> = needle.chars().collect();
        if n.is_empty() {
            return;
        }
        let at = (0..letters.len().saturating_sub(n.len() - 1))
            .filter(|i| letters[*i] == n[0] && letters[*i..].starts_with(&n) && (anywhere || begins(*i)));
        found.extend(at.take(200).map(|i| (i, i + n.len())));
    };
    let mut found = Vec::new();
    for p in &sought.phrases {
        find(p, true, &mut found);
    }
    if found.is_empty() {
        for w in &sought.words {
            find(w, false, &mut found);
        }
    }
    if found.is_empty() {
        for w in &sought.words {
            // Inside a word, such as `limit` in `retryLimit`.
            find(w, true, &mut found);
        }
    }
    found.sort_unstable();
    // From where the most different things are within its length.
    let different = |start: usize| {
        let near = found.iter().filter(|(a, b)| *a >= start && *b <= start + length);
        near.map(|(a, b)| &letters[*a..*b]).collect::<BTreeSet<_>>().len()
    };
    let start = found.iter().map(|f| f.0).max_by_key(|s| (different(*s), std::cmp::Reverse(*s)))?;
    let mut first = start.saturating_sub(length / 4);
    if first > 0 {
        // Not from the middle of a word.
        first = (first..start).find(|i| letters[*i] == ' ').map_or(start, |i| i + 1);
    }
    let last = (first + length).min(letters.len());
    let original = |a: usize, b: usize| {
        let end = from.get(b).copied().unwrap_or(text.len());
        text[from[a]..end].split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let mut out: Vec<Piece> = Vec::new();
    let mut push = |a: usize, b: usize, hit: bool| {
        if a >= b || from.get(a) == from.get(b) {
            return;
        }
        let mut s = original(a, b);
        // Spaces at the ends belong to the piece between two that were found.
        if letters[a] == ' ' && !s.is_empty() {
            s.insert(0, ' ');
        }
        if letters[b - 1] == ' ' && !s.ends_with(' ') {
            s.push(' ');
        }
        out.push((s, hit));
    };
    if first > 0 {
        push(first, first, false);
    }
    let mut at = first;
    for (a, b) in found.iter().copied().filter(|(a, b)| *a >= first && *b <= last) {
        if a < at {
            continue;
        }
        push(at, a, false);
        push(a, b, true);
        at = b;
    }
    push(at, last, false);
    if first > 0
        && let Some(p) = out.first_mut()
    {
        p.0.insert(0, '…');
    }
    if last < letters.len()
        && let Some(p) = out.last_mut()
    {
        p.0.push('…');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(text: &str) -> Vec<String> {
        words(text).into_iter().collect()
    }
    /// Whether what is looked for would be found in a text.
    fn finds(sought: &str, text: &str) -> bool {
        let (s, w) = (Sought::read(sought), words(text));
        s.words.iter().all(|s| w.iter().any(|w| w.starts_with(s))) && s.has_phrases(&[text])
    }

    #[test]
    fn what_is_written_one_way_is_found_in_another() {
        assert_eq!(
            all("The retryLimit, HTTPServer"),
            ["http", "httpserver", "limit", "retry", "retrylimit", "server", "the"]
        );
        for (sought, text) in [
            ("cafe", "Un Café"),
            ("CAFÉ", "cafe"),
            ("limit", "Raise retryLimit"),
            ("retry_limit", "retryLimit"),
            ("retryLimit", "the retryLimit of it"),
            ("strasse stra", "Strasse"),
            ("検索", "全文検索の速さ"),
            ("全文検索", "全文検索の速さ"),
            ("ship", "Shipping costs"),
            ("\"three times\"", "It tried  Three\ntimes."),
        ] {
            assert!(finds(sought, text), "{sought} in {text}");
        }
        for (sought, text) in
            [("pping", "Shipping"), ("\"times three\"", "three times"), ("索検", "検索"), ("a b", "a")]
        {
            assert!(!finds(sought, text), "{sought} in {text}");
        }
        assert!(Sought::read(" ,.\" \" ").is_empty());
    }

    #[test]
    fn a_name_is_the_same_for_one_and_for_many_but_not_inside_another() {
        for (name, text) in [
            ("halo", "I put a Halo around it."),
            ("halos", "one halo"),
            ("“cold lane”", "goes to the cold  lane."),
            ("halo", "14 halos drift"),
            ("two-stamp", "Per the two-stamp protocol"),
            ("status", "its status"),
        ] {
            assert!(uses(text, name), "{name} in {text}");
        }
        for (name, text) in
            [("halo", "halogen lamps"), ("lane", "a plane"), ("cold lane", "the lane is cold"), ("...", "a")]
        {
            assert!(!uses(text, name), "{name} in {text}");
        }
    }

    /// Whatever the text, the pieces are its own words in their order.
    #[test]
    fn an_extract_shows_where_it_was_found() {
        let show = |text: &str, sought: &str, n| {
            let marked = |(s, hit): Piece| if hit { format!("[{s}]") } else { s };
            extract(text, &Sought::read(sought), n).map(|p| p.into_iter().map(marked).collect::<String>())
        };
        assert_eq!(show("We tried it three times.", "three", 80).as_deref(), Some("We tried it [three] times."));
        assert_eq!(show("Un Café au lait", "cafe", 80).as_deref(), Some("Un [Café] au lait"));
        assert_eq!(show("Raise retryLimit now", "limit", 80).as_deref(), Some("Raise retry[Limit] now"));
        assert_eq!(
            show("It is  Three\n times over", "\"three times\"", 80).as_deref(),
            Some("It is [Three times] over")
        );
        assert_eq!(show("nothing", "else", 80), None);
        let long = format!("{} the needle is here {}", "hay ".repeat(100), "hay ".repeat(100));
        let shown = show(&long, "needle", 60).unwrap_or_default();
        assert!(shown.starts_with('…') && shown.ends_with('…') && shown.contains("[needle]"), "{shown}");
        assert!(shown.chars().count() < 70, "{shown}");
    }
}
