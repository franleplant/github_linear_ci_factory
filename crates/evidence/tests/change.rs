//! What a change does, seen from its text: weaker checks, critical code, and what it affects.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use evidence::change::{FileChange, files, pieces};
use evidence::critical::{Reason, few, judge};
use evidence::impact::{Affects, effects};
use evidence::links::Marked;
use evidence::revert::{Because, Found, Obstacle, built_on, sent, stored};
use evidence::weakened::{Weakened, warnings};

fn change(before: &[(&str, &str)], after: &[(&str, &str)]) -> Vec<FileChange> {
    let mut all = common::Objects::new();
    let a = common::commit(&mut all, &[], before);
    let b = common::commit(&mut all, &[a], after);
    files(&all, Some(a), b).unwrap()
}
/// What the warnings for one file are, and what each is about.
fn warned(path: &str, before: &str, after: &str) -> Vec<(Weakened, String)> {
    let a: Vec<(&str, &str)> = if before.is_empty() { vec![] } else { vec![(path, before)] };
    let b: Vec<(&str, &str)> = if after.is_empty() { vec![] } else { vec![(path, after)] };
    warnings(&change(&a, &b)).into_iter().map(|w| (w.kind, w.about)).collect()
}

#[test]
fn each_way_of_weakening_a_check_is_noticed() {
    use Weakened::*;
    let rust = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    for (path, before, after, kind, about) in [
        ("a.rs", rust, "fn other() {}\n", TestRemoved, "adds"),
        ("a.rs", rust, "", TestRemoved, "adds"),
        (
            "a.rs",
            rust,
            "#[test]\n#[ignore = \"slow\"]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n",
            TestSkipped,
            "adds",
        ),
        ("a.rs", rust, "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 3);\n}\n", ExpectationChanged, "adds"),
        ("a.rs", rust, "#[test]\nfn adds() {\n}\n", ExpectationChanged, "adds"),
        (
            "t_test.go",
            "func TestA(t *testing.T) {\n\tgo()\n}\n",
            "func TestA(t *testing.T) {\n\tt.Skip(\"later\")\n\tgo()\n}\n",
            TestSkipped,
            "TestA",
        ),
        (
            "a.test.ts",
            "test(\"adds\", () => {\n  expect(1).toBe(1);\n});\n",
            "test.skip(\"adds\", () => {\n  expect(1).toBe(1);\n});\n",
            TestSkipped,
            "adds",
        ),
        ("test_a.py", "def test_a():\n    x()\n", "@pytest.mark.skip\ndef test_a():\n    x()\n", TestSkipped, "test_a"),
        (
            "A.lean",
            "theorem a (n : Nat) : n < n + 1 := by\n  omega\n",
            "theorem a (n : Nat) : n ≤ n + 1 := by\n  omega\n",
            StatementChanged,
            "a",
        ),
        ("A.lean", "theorem a : 1 = 1 := rfl\n", "theorem a : 1 = 1 := by\n  sorry\n", AssumptionAdded, "a"),
        ("A.lean", "def x := 1\n", "def x := 1\naxiom trust : 1 = 2\n", AssumptionAdded, "trust"),
        ("M.tla", "Safe ==\n  x <= 1\n", "Safe ==\n  x <= 2\n", StatementChanged, "Safe"),
        ("M.cfg", "INVARIANT Safe Live\n", "INVARIANT Safe\n", TestRemoved, "Live"),
        ("M.cfg", "CONSTANTS\n  P = {a, b, c}\n", "CONSTANTS\n  P = {a, b}\n", LimitsNarrowed, "P"),
        (
            "p.rs",
            "#[kani::proof]\n#[kani::unwind(9)]\nfn p() {}\n",
            "#[kani::proof]\n#[kani::unwind(3)]\nfn p() {}\n",
            LimitsNarrowed,
            "kani::unwind",
        ),
        (
            "p.rs",
            "fn c() { ProptestConfig { cases: 500 } }\n",
            "fn c() { ProptestConfig { cases: 50 } }\n",
            FewerCases,
            "cases",
        ),
        ("a.py", "x = f()\n", "x = f()  # type: ignore\n", CheckDisabled, "type: ignore"),
        (
            "a.snap",
            "exports[`a`] = `1`\n",
            "exports[`a`] = `2`\n",
            ExpectationChanged,
            "a result that tests compare with",
        ),
        (
            ".forge/critical",
            "billing/ -- Money\nauth/ -- Doors\n",
            "auth/ -- Doors\n",
            CriticalMarkingRemoved,
            "billing/",
        ),
        ("CODEOWNERS", "* @a\n", "* @b\n", OwnersChanged, "who owns code"),
        (".forge/workflows/test.yml", "run: test\n", "run: true\n", WorkflowChanged, "test.yml"),
    ] {
        let found = warned(path, before, after);
        assert!(found.contains(&(kind, about.into())), "{path}: {after:?} gave {found:?}");
    }
}

