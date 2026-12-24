//! The parts of small repositories, written out by hand.
#![allow(clippy::unwrap_used)]

use outline::{Layout, words};
use std::collections::{BTreeMap, BTreeSet};

fn layout(files: &[(&str, &str)]) -> Layout {
    let texts: BTreeMap<String, String> = files
        .iter()
        .filter(|f| outline::layout::is_wanted(f.0))
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect();
    Layout::new(files.iter().map(|f| f.0.to_owned()).collect::<BTreeSet<_>>(), &texts)
}
fn parts(l: &Layout) -> Vec<String> {
    l.parts.iter().map(|p| format!("{} {}", p.path, p.files)).collect()
}

#[test]
fn packages_are_parts_and_so_are_the_folders_beside_them() {
    let l = layout(&[
        ("Cargo.toml", "[workspace]\n"),
        (
            "crates/pay/Cargo.toml",
            "[package]\nname = \"shop-pay\"\n[dependencies]\nserde = \"1\"\nstock.workspace = true\n",
        ),
        ("crates/pay/src/lib.rs", ""),
        ("crates/stock/Cargo.toml", "[package]\nname = \"stock\"\n[dev-dependencies]\nshop-pay = \"1\"\n"),
        ("crates/stock/src/lib.rs", ""),
        ("crates/README.md", ""),
        ("docs/a.md", ""),
        ("web/package.json", "{\"name\": \"shop-web\"}"),
        ("web/src/a.ts", ""),
        ("web/node_modules/x/package.json", "{\"name\": \"x\"}"),
        (".github/x.yml", ""),
    ]);
    assert_eq!(parts(&l), [" 3", "crates/pay 2", "crates/stock 2", "docs 1", "web 3"]);
    let pay = &l.parts[1];
    assert_eq!(pay.package.as_deref(), Some("shop-pay"));
    let said = ("crates/stock".to_owned(), ("crates/pay/Cargo.toml".to_owned(), 5));
    assert_eq!(pay.declared, BTreeMap::from([said]));
    let from = "crates/stock/src/lib.rs";
    assert_eq!(l.leads_to(from, "shop_pay::Wallet").as_deref(), Some("crates/pay"));
    assert_eq!(l.leads_to(from, "serde::Serialize"), None);
    let l = layout(&[
        ("a/Cargo.toml", "[package]\nname = \"a\"\n"),
        ("a/src/b.rs", ""),
        ("b/Cargo.toml", "[package]\nname = \"b\"\n"),
    ]);
    assert_eq!(l.leads_to("a/src/lib.rs", "b::c"), None, "it is a module of its own");
}

#[test]
fn one_package_is_divided_by_its_folders() {
    let l = layout(&[
        ("Cargo.toml", "[package]\nname = \"shop\"\n"),
        ("src/main.rs", ""),
        ("src/pay/mod.rs", ""),
        ("src/pay/card.rs", ""),
        ("src/stock/mod.rs", ""),
        ("tests/a.rs", ""),
    ]);
    assert_eq!(parts(&l), [" 1", "src 1", "src/pay 2", "src/stock 1", "tests 1"]);
    let from = "src/stock/mod.rs";
    assert_eq!(l.leads_to(from, "crate::pay::card::Card").as_deref(), Some("src/pay/card.rs"));
    assert_eq!(l.leads_to(from, "crate::pay::Wallet").as_deref(), Some("src/pay"));
    assert_eq!(l.part_of("src/pay/card.rs"), "src/pay");
    assert_eq!(l.part_of("src/payments.rs"), "src");
}

#[test]
fn names_lead_to_files_in_each_language() {
    let l = layout(&[
        ("web/package.json", "{\"name\": \"@shop/web\"}"),
        ("web/src/a.ts", ""),
        ("web/src/api/index.ts", ""),
        ("web/src/api/client.ts", ""),
        ("ui/package.json", "{\"name\": \"@shop/ui\"}"),
        ("shop/__init__.py", ""),
        ("shop/prices.py", ""),
        ("shop/deep/__init__.py", ""),
        ("shop/deep/more.py", ""),
        ("tools/run.py", ""),
        ("go/go.mod", "module example.com/shop\n"),
        ("go/pay/pay.go", ""),
        ("j/src/main/java/com/shop/pay/Wallet.java", ""),
        ("j/src/main/java/com/shop/Main.java", ""),
        ("spec/Shop/Pay.lean", ""),
        ("spec/Main.lean", ""),
    ]);
    let to = |from: &str, name: &str| l.leads_to(from, name);
    for (from, name, expected) in [
        ("web/src/a.ts", "./api/client", "web/src/api/client.ts"),
        ("web/src/a.ts", "./api/client.js", "web/src/api/client.ts"),
        ("web/src/api/client.ts", "../api", "web/src/api"),
        ("web/src/a.ts", "@shop/ui/button", "ui"),
        ("tools/run.py", "shop.prices.total", "shop/prices.py"),
        ("shop/deep/more.py", "..prices.total", "shop/prices.py"),
        ("shop/deep/more.py", ".more", "shop/deep/more.py"),
        ("go/main.go", "example.com/shop/pay", "go/pay"),
        ("j/src/main/java/com/shop/Main.java", "com.shop.pay.Wallet.of", "j/src/main/java/com/shop/pay/Wallet.java"),
        ("spec/Main.lean", "Shop.Pay", "spec/Shop/Pay.lean"),
    ] {
        assert_eq!(to(from, name).as_deref(), Some(expected), "{name} in {from}");
    }
    for (from, name) in [
        ("web/src/a.ts", "react"),
        ("web/src/a.ts", "../../../out"),
        ("web/src/a.ts", "./missing"),
        ("tools/run.py", "os.path"),
        ("go/main.go", "example.com/shopping/pay"),
        ("j/src/main/java/com/shop/Main.java", "java.util.List"),
        ("spec/Main.lean", "Lean.Elab"),
    ] {
        assert_eq!(to(from, name), None, "{name} in {from}");
    }
}

