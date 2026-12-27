//! What test programs print when nobody asked them for a report, read from real runs of each. The
//! files are in `tests/real/printed`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use evidence::format::printed::read;
use evidence::format::{Ended, Exit, Report};
use std::path::PathBuf;

fn text(name: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/real");
    std::fs::read_to_string(at.join(format!("printed/{name}.txt")))
        .or_else(|_| std::fs::read_to_string(at.join(name)))
        .unwrap()
}
fn one(name: &str) -> Report {
    let mut all = read(&text(name), Exit::Failure);
    assert_eq!(all.len(), 1, "{name}: {all:#?}");
    all.remove(0)
}
/// Each test, with a mark for how it ended.
fn said(r: &Report) -> Vec<String> {
    let mark = |e| match e {
        Ended::Passed => '+',
        Ended::Failed => '-',
        Ended::Undecided => '?',
    };
    r.items.iter().map(|i| format!("{}{}", mark(i.ended), i.name)).collect()
}

fn is(name: &str, tool: &str, all: &[&str]) {
    let r = one(name);
    assert_eq!((r.tool.as_str(), said(&r)), (tool, all.iter().map(|a| (*a).to_owned()).collect()), "{name}");
}
fn why<'a>(r: &'a Report, name: &str) -> &'a str {
    r.items.iter().find(|i| i.name == name).and_then(|i| i.why.as_deref()).unwrap()
}

#[test]
fn programs_that_name_each_test_are_read_test_by_test() {
    let node = [
        "+adds up the lines",
        "+shipping::costs nothing from 50",
        "-shipping::costs 5 below 50",
        "?shipping::is not decided for islands",
        "?shipping::todo",
    ];
    is("node-tap", "node --test", &node);
    is("node-spec", "node --test", &node);
    is(
        "vitest-v",
        "Vitest",
        &[
            "+v/cart.test.ts::adds up",
            "-v/cart.test.ts::shipping::is free from 50",
            "?v/cart.test.ts::shipping::islands",
            "+v/cart.test.ts::shipping::costs 5",
            "+v/other.test.ts::other works",
        ],
    );
    is(
        "jest-v",
        "Jest",
        &[
            "+j/cart.test.js::adds up",
            "-j/cart.test.js::shipping::is free from 50",
            "+j/cart.test.js::shipping::costs 5",
            "?j/cart.test.js::shipping::islands",
            "+j/other.test.js::other works",
        ],
    );
    is(
        "mocha",
        "Mocha",
        &[
            "+top",
            "+cart::adds up",
            "-cart::shipping::is free from 50",
            "?cart::shipping::islands",
            "+cart::shipping::slow",
        ],
    );
    is("pw-list", "Playwright", &["+p/a.spec.ts::adds up", "-p/a.spec.ts::cart::ships", "?p/a.spec.ts::cart::islands"]);
    is(
        "pytest-v",
        "pytest",
        &[
            "+test_cart.py::test_adds",
            "+test_cart.py::test_count[1]",
            "-test_cart.py::test_count[2]",
            "+test_cart.py::TestShipping::test_free",
            "?test_cart.py::test_islands",
            "?test_cart.py::test_known",
            "+tests/test_other.py::test_other",
        ],
    );
    is("ut-v", "unittest", &["+test_x.T.test_a", "-test_x.T.test_b", "?test_x.T.test_c"]);
    let go = "example.com/shop/cart.Test";
    is(
        "go-v",
        "go test",
        &[
            &format!("+{go}Total"),
            &format!("-{go}Ship"),
            &format!("-{go}Ship/free_from_50"),
            &format!("+{go}Ship/ok"),
            &format!("?{go}Skip"),
        ],
    );
    assert!(said(&one("cargo-test.txt")).len() > 1);
}

#[test]
fn programs_that_name_only_files_are_read_file_by_file_and_say_so() {
    is("vitest", "Vitest", &["+v/other.test.ts", "-v/cart.test.ts", "-v/cart.test.ts::shipping::is free from 50"]);
    is("jest", "Jest", &["-j/cart.test.js", "-j/cart.test.js::shipping::is free from 50", "+j/other.test.js"]);
    is("pytest", "pytest", &["-test_cart.py::test_count[2]", "-test_cart.py", "+tests/test_other.py"]);
    is("pytest-q", "pytest", &["-test_cart.py::test_count[2]", "-all tests"]);
    is("ut", "unittest", &["-test_x.T.test_b", "-all tests"]);
    is("pw-dot", "Playwright", &["-p/a.spec.ts::cart::ships", "-all tests"]);
    is("rspec", "RSpec", &["-spec/cart_spec.rb::Cart shipping is free from 50", "-all tests"]);
    let other = one("vitest").items.remove(0);
    assert_eq!(other.cases, Some(1));
    assert_eq!(other.limits, ["The output does not name each test. Run vitest with --reporter=verbose to see each."]);
    let ok = read(&text("go-pass"), Exit::Success).remove(0);
    assert_eq!(said(&ok), ["+example.com/shop/ok"], "a package without tests says nothing");
}

#[test]
fn a_failed_test_comes_with_what_it_said() {
    for (file, name, said) in [
        ("node-tap", "shipping::costs 5 below 50", "5 == 6"),
        ("node-spec", "shipping::costs 5 below 50", "5 == 6"),
        ("vitest", "v/cart.test.ts::shipping::is free from 50", "expected 5 to be +0"),
        ("jest", "j/cart.test.js::shipping::is free from 50", "Received: 5"),
        ("mocha", "cart::shipping::is free from 50", "5 == 0"),
        ("pw-dot", "p/a.spec.ts::cart::ships", "Received: 1"),
        ("pytest", "test_cart.py::test_count[2]", "assert 2 < 2"),
        ("ut", "test_x.T.test_b", "AssertionError: 1 != 2"),
        ("go", "example.com/shop/cart.TestShip/free_from_50", "want 0, got 5"),
        ("rspec", "spec/cart_spec.rb::Cart shipping is free from 50", "expect(5).to eq 0"),
    ] {
        assert!(why(&one(file), name).contains(said), "{file}: {}", why(&one(file), name));
    }
}

#[test]
fn what_stops_early_or_fails_without_a_reason_never_counts_as_a_pass() {
    for name in [
        "node-tap",
        "node-spec",
        "vitest",
        "vitest-v",
        "jest",
        "jest-v",
        "mocha",
        "pw-list",
        "pytest",
        "pytest-v",
        "ut-v",
    ] {
        let all = text(name);
        let start: String = all.lines().take(all.lines().count() / 5).map(|l| format!("{l}\n")).collect();
        assert!(read(&start, Exit::Failure).is_empty(), "{name}");
    }
    // The tests passed, and something after them failed.
    assert!(said(&one("vitest-one")).iter().all(|s| s.starts_with('?')));
    assert!(said(&one("go-pass")).iter().all(|s| s.starts_with('?')));
    // Text that only looks a little like results.
    for text in
        ["", "ok\n", "PASS all good\n", "5 passed in review\n", "\u{2713} done 3ms\n", "Ran 5 tests in a hurry\nOK\n"]
    {
        assert_eq!(read(text, Exit::Success), [], "{text}");
    }
}