/// Assumptions of new tests are not told, and that hides no other.
#[test]
fn an_assumption_beside_a_new_test_is_still_told() {
    use Weakened::*;
    let old = "#[kani::proof]\nfn first() {\n    assert!(a != b);\n}\n";
    let new = "#[kani::proof]\nfn other() {\n    kani::assume(a < b);\n}\n#[kani::proof]\nfn first() {\n    kani::assume(a < b);\n    assert!(a != b);\n}\n";
    assert_eq!(warned("p.rs", old, new), [(AssumptionAdded, "first".into())]);
    // Under a new name it is the old test that is missing.
    let named = old.replace("first", "again").replace("    assert", "    kani::assume(a < b);\n    assert");
    assert_eq!(warned("p.rs", old, &named), [(TestRemoved, "first".into())]);
    // Moved to another file, it is the same test.
    let moved = change(&[("p.rs", old)], &[("p.rs", ""), ("q.rs", new)]);
    assert!(warnings(&moved).iter().any(|w| w.kind == AssumptionAdded && w.about == "first"));
    // Code that is not a test can be used by one that was there.
    let helper = "fn helper() {\n    kani::assume(a < b);\n}\n";
    assert_eq!(warned("p.rs", old, &format!("{old}{helper}")), [(AssumptionAdded, "helper".into())]);
}

/// A warning about everything would be read by nobody.
#[test]
fn ordinary_changes_give_no_warning() {
    let rust = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    for (path, before, after) in [
        (
            "a.rs",
            rust,
            "#[test]\nfn adds() {\n    // Why this matters.\n    assert_eq!(1 + 1, 2);\n    assert_eq!(2 + 2, 4);\n}\n#[test]\nfn more() {}\n",
        ),
        ("a.rs", "fn go() { 1 }\n", "fn go() { 2 }\n"),
        ("A.lean", "theorem a : 1 = 1 := rfl\n", "theorem a : 1 = 1 := by\n  -- no sorry here\n  decide\n"),
        ("M.tla", "Next == x' = 1\n", "Next == x' = 2\n"),
        // How a model moves is not what it promises.
        (
            "M.tla",
            "vars == <<x>>\n\nInit == x = 0\n\nGo ==\n  x' = 1\n\nNext == Go\n",
            "vars == <<x, y>>\n\nInit == x = 1\n\nGo ==\n  x' = 2\n\nNext == Go \\/ Go\n",
        ),
        ("M.cfg", "CONSTANTS\n  P = {a, b}\n", "CONSTANTS\n  P = {a, b, c}\n"),
        (".forge/critical", "a/ One\n", "# More\nb/ Two\na/ One\n"),
        ("p.rs", "fn c() { ProptestConfig { cases: 50 } }\n", "fn c() { ProptestConfig { cases: 500 } }\n"),
    ] {
        assert_eq!(warned(path, before, after), [], "{path}: {after:?}");
    }
    // What a new test takes for granted was never checked without it.
    let proof = "#[kani::proof]\nfn later() {\n    kani::assume(a < b);\n    assert!(a != b);\n}\n";
    assert_eq!(warned("p.rs", "fn c() {}\n", &format!("fn c() {{}}\n{proof}")), []);
    let new = change(&[], &[("tests/a.rs", "#![allow(clippy::unwrap_used)]\n#[test]\nfn a() {}\n")]);
    assert_eq!(warnings(&new), []);
    // A test that moves with its file, or to another file, is still there.
    let moved = change(&[("a.rs", rust), ("b.rs", "fn b() {}\n")], &[("b.rs", &format!("fn b() {{}}\n{rust}"))]);
    assert_eq!(warnings(&moved), []);
}

