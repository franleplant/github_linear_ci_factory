//! The few pieces of a change most worth reading, and why (EV-12).

use crate::change::{FileChange, Piece, pieces};
use crate::format::Covered;
use crate::source::{self, Language, What};
use objects::names;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Why a piece was picked.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PickReason")]
pub enum Reason {
    /// The repository marks it as critical, for this reason (CODE-10).
    Marked(String),
    /// A reader added it.
    Added(String),
    Permissions,
    Money,
    DataDeletion,
    Concurrency,
    /// It has this many branches.
    Complex(u32),
    /// No evidence runs its changed lines.
    NotCovered,
}

/// A line of the file that says what is critical: a path or pattern, then `#name` for one function
/// or `:10-20` for lines, then ` -- ` and the reason.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    pub pattern: String,
    pub symbol: Option<String>,
    pub lines: Option<(u32, u32)>,
    pub why: String,
}
pub fn marks(text: &str) -> Vec<Mark> {
    let mut out = Vec::new();
    for l in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("# ") && *l != "#") {
        let (place, why) = l.split_once(" -- ").unwrap_or((l, ""));
        let place = place.trim();
        let (place, symbol) = place.split_once('#').map_or((place, None), |(p, s)| (p, Some(s.to_owned())));
        let lines = place.rsplit_once(':').and_then(|(p, r)| {
            let (a, b) = r.split_once('-').unwrap_or((r, r));
            Some((p, (a.parse().ok()?, b.parse().ok()?)))
        });
        let (place, lines) = lines.map_or((place, None), |(p, l)| (p, Some(l)));
        let pattern = place.trim_start_matches('/').to_owned();
        out.push(Mark { pattern, symbol, lines, why: why.trim().to_owned() });
    }
    out
}
impl Mark {
    /// A folder covers all that is in it.
    pub fn covers_path(&self, path: &str) -> bool {
        let folder = self.pattern.trim_end_matches('/');
        names::matches(&self.pattern, path) || path.strip_prefix(folder).is_some_and(|r| r.starts_with('/'))
    }
    pub fn covers(&self, p: &Piece) -> bool {
        self.covers_path(&p.path)
            && self.symbol.as_ref().is_none_or(|s| p.name.as_ref() == Some(s))
            && self.lines.is_none_or(|(a, b)| p.from <= b && a <= p.to)
    }
}

const PERMISSIONS: [&str; 22] = [
    "permission",
    "permissions",
    "authorize",
    "authorized",
    "authorization",
    "authenticate",
    "authenticated",
    "login",
    "password",
    "passwords",
    "token",
    "tokens",
    "secret",
    "secrets",
    "credential",
    "credentials",
    "admin",
    "role",
    "roles",
    "grant",
    "privilege",
    "acl",
];
const MONEY: [&str; 18] = [
    "price", "prices", "payment", "payments", "charge", "charges", "refund", "refunds", "invoice", "invoices",
    "billing", "currency", "amount", "balance", "discount", "tax", "payout", "checkout",
];
const DELETION: [&str; 12] = [
    "delete",
    "deleted",
    "destroy",
    "purge",
    "truncate",
    "drop",
    "unlink",
    "rmdir",
    "rmtree",
    "erase",
    "wipe",
    "remove_file",
];
const CONCURRENCY: [&str; 20] = [
    "mutex",
    "rwlock",
    "lock",
    "locks",
    "unlock",
    "atomic",
    "thread",
    "threads",
    "spawn",
    "semaphore",
    "synchronized",
    "volatile",
    "goroutine",
    "channel",
    "waitgroup",
    "transaction",
    "isolation",
    "race",
    "condvar",
    "compareandswap",
];

/// The words that names in code are made of: `deleteUser_byId` is delete, user, by, id.
fn words(s: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for name in s.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|n| !n.is_empty()) {
        out.insert(name.to_lowercase());
        let mut word = String::new();
        let mut small = false;
        for c in name.chars() {
            if c == '_' || (c.is_uppercase() && small) {
                out.insert(std::mem::take(&mut word));
            }
            small = c.is_lowercase() || c.is_ascii_digit();
            if c != '_' {
                word.extend(c.to_lowercase());
            }
        }
        out.insert(word);
    }
    out
}

