//! What a release says for those who use it (CODE-12): what is new comes apart from work inside, and
//! what was taken back again is not in it. Also which version is the newest, and what follows it.

use crate::brought::{Included, IncludedAs};
use crate::releases::{Contents, Release};
use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt::Write;

/// How programmers begin the title of what nobody notices who uses it.
const INSIDE: [&str; 7] = ["build", "chore", "ci", "docs", "refactor", "style", "test"];
const NEW: [&str; 3] = ["feat", "fix", "perf"];

/// The word before the colon of `fix(till)!: beep once`, if it is one of these, and what comes after.
fn begun<'a>(title: &'a str, with: &[&str]) -> Option<&'a str> {
    let (head, rest) = title.split_once(':')?;
    let word = head.split(['(', '!']).next().unwrap_or_default().trim();
    with.iter().any(|w| w.eq_ignore_ascii_case(word)).then(|| rest.trim())
}
pub(crate) fn is_inside(title: &str) -> bool {
    begun(title, &INSIDE).is_some()
}
/// Says of each whether those who use it will notice. A change and what took it back leave nothing.
pub(crate) fn sort(all: &mut [Included]) {
    let here: BTreeSet<&str> = all.iter().map(|p| p.subject.as_str()).collect();
    let mut gone: BTreeSet<String> = BTreeSet::new();
    // The newest first, so that what took back a change can itself be taken back.
    for p in all.iter() {
        if let Some(of) = p.reverts.as_ref().filter(|of| here.contains(of.as_str()) && !gone.contains(&p.subject)) {
            gone.extend([p.subject.clone(), of.clone()]);
        }
    }
    for p in all {
        p.shown_as = Some(if gone.contains(&p.subject) {
            IncludedAs::TakenBack
        } else if is_inside(&p.title) || (p.is_slight && p.tickets.is_empty() && p.wanted == 0) {
            IncludedAs::Inside
        } else {
            IncludedAs::New
        });
    }
}

/// What people wrote must not turn into markup of its own.
fn plain(t: &str) -> String {
    let t = begun(t, &NEW).unwrap_or(t);
    let t = t.replace(['\\', '`', '*', '_', '[', ']', '<', '>', '|'], " ");
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut letters = t.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}
/// A first version of the notes, to be edited by whoever publishes.
pub(crate) fn notes(c: &Contents) -> String {
    let of = |g: IncludedAs| c.pulls.iter().filter(move |p| p.shown_as == Some(g));
    let mut new: Vec<String> = Vec::new();
    // What someone asked for comes first.
    let (wanted, rest): (Vec<_>, Vec<_>) = of(IncludedAs::New).partition(|p| p.wanted > 0);
    new.extend(wanted.into_iter().chain(rest).map(|p| format!("{} ({})", plain(&p.title), p.subject)));
    let (hidden, others): (Vec<_>, Vec<_>) = c.others.iter().partition(|(_, c)| is_inside(c.title()));
    new.extend(others.iter().take(200).map(|(id, c)| format!("{} ({})", plain(c.title()), id.short())));
    let more = others.len().saturating_sub(200);
    let inside = of(IncludedAs::Inside).count() + hidden.len();
    let mut out = String::new();
    if !new.is_empty() {
        out.push_str("## What is new\n\n");
        for line in &new {
            let _ = writeln!(out, "- {line}");
        }
        if more > 0 {
            let _ = writeln!(out, "- and {more} more");
        }
    }
    let _ = match (inside, new.is_empty()) {
        (0, _) => Ok(()),
        (1, true) => writeln!(out, "One change behind the scenes, and nothing new for those who use it."),
        (n, true) => writeln!(out, "{n} changes behind the scenes, and nothing new for those who use it."),
        (1, false) => writeln!(out, "\nAlso one change behind the scenes."),
        (n, false) => writeln!(out, "\nAlso {n} changes behind the scenes."),
    };
    out
}

/// A tag that is a version, such as v2.1.0-rc.1: what stands before the numbers, they, and whether
/// more comes after them.
#[derive(Debug, PartialEq, Eq)]
struct Version<'a> {
    before: &'a str,
    numbers: Vec<u64>,
    is_whole: bool,
}
impl<'a> Version<'a> {
    fn read(tag: &'a str) -> Option<Self> {
        let (before, rest) = tag.split_at(tag.find(|c: char| c.is_ascii_digit())?);
        let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
        let numbers = rest[..end].split('.').map(|n| n.parse().ok()).collect::<Option<Vec<u64>>>()?;
        Some(Version { before, numbers, is_whole: end == rest.len() })
    }
    fn newer(&self, other: &Self) -> Ordering {
        let at = |v: &Self, n: usize| v.numbers.get(n).copied().unwrap_or(0);
        let most = self.numbers.len().max(other.numbers.len());
        let by_number = (0..most).map(|n| at(self, n).cmp(&at(other, n))).find(|o| o.is_ne());
        by_number.unwrap_or(Ordering::Equal).then(self.is_whole.cmp(&other.is_whole))
    }
}
/// The newest version for everyone, out of what is published, the last one first. A repair of an
/// older version comes later than the newest one, and is not it.
pub(crate) fn latest(all: &[Release]) -> Option<&Release> {
    let mut best = all.iter().filter(|r| r.published_at.is_some() && !r.early);
    let last = best.next()?;
    let Some(mut high) = Version::read(&last.tag) else { return Some(last) };
    let mut found = last;
    for r in best {
        if let Some(v) = Version::read(&r.tag).filter(|v| v.before == high.before)
            && v.newer(&high).is_gt()
        {
            (high, found) = (v, r);
        }
    }
    Some(found)
}
/// The tag that would follow this one: a small step for repairs, a larger one for something new.
/// Whether it breaks what others rely on is for a person to say.
pub(crate) fn next(tag: &str, is_new: bool) -> Option<String> {
    let v = Version::read(tag).filter(|v| v.is_whole)?;
    let mut n = v.numbers;
    // A year is not a version that counts on.
    if n[0] >= 1000 {
        return None;
    }
    let at = if is_new && n.len() > 2 { 1 } else { n.len() - 1 };
    n[at] = n[at].checked_add(1)?;
    n[at + 1..].fill(0);
    Some(format!("{}{}", v.before, n.iter().map(u64::to_string).collect::<Vec<_>>().join(".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_read_and_followed() {
        let read = |t| Version::read(t).unwrap();
        assert!(read("v2.0.0").newer(&read("v1.4.1")).is_gt());
        assert!(read("v1.10").newer(&read("v1.9.3")).is_gt());
        assert!(read("v2.0.0").newer(&read("v2.0.0-rc.1")).is_gt());
        assert!(read("1.0").newer(&read("1.0.0")).is_eq());
        assert_eq!(Version::read("nightly"), None);
        let next = |t, new| next(t, new).unwrap_or_default();
        assert_eq!((next("v2.0.3", true), next("v2.0.3", false)), ("v2.1.0".into(), "v2.0.4".into()));
        assert_eq!((next("web-1.4", true), next("v7", false)), ("web-1.5".into(), "v8".into()));
        assert_eq!((next("2026.12", true), next("v1.0-rc1", true), next("best", true)), Default::default());
    }
    #[test]
    fn a_title_says_whether_it_is_work_inside() {
        assert!(is_inside("refactor(core)!: split the till") && is_inside("Chore: tidy up"));
        assert!(!is_inside("fix: beep once") && !is_inside("Test every card") && !is_inside("Docs for guests: a page"));
        assert_eq!(plain("fix(till): beep *once*"), "Beep once");
        assert_eq!(plain("Pay: by invoice"), "Pay: by invoice");
    }
}