const SHOP: &str = "\
pub fn total(prices: &[i64]) -> i64 {
    prices.iter().sum()
}

/// Takes the money.
pub fn charge(card: &Card, amount: i64) -> Result<(), Declined> {
    card.take(amount)
}

fn label(n: u32) -> String {
    format!(\"item {n}\")
}
";

#[test]
fn a_few_pieces_are_picked_each_with_a_reason() {
    let after = SHOP.replace("card.take(amount)", "card.take(amount + 1)").replace("item {n}", "thing {n}");
    let c = change(&[("src/shop.rs", SHOP), ("notes.txt", "a\n")], &[("src/shop.rs", &after), ("notes.txt", "b\n")]);
    let all = judge(&c, &[], None, &|_| None);
    let shown = few(&all);
    assert_eq!(shown.len(), 1, "{all:#?}");
    assert_eq!((shown[0].piece.name.as_deref(), &shown[0].reasons[..]), (Some("charge"), &[Reason::Money][..]));
    assert_eq!((shown[0].piece.from, shown[0].piece.to, &shown[0].piece.changed[..]), (5, 8, &[(7, 7)][..]));

    let label = Marked {
        path: "src/shop.rs".into(),
        name: Some("label".into()),
        lines: Some((10, 12)),
        gone: false,
        why: "Printed on every box".into(),
    };
    let marked = judge(&c, &[label], None, &|p| Some(p.name.as_deref() != Some("charge")));
    let shown = few(&marked);
    assert_eq!(shown[0].reasons, [Reason::Marked("Printed on every box".into())]);
    assert_eq!(shown[1].reasons, [Reason::Money, Reason::NotCovered]);
}

#[test]
fn a_function_is_complex_only_next_to_the_others() {
    let body = |n: usize| format!("fn pick(x: u8) -> u8 {{\n{}    x\n}}\n", "    if x > 1 { return 2; }\n".repeat(n));
    let reasons = |n: usize, tenth: Option<u32>| {
        judge(&change(&[], &[("a.rs", &body(n))]), &[], tenth, &|_| Some(true))[0].reasons.clone()
    };
    assert_eq!(reasons(6, Some(6)), [Reason::Complex(6)]);
    assert!(reasons(6, Some(7)).is_empty() && reasons(6, None).is_empty());
    // Three branches are not much, even where the others have none.
    assert!(reasons(3, Some(1)).is_empty());
}

#[test]
fn every_changed_line_is_in_exactly_one_piece() {
    let after =
        SHOP.replace("sum()", "sum::<i64>()").replace("\nfn label", "\nconst A: u8 = 1;\nconst B: u8 = 2;\n\nfn label");
    for f in change(&[("s.rs", SHOP)], &[("s.rs", &after)]) {
        let (added, removed) = f.size();
        let p = pieces(&f);
        assert_eq!(
            (p.iter().map(|p| p.added).sum::<u32>(), p.iter().map(|p| p.removed).sum::<u32>()),
            (added, removed)
        );
        assert_eq!(p.len(), 2, "{p:#?}");
    }
}

#[test]
fn what_a_change_affects_is_listed() {
    let after = SHOP.replace("prices: &[i64])", "prices: &[i64], tax: i64)").replace("fn label", "pub fn label");
    let c = change(
        &[("src/shop.rs", SHOP), ("Cargo.toml", "[dependencies]\nserde = \"1\"\nold = \"2\"\n")],
        &[
            ("src/shop.rs", &after),
            ("Cargo.toml", "[dependencies]\nserde = \"1.1\"\nnew = \"3\"\n"),
            ("deploy/app.yaml", "replicas: 9\nrole: admin\n"),
        ],
    );
    let e = effects(&c);
    let has = |a: Affects, what: &str, breaking: bool| {
        e.iter().any(|e| (e.affects, e.what.as_str(), e.breaking) == (a, what, breaking))
    };
    assert!(has(Affects::PublicInterface, "total", true) && has(Affects::PublicInterface, "label", false), "{e:#?}");
    assert!(!e.iter().any(|e| e.what == "charge"));
    assert!(["serde", "old", "new"].iter().all(|n| has(Affects::Dependencies, n, false)), "{e:#?}");
    assert!(has(Affects::Cost, "replicas", false) && has(Affects::Permissions, "role", false));
}

fn says(o: &Obstacle) -> (Found, Because) {
    (o.found, o.because)
}

#[test]
fn stored_data_that_an_earlier_version_cannot_read_is_found_or_said_to_be_unclear() {
    let sql = |s: &str| {
        let c = change(&[], &[("migrations/1.sql", s)]);
        says(&stored(&c, &effects(&c)))
    };
    let lost = (Found::Found, Because::DataLost);
    assert_eq!(sql("ALTER TABLE a DROP COLUMN b;\n"), lost);
    assert_eq!(sql("CREATE TABLE a (b int);\nDROP TABLE c;\n"), lost);
    assert_eq!(sql("CREATE TABLE a (b int);\n"), (Found::NotFound, Because::DataOnlyAdded));
    let unclear = (Found::NotKnown, Because::DataChanged);
    assert_eq!(sql("UPDATE a SET b = b * 100;\n"), unclear);
    assert_eq!(sql("ALTER TABLE a ADD COLUMN c int NOT NULL;\n"), unclear);
    assert_eq!(sql("SELECT rebuild();\n"), unclear);
    let c = change(&[("a.rs", "fn a() {}")], &[("a.rs", "fn a() { }")]);
    assert_eq!(says(&stored(&c, &effects(&c))), (Found::NotFound, Because::NoStatements));
    let c = change(&[], &[("dump.sql", "a\0b")]);
    assert_eq!(says(&stored(&c, &effects(&c))), (Found::NotKnown, Because::Unread));
}

#[test]
fn code_that_sends_something_outside_is_found_where_it_changed() {
    const MAIL: &str = "import smtp\n\ndef tell(who, text):\n    note = text.strip()\n    smtp.send(who, note)\n\ndef add(a, b):\n    return a + b\n";
    let to = |path: &str, after: &str| sent(&change(&[(path, MAIL)], &[(path, after)]));
    // Another line of the same function, which changes what it sends.
    let o = to("shop/mail.py", &MAIL.replace("strip()", "title()"));
    assert_eq!((says(&o), o.places[0].line), ((Found::Found, Because::Sends), Some(5)));
    let nothing = (Found::NotFound, Because::SendsNothing);
    assert_eq!(says(&to("shop/mail.py", &MAIL.replace("a + b", "b + a"))), nothing);
    // Tests send nothing to anyone. Words in comments and texts are not calls.
    assert_eq!(says(&to("tests/test_mail.py", &MAIL.replace("strip()", "title()"))), nothing);
    let words = change(&[], &[("a.ts", "// fetch(it)\nconst said = \"axios\";\nconst pull_requests = [1];\n")]);
    assert_eq!(says(&sent(&words)), nothing);
    let other = change(&[], &[("mail.rb", "Mail.deliver(x)\n")]);
    assert_eq!(says(&sent(&other)), (Found::NotKnown, Because::Unread));
}

#[test]
fn later_changes_that_build_on_this_one_are_found() {
    let mine = change(&[("a.rs", "fn a() {}\n")], &[("a.rs", "fn a() {}\npub fn round(x: i64) -> i64 {\n    x\n}\n")]);
    let e = effects(&mine);
    let paths =
        |since: &[FileChange]| -> Vec<String> { built_on(&mine, &e, since).into_iter().map(|p| p.path).collect() };
    assert_eq!(paths(&change(&[("a.rs", "x\n")], &[("a.rs", "y\n")])), ["a.rs"]);
    assert_eq!(paths(&change(&[], &[("b.rs", "fn b() -> i64 {\n    crate::a::round(2)\n}\n")])), ["b.rs"]);
    // The same for something that was there, and does something else now.
    let was = "pub fn sum(x: i64) -> i64 {\n    x\n}\npub fn other() {}\n";
    let altered = change(&[("a.rs", was)], &[("a.rs", &was.replace("    x", "    x + 1"))]);
    let uses = |what: &str| change(&[], &[("b.rs", &format!("fn b() {{\n    crate::a::{what}(2);\n}}\n"))]);
    assert_eq!(built_on(&altered, &effects(&altered), &uses("sum")).len(), 1);
    assert_eq!(built_on(&altered, &effects(&altered), &uses("other")), []);
    // It says so, but does not use it.
    assert!(paths(&change(&[], &[("b.rs", "// round it\nfn b() {}\n"), ("c.md", "round\n")])).is_empty());
    // It used something of that name before.
    let old = "fn b() -> i64 {\n    round(2)\n}\n";
    assert!(paths(&change(&[("b.rs", old)], &[("b.rs", &format!("{old}fn c() {{}}\n"))])).is_empty());
}

#[test]
fn any_change_is_read_to_its_end() {
    let real = include_str!("../src/weakened.rs");
    let lines: Vec<&str> = real.lines().collect();
    let mut roll = 11_u64;
    let mut next = |n: usize| {
        roll = roll.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (roll >> 33) as usize % n.max(1)
    };
    for path in ["a.rs", "a.ts", "test_a.py", "a_test.go", "A.java", "A.lean", "M.tla", "M.cfg", "x.toml"] {
        for _ in 0..4 {
            let mut some = lines[..200].to_vec();
            for _ in 0..20 {
                let at = next(some.len());
                match next(3) {
                    0 => drop(some.remove(at)),
                    1 => some.insert(at, lines[next(lines.len())]),
                    _ => some[at] = "}",
                }
            }
            let c = change(&[(path, &lines[..200].join("\n"))], &[(path, &some.join("\n"))]);
            let (added, removed) = c[0].size();
            let p = pieces(&c[0]);
            assert_eq!(
                (p.iter().map(|p| p.added).sum::<u32>(), p.iter().map(|p| p.removed).sum::<u32>()),
                (added, removed)
            );
            let _ = (warnings(&c), effects(&c), judge(&c, &[], Some(4), &|_| Some(false)).len());
        }
    }
}

#[test]
fn a_check_is_shown_with_what_it_says_in_the_code() {
    use evidence::format::{Exit, Format, Handed, read};
    let mut all = common::Objects::new();
    let c = common::commit(
        &mut all,
        &[],
        &[
            (
                "src/lib.rs",
                "#[cfg(kani)]\nmod proofs {\n    /// A cap holds for every number.\n    #[kani::proof]\n    fn a_cap_holds() { assert!(true); }\n}\n",
            ),
            ("test_shop.py", "@given(st.lists())\ndef test_reverse_twice(xs):\n    assert xs == xs\n"),
            ("A.lean", "theorem add_swap (a b : Nat) :\n    a + b = b + a := Nat.add_comm a b\n"),
        ],
    );
    let tree = objects::Source::commit(&all, c).unwrap().tree;
    let of = |format, file: &str, name: &str| {
        let bytes = std::fs::read(format!("{}/tests/real/{file}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let r = read(format, &[Handed { name: file, bytes: &bytes }], Exit::Unknown);
        evidence::statement::of(&all, tree, r.items.iter().find(|i| i.name == name).unwrap()).unwrap().unwrap()
    };
    let kani = of(Format::Kani, "kani.txt", "proofs::a_cap_holds");
    assert!(kani.text.contains("/// A cap holds for every number.") && kani.line == Some(5));
    let py = of(Format::Junit, "pytest.xml", "test_shop::test_reverse_twice");
    assert!(py.property && py.path.as_deref() == Some("test_shop.py"));
    let lean = of(Format::Lean, "lean.txt", "add_swap");
    assert_eq!((lean.text.as_str(), lean.path.as_deref()), ("add_swap (a b : Nat) : a + b = b + a", Some("A.lean")));
}