/// How many ways there are through a piece, about.
fn branches(l: Language, bare: &str) -> u32 {
    let keywords: &[&str] = match l {
        Language::Python => &["if", "elif", "for", "while", "except", "and", "or", "case"],
        Language::Lean | Language::Tla => return 0,
        _ => &["if", "for", "while", "case", "catch", "match", "switch", "select"],
    };
    let names = bare.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| keywords.contains(w)).count();
    let marks = ["&&", "||", "=> ", " ? "].iter().map(|m| bare.matches(m).count()).sum::<usize>();
    (names + marks) as u32
}
/// From here on a piece counts as unusually complex.
const COMPLEX: u32 = 14;

#[derive(Clone, Debug)]
pub struct Judged {
    pub piece: Piece,
    pub reasons: Vec<Reason>,
    score: u32,
}

/// Which changed lines something ran. Absent for a file that no coverage speaks of.
pub fn lines_run(covered: &[Covered]) -> BTreeMap<&str, Vec<&Covered>> {
    let mut by: BTreeMap<&str, Vec<&Covered>> = BTreeMap::new();
    for c in covered {
        by.entry(c.path.as_str()).or_default().push(c);
    }
    by
}
/// Coverage often names files from another folder than the top one.
pub fn coverage_of<'a>(by: &BTreeMap<&str, Vec<&'a Covered>>, path: &str) -> Option<Vec<&'a Covered>> {
    if let Some(c) = by.get(path) {
        return Some(c.clone());
    }
    let fits = |a: &str, b: &str| a.strip_suffix(b).is_some_and(|r| r.ends_with('/'));
    let mut found = by.iter().filter(|(p, _)| p.contains('/') && (fits(p, path) || fits(path, p)));
    let one = found.next()?;
    // Two that fit say nothing certain.
    found.next().is_none().then(|| one.1.clone())
}
/// What ran a piece's changed lines. `None` when nothing can say: no tool speaks of its file, none of
/// its lines is one that runs, or it is gone.
pub fn ran_by(by: &BTreeMap<&str, Vec<&Covered>>, p: &Piece) -> Option<BTreeSet<String>> {
    if p.gone {
        return None;
    }
    let c = coverage_of(by, &p.path)?;
    if !c.iter().any(|c| overlaps(&c.ran, &p.changed) || overlaps(&c.not_run, &p.changed)) {
        return None;
    }
    Some(c.into_iter().filter(|c| overlaps(&c.ran, &p.changed)).filter_map(|c| c.test.clone()).collect())
}
/// Whether a piece is itself the check that a tool names so, such as `refund::proofs::holds`. The
/// name has to say the file too, since many files can have a function of the same name.
pub fn is_check(p: &Piece, check: &str) -> bool {
    let Some(name) = p.name.as_deref() else { return false };
    let file = p.path.rsplit('/').next().unwrap_or(&p.path);
    let stem = file.split('.').next().unwrap_or(file);
    let mut parts = parts(check);
    !p.gone && parts.next() == Some(name) && parts.any(|x| x == stem)
}
/// The parts of a check's name, the last one first.
pub fn parts(check: &str) -> impl Iterator<Item = &str> {
    check.rsplit(|c: char| !c.is_alphanumeric() && c != '_')
}
pub fn overlaps(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    a.iter().any(|(f, t)| b.iter().any(|(g, u)| f <= u && g <= t))
}