#[test]
fn parts_are_introduced_in_their_own_words() {
    let of = |path: &str, text: &str| words::of(path, text).map(|w| (w.line, w.text));
    let some = |n: u32, t: &str| Some((n, t.to_owned()));
    assert_eq!(
        of("a/src/lib.rs", "//! Takes money\n//! from cards.\n//!\n//! More.\nuse a;"),
        some(1, "Takes money from cards.")
    );
    assert_eq!(of("a/src/lib.rs", "use a;\n"), None);
    assert_eq!(of("lib.rs", "//! Has [`Work`] and [more](crate::more).\n"), some(1, "Has `Work` and more."));
    assert_eq!(
        of(
            "lib.rs",
            "//! [![a]](https://a)\n//!\n//! [a]: https://img/a\n//! [b]: https://img/b\n//!\n//! Sells [cakes][C]\n//! (sweet).\n"
        ),
        some(6, "Sells cakes (sweet).")
    );
    assert_eq!(of("README.md", "Sells [cakes](c.md) and [tea][1].\n"), some(1, "Sells cakes and tea."));
    assert_eq!(
        of("README.md", "# Shop\n\n[![x](y)](z)\n\nSells *cakes*\nonline.\n\n- a\n"),
        some(5, "Sells *cakes* online.")
    );
    assert_eq!(of("README.md", "Shop\n====\n\nSells cakes.\n"), some(4, "Sells cakes."));
    assert_eq!(of("Cargo.toml", "[package]\nname = \"a\"\ndescription = \"Sells cakes\"\n"), some(3, "Sells cakes"));
    assert_eq!(of("package.json", "{\n \"description\": \"Sells\"\n}"), some(2, "Sells"));
    assert_eq!(of("__init__.py", "# coding\n\"\"\"Sells cakes.\n\nMore.\"\"\"\n"), some(2, "Sells cakes."));
    assert_eq!(of("index.ts", "/**\n * Sells cakes.\n */\nexport {}"), some(2, "Sells cakes."));
    assert_eq!(of("doc.go", "// Copyright 2020 Someone\npackage a\n"), None);
    let long = format!("{} End.", "Word word. ".repeat(60));
    let cut = of("README.md", &long).unwrap().1;
    assert!(cut.len() <= 400 && cut.ends_with("word."), "{cut}");
}

proptest::proptest! {
    /// Every file is in exactly one part, and what a name leads to is there.
    #[test]
    fn every_file_is_in_one_part(
        files in proptest::collection::btree_set("(a|b|src|crates)(/(a|b|src)){0,3}/(x.rs|y.ts|z.py|Cargo.toml|package.json)", 0..30),
        name in "(\\./|\\.\\./|crate::|a|b|\\.|::|/){1,6}",
    ) {
        let all: Vec<(&str, &str)> = files.iter().map(|f| (f.as_str(), "[package]\nname = \"a\"\n")).collect();
        let l = layout(&all);
        proptest::prop_assert_eq!(l.parts.iter().map(|p| p.files).sum::<usize>(), files.len());
        for f in &files {
            let p = l.part_of(f);
            proptest::prop_assert!(outline::layout::is_in(f, p) && l.parts.iter().any(|q| q.path == p));
            if let Some(to) = l.leads_to(f, &name) {
                proptest::prop_assert!(l.part_of(&to) == p || l.may_lead(f, &name), "{} in {}", name, f);
                proptest::prop_assert!(to.is_empty() || files.contains(&to) || files.iter().any(|f| f.starts_with(&format!("{to}/"))), "{} in {} leads to {}", name, f, to);
            }
        }
    }
}
