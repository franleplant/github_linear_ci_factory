//! The few pieces of a change most worth reading, and why (EV-12).

use crate::change::{FileChange, Piece, pieces};
use crate::format::Covered;
use crate::links::Marked;
use crate::source::{self, Language, What};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::LazyCell;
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
    /// It is among the most complex tenth of the functions in its repository, with this many branches.
    Complex(u32),
    /// No evidence runs its changed lines.
    NotCovered,
}

/// Whether code that the repository marks is in this piece. Where it is gone and the file is not,
/// it is the piece that its lines were taken out of.
fn marked_in(m: &Marked, f: &FileChange, p: &Piece) -> bool {
    let Some(lines) = m.lines else { return true };
    if !m.gone || p.gone {
        return overlaps(&[lines], &[(p.from, p.to)]);
    }
    let last = f.after.as_ref().map_or(0, |t| t.lines().count() as u32).max(1);
    f.hunks.iter().any(|h| {
        // Lines of a hunk are counted from 0, and where it has none, it is before the one it names.
        let to = if h.after.is_empty() { h.after.start + 1 } else { h.after.end };
        overlaps(&[lines], &[(h.before.start + 1, h.before.end)])
            && overlaps(&[((h.after.start + 1).min(last), to.min(last))], &[(p.from, p.to)])
    })
}
/// Marked code that a change touches without changing a line of it that can be shown, such as a
/// file that moved or a picture.
fn whole(m: &Marked, f: &FileChange) -> Piece {
    let gone = !f.stays;
    let text = if gone { &f.before } else { &f.after };
    let last = text.as_ref().map_or(0, |t| t.lines().count() as u32).max(1);
    let (from, to) = m.lines.filter(|_| m.gone == gone).unwrap_or((1, last));
    let (path, name) = (f.path.clone(), m.name.clone());
    Piece { path, name, what: None, from, to, changed: vec![], added: 0, removed: 0, gone }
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

/// Roles that parts of a web page have for screen readers. They say nothing about who may do what.
const PAGE_ROLES: [&str; 48] = [
    "alert",
    "alertdialog",
    "application",
    "article",
    "banner",
    "button",
    "cell",
    "checkbox",
    "columnheader",
    "combobox",
    "complementary",
    "contentinfo",
    "dialog",
    "document",
    "feed",
    "figure",
    "form",
    "grid",
    "gridcell",
    "group",
    "heading",
    "img",
    "link",
    "list",
    "listbox",
    "listitem",
    "log",
    "main",
    "menu",
    "menubar",
    "menuitem",
    "meter",
    "navigation",
    "none",
    "option",
    "presentation",
    "progressbar",
    "radio",
    "radiogroup",
    "region",
    "row",
    "search",
    "separator",
    "slider",
    "status",
    "switch",
    "tab",
    "tabpanel",
];
/// How browser tests find a part of a page by such a role.
const BY_PAGE_ROLE: [&str; 7] =
    ["getByRole", "getAllByRole", "queryByRole", "queryAllByRole", "findByRole", "findAllByRole", "get_by_role"];
/// Blanks out where `bare` speaks of roles in a page. `text` is the same with its strings.
fn without_page_roles(l: Language, text: &str, bare: &str) -> String {
    let mut out = bare.to_owned();
    for name in BY_PAGE_ROLE {
        out = out.replace(name, &" ".repeat(name.len()));
    }
    if l != Language::TypeScript {
        return out;
    }
    const ROLE: &str = "role=\"";
    for (at, _) in text.match_indices(ROLE) {
        let value = text[at + ROLE.len()..].split('"').next().unwrap_or_default();
        if out.get(at..at + 4) == Some("role") && PAGE_ROLES.contains(&value) {
            out.replace_range(at..at + 4, "    ");
        }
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
/// The branches of each function in a file.
pub fn ways(l: Language, text: &str) -> Vec<u32> {
    let bare = source::bare(l, text);
    let all = source::symbols(l, text).into_iter().filter(|s| s.what == What::Function);
    all.map(|s| branches(l, &source::lines(&bare, s.from, s.to))).collect()
}
/// Where hardly any function has branches, a few do not make one worth reading yet.
const SIMPLE: u32 = 4;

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
    // A name in words is the whole of it, and many programs give no file with it.
    if name.contains(' ') {
        return !p.gone && last(check) == name;
    }
    if p.gone || last(check) != name {
        return false;
    }
    let (folder, file) = p.path.rsplit_once('/').unwrap_or(("", &p.path));
    if file.ends_with("_test.go") {
        // Go names the package, which is the folder.
        let package = check.rsplit_once('.').map_or("", |(before, _)| before);
        return !folder.is_empty() && package.ends_with(&format!("/{folder}"));
    }
    // A module in Rust can be named by its folder.
    let of = if file == "mod.rs" { folder.rsplit('/').next().unwrap_or_default() } else { file };
    let stem = of.split('.').next().unwrap_or(of);
    parts(check).skip(1).any(|x| x == stem)
}
/// Whether this test can be the one that `check` names, where the program does not say of which file
/// it is: Rust says nothing about the root of a program or a file in `tests`, nor Go about the root of
/// a module.
pub fn may_be_check(p: &Piece, check: &str) -> bool {
    let Some(name) = p.name.as_deref() else { return false };
    if p.gone || last(check) != name {
        return false;
    }
    let (folder, file) = p.path.rsplit_once('/').unwrap_or(("", &p.path));
    match file {
        "lib.rs" | "main.rs" => check.matches("::").count() <= 1,
        _ if file.ends_with(".rs") => folder == "tests" || folder.ends_with("/tests"),
        _ => folder.is_empty() && file.ends_with("_test.go"),
    }
}
/// The name of a test itself, without the file and the groups that it is in.
pub fn last(check: &str) -> &str {
    let name = check.rsplit("::").next().unwrap_or(check);
    if name.contains(' ') { name.rsplit(" > ").next().unwrap_or(name) } else { parts(name).next().unwrap_or(name) }
}
/// The parts of a check's name, the last one first.
pub fn parts(check: &str) -> impl Iterator<Item = &str> {
    check.rsplit(|c: char| !c.is_alphanumeric() && c != '_')
}
pub fn overlaps(a: &[(u32, u32)], b: &[(u32, u32)]) -> bool {
    a.iter().any(|(f, t)| b.iter().any(|(g, u)| f <= u && g <= t))
}

/// Every changed piece, the ones most worth reading first. `run` says whether anything is known to
/// have run a piece's changed lines: `None` when nothing speaks of its file. `tenth` is from how many
/// branches on a function is among the most complex tenth of the repository, if that is known.
pub fn judge(
    files: &[FileChange],
    marked: &[Marked],
    tenth: Option<u32>,
    run: &dyn Fn(&Piece) -> Option<bool>,
) -> Vec<Judged> {
    let mut out = Vec::new();
    for f in files {
        let marked: Vec<&Marked> =
            marked.iter().filter(|m| m.path == f.path || f.moved_from.as_ref() == Some(&m.path)).collect();
        // Once for the whole file: a large change has hundreds of pieces in one.
        let without = |after: bool| {
            let text = if after { &f.after } else { &f.before };
            f.language().map(|l| without_page_roles(l, text.as_deref().unwrap_or_default(), f.bare(after)))
        };
        let (was, is) = (LazyCell::new(|| without(false)), LazyCell::new(|| without(true)));
        let mut all = pieces(f);
        for m in &marked {
            // Nothing that is marked goes unsaid.
            if !all.iter().any(|p| marked_in(m, f, p)) {
                all.push(whole(m, f));
            }
        }
        for piece in all {
            let mut reasons: Vec<Reason> =
                marked.iter().filter(|m| marked_in(m, f, &piece)).map(|m| Reason::Marked(m.why.clone())).collect();
            reasons.dedup();
            let mut score = if reasons.is_empty() { 0 } else { 1000 };
            let test = f.is_test() || piece.what == Some(What::Test);
            if !f.generated
                && !test
                && let Some(l) = f.language()
            {
                let bare = if piece.gone { &*was } else { &*is }.as_deref().unwrap_or_default();
                let body = source::lines(bare, piece.from, piece.to);
                let mut changed: String =
                    piece.changed.iter().map(|(a, b)| source::lines(bare, *a, *b).into_owned() + "\n").collect();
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
                let function = piece.what == Some(What::Function) && !piece.gone;
                if function && tenth.is_some_and(|t| ways >= t.max(SIMPLE)) {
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
    fn a_test_whose_file_is_not_said_can_only_be_in_some_files() {
        let may = |path: &str, check: &str| may_be_check(&piece(path, "free", (1, 1)), check);
        assert!(may("src/lib.rs", "tests::free") && may("crates/a/tests/shop.rs", "free"));
        assert!(!may("src/lib.rs", "cart::tests::free") && !may("src/cart.rs", "tests::free"));
        assert!(may("free_test.go", "example.com/shop.free") && !may("cart/free_test.go", "example.com/shop.free"));
        assert!(!may("src/lib.rs", "tests::free_too") && !may("free.test.js", "free"));
    }

    #[test]
    fn a_check_is_known_by_its_name_and_its_file() {
        let p = piece("src/refund.rs", "holds", (1, 1));
        assert!(is_check(&p, "refund::proofs::holds"));
        assert!(!is_check(&p, "till::proofs::holds") && !is_check(&p, "holds") && !is_check(&p, "refund::holds_too"));
        assert!(is_check(&piece("tests/test_shop.py", "test_total", (1, 1)), "test_shop::test_total"));
        assert!(!is_check(&Piece { gone: true, ..p }, "refund::proofs::holds"));
        assert!(is_check(&piece("src/shop/mod.rs", "holds", (1, 1)), "shop::tests::holds"));
        let go = piece("cart/free_test.go", "TestFree", (1, 1));
        assert!(is_check(&go, "example.com/shop/cart.TestFree") && !is_check(&go, "example.com/shop/till.TestFree"));
        let words = piece("cart.test.js", "ships free from 50", (1, 1));
        assert!(is_check(&words, "cart::ships free from 50") && !is_check(&words, "cart::ships free from 5"));
    }

    #[test]
    fn roles_in_a_page_are_not_permissions() {
        let speaks = |l, text: &str| {
            let bare = without_page_roles(l, text, &source::bare(l, text));
            assert_eq!(bare.len(), text.len());
            let words = words(&bare);
            PERMISSIONS.iter().any(|w| words.contains(*w))
        };
        let web = Language::TypeScript;
        assert!(!speaks(web, r#"await page.getByRole("button", { name: "Save" }).click();"#));
        assert!(!speaks(web, r#"return <p role="alert">{said}</p>;"#));
        assert!(!speaks(Language::Python, r#"page.get_by_role("button").click()"#));
        for real in [
            r#"return <Member role="admin" />;"#,
            r#"const all = usersByRole(role);"#,
            r#"if (user.role === "main") open();"#,
            r#"<p role="alert">{user.role}</p>"#,
        ] {
            assert!(speaks(web, real), "{real}");
        }
        assert!(speaks(Language::Python, r#"invite(who, role="main")"#));
    }

    #[test]
    fn names_are_split_into_words() {
        let w = words("deleteUserById RwLock total_price");
        assert!(["delete", "user", "price", "rwlock"].iter().all(|x| w.contains(*x)), "{w:?}");
        // `droplet` is not `drop`.
        assert!(!words("droplets").contains("drop"));
    }
}