/// Every changed piece, the ones most worth reading first. `run` says whether anything is known to
/// have run a piece's changed lines: `None` when nothing speaks of its file.
pub fn judge(files: &[FileChange], marks: &[Mark], run: &dyn Fn(&Piece) -> Option<bool>) -> Vec<Judged> {
    let mut out = Vec::new();
    for f in files {
        for piece in pieces(f) {
            let mut reasons: Vec<Reason> =
                marks.iter().filter(|m| m.covers(&piece)).map(|m| Reason::Marked(m.why.clone())).collect();
            reasons.dedup();
            let mut score = if reasons.is_empty() { 0 } else { 1000 };
            let test = f.is_test() || piece.what == Some(What::Test);
            if !f.generated
                && !test
                && let Some(l) = f.language()
            {
                let text = if piece.gone { &f.before } else { &f.after };
                let bare = source::bare(l, text.as_deref().unwrap_or_default());
                let body = source::lines(&bare, piece.from, piece.to);
                let mut changed: String =
                    piece.changed.iter().map(|(a, b)| source::lines(&bare, *a, *b).into_owned() + "\n").collect();
                changed.push_str(piece.name.as_deref().unwrap_or_default());
                let words = words(&changed);
                for (list, reason, worth) in [
                    (&PERMISSIONS[..], Reason::Permissions, 40),
                    (&MONEY[..], Reason::Money, 40),
                    (&DELETION[..], Reason::DataDeletion, 35),
                    (&CONCURRENCY[..], Reason::Concurrency, 35),
                ] {
                    let hits = list.iter().filter(|w| words.contains(**w)).count() as u32;
                    if hits > 0 {
                        score += worth + 3 * hits.min(4);
                        reasons.push(reason);
                    }
                }
                let ways = branches(l, &body);
                if ways >= COMPLEX && piece.what != Some(What::Type) {
                    score += 20 + ways.min(40) / 2;
                    reasons.push(Reason::Complex(ways));
                }
                if !piece.gone && piece.added > 0 && piece.what != Some(What::Type) && run(&piece) == Some(false) {
                    score += 15 + piece.added.min(60) / 6;
                    reasons.push(Reason::NotCovered);
                }
                if !reasons.is_empty() {
                    score += (piece.added + piece.removed).min(80) / 8;
                }
            }
            out.push(Judged { piece, reasons, score });
        }
    }
    out.sort_by(|a, b| {
        b.score.cmp(&a.score).then_with(|| (&a.piece.path, a.piece.from).cmp(&(&b.piece.path, b.piece.from)))
    });
    out
}

/// How many are shown when nothing is marked.
const FEW: usize = 5;
const MOST: usize = 12;

/// The ones to show: all that are marked, as far as there is room, and the best of the others.
pub fn few(all: &[Judged]) -> Vec<&Judged> {
    let marked = all.iter().filter(|j| j.score >= 1000).count();
    all.iter().filter(|j| j.score > 0).take(marked.clamp(FEW, MOST)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_name_a_path_a_function_or_lines() {
        let m = marks(
            "# What is critical\nbilling/ -- Money moves here\nsrc/a.rs#pay  -- Charged once\nsrc/b.rs:10-20 -- Order matters\n",
        );
        assert_eq!(m.len(), 3);
        assert!(m[0].covers_path("billing/deep/x.rs") && !m[0].covers_path("billings/x.rs"));
        assert_eq!((m[1].symbol.as_deref(), m[1].why.as_str()), (Some("pay"), "Charged once"));
        assert_eq!((m[2].lines, m[2].why.as_str()), (Some((10, 20)), "Order matters"));
    }

    fn piece(path: &str, name: &str, changed: (u32, u32)) -> Piece {
        Piece {
            path: path.into(),
            name: Some(name.into()),
            what: None,
            from: changed.0,
            to: changed.1,
            changed: vec![changed],
            added: 1,
            removed: 0,
            gone: false,
        }
    }

    #[test]
    fn code_that_no_tool_can_measure_is_not_called_unused() {
        let c = Covered { path: "src/a.rs".into(), test: Some("t".into()), ran: vec![(5, 9)], not_run: vec![(20, 22)] };
        let covered = [c];
        let by = lines_run(&covered);
        let ran = |from, to| ran_by(&by, &piece("src/a.rs", "x", (from, to))).map(|r| r.len());
        assert_eq!((ran(1, 5), ran(21, 30), ran(10, 15)), (Some(1), Some(0), None));
        assert_eq!(ran_by(&by, &piece("src/b.rs", "x", (5, 5))), None);
        assert_eq!(ran_by(&by, &Piece { gone: true, ..piece("src/a.rs", "x", (5, 5)) }), None);
    }

    #[test]
    fn a_check_is_known_by_its_name_and_its_file() {
        let p = piece("src/refund.rs", "holds", (1, 1));
        assert!(is_check(&p, "refund::proofs::holds"));
        assert!(!is_check(&p, "till::proofs::holds") && !is_check(&p, "holds") && !is_check(&p, "refund::holds_too"));
        assert!(is_check(&piece("tests/test_shop.py", "test_total", (1, 1)), "test_shop::test_total"));
        assert!(!is_check(&Piece { gone: true, ..p }, "refund::proofs::holds"));
    }

    #[test]
    fn names_are_split_into_words() {
        let w = words("deleteUserById RwLock total_price");
        assert!(["delete", "user", "price", "rwlock"].iter().all(|x| w.contains(*x)), "{w:?}");
        // `droplet` is not `drop`.
        assert!(!words("droplets").contains("drop"));
    }
}
