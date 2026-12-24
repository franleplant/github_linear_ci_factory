//! Compared with looking in every file.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::disallowed_methods)]

use objects::{Kind, Object, Oid};
use proptest::prelude::*;
use search::{Builder, Doc, Named, Query, Segment, Wanted, is_text, merge};

fn id(t: &str) -> Oid {
    Object::new(Kind::Blob, t.as_bytes().to_vec()).id()
}
fn build(files: &[(String, String)]) -> Segment<Vec<u8>> {
    let mut b = Builder::default();
    for (path, text) in files {
        let names = text.split_whitespace().filter(|w| w.len() > 3);
        let names = names.map(|w| Named { name: w.into(), about: vec![w.len() as u8] }).collect();
        b.add(path, id(text), Some(text.as_bytes()), names);
    }
    Segment::open(b.finish()).unwrap()
}
/// Files found through the index, by what is in them.
fn through(s: &Segment<Vec<u8>>, q: &Query, text: impl Fn(&Doc) -> String) -> Vec<String> {
    let docs = s.matching(q.plan()).unwrap().into_iter().map(|n| s.doc(n).unwrap());
    docs.filter(|d| q.lines(text(d).as_bytes()).is_some()).map(|d| d.path).collect()
}

/// Few letters, so that much is alike, and some that have several forms.
fn text(most: usize) -> impl Strategy<Value = String> {
    let c = prop_oneof![
        8 => prop::sample::select(vec!['a', 'b', 'c', 'k', 's', 'A', 'K', ' ']),
        1 => prop::sample::select(vec!['é', 'É', '\u{212a}', 'ſ', '\n', '0']),
    ];
    prop::collection::vec(c, 0..most).prop_map(|v| v.into_iter().collect())
}
fn pattern() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        4 => "[abcksAKé]{1,4}",
        1 => Just(".".to_owned()),
        1 => Just("[ab]".to_owned()),
        1 => Just("[^a]".to_owned()),
        1 => Just("\\w".to_owned()),
        1 => Just("\\b".to_owned()),
        1 => Just("(?i:ak)".to_owned()),
    ];
    leaf.prop_recursive(4, 24, 4, |inner| {
        prop_oneof![
            4 => prop::collection::vec(inner.clone(), 1..4).prop_map(|v| v.concat()),
            2 => prop::collection::vec(inner.clone(), 1..4).prop_map(|v| format!("(?:{})", v.join("|"))),
            1 => inner.clone().prop_map(|p| format!("(?:{p})*")),
            1 => inner.clone().prop_map(|p| format!("(?:{p})+")),
            1 => inner.prop_map(|p| format!("({p}){{1,3}}")),
        ]
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn the_index_never_hides_a_file_that_matches(
        texts in prop::collection::vec(text(30), 1..12),
        p in pattern(),
        exact in any::<bool>(),
        cut in 0usize..12,
        gone in prop::collection::btree_set(0usize..12, 0..4),
    ) {
        let files: Vec<(String, String)> = texts.into_iter().enumerate().map(|(i, t)| (format!("{i}"), t)).collect();
        let written = format!("/{p}/{}", if exact { " case:yes" } else { "" });
        let Ok(q) = Query::read(&written) else { return Ok(()) };
        let of = |d: &Doc| files[d.path.parse::<usize>().unwrap()].1.clone();
        let expected: Vec<String> =
            files.iter().filter(|f| q.lines(f.1.as_bytes()).is_some()).map(|f| f.0.clone()).collect();
        prop_assert_eq!(&through(&build(&files), &q, of), &expected);

        // The same from two parts put together, without files that are gone.
        let (a, b) = files.split_at(cut.min(files.len()));
        let (a, b) = (build(a), build(b));
        let there = |path: &str| !gone.contains(&path.parse::<usize>().unwrap());
        let both = Segment::open(merge(&[&a, &b], |_, d| there(&d.path)).unwrap()).unwrap();
        let expected: Vec<String> = expected.into_iter().filter(|p| there(p)).collect();
        prop_assert_eq!(&through(&both, &q, of), &expected);
        let left: Vec<(String, String)> = files.iter().filter(|f| there(&f.0)).cloned().collect();
        prop_assert_eq!(both.docs().unwrap(), build(&left).docs().unwrap());
    }

    /// Names and paths have the same promise, also where a letter has another small form.
    #[test]
    fn names_and_paths_are_never_hidden(
        files in prop::collection::vec((prop::collection::vec(text(8), 1..4), prop::collection::vec(text(8), 0..4)), 1..12),
        looked in text(5),
        glob in any::<bool>(),
        numbers in prop::collection::btree_set(0u32..12, 0..12),
    ) {
        let mut b = Builder::default();
        for (path, names) in &files {
            let names = names.iter().map(|n| Named { name: n.clone(), about: vec![] }).collect();
            b.add(&format!("{}.rs", path.join("/")), id("x"), None, names);
        }
        let s = Segment::open(b.finish()).unwrap();
        let docs = s.docs().unwrap();
        let all: Vec<u32> = numbers.into_iter().filter(|n| *n < s.count()).collect();
        prop_assert_eq!(s.some(&all).unwrap(), all.iter().map(|n| docs[*n as usize].clone()).collect::<Vec<_>>());

        let looked: String = looked.split_whitespace().collect();
        let small = looked.to_lowercase();
        if let Ok(q) = Query::read(&format!("symbol:{looked}")) && !looked.is_empty() {
            let can = s.matching(q.plan()).unwrap();
            for (n, d) in (0..).zip(&docs) {
                let has = d.names.iter().any(|x| x.name.to_lowercase().contains(&small));
                prop_assert!(!has || can.contains(&n), "{looked} in {d:?}");
            }
        }
        let written = if glob { format!("path:*{looked}* lang:rust") } else { format!("path:{looked}") };
        if let Ok(q) = Query::read(&written) {
            let can = s.matching(q.plan()).unwrap();
            for (n, d) in (0..).zip(&docs) {
                prop_assert!(!q.covers(&d.path) || can.contains(&n), "{written} in {d:?}");
            }
        }
    }

    #[test]
    fn a_damaged_part_is_an_error_and_not_a_crash(
        texts in prop::collection::vec(text(20), 1..5), at in any::<prop::sample::Index>(), to in any::<u8>(), cut in any::<prop::sample::Index>(),
    ) {
        let mut b = Builder::default();
        for t in &texts {
            b.add("a", id(t), Some(t.as_bytes()), vec![Named { name: "abc".into(), about: vec![] }]);
        }
        let mut data = b.finish();
        let i = at.index(data.len());
        data[i] = to;
        data.truncate(data.len() - cut.index(data.len()) / 4);
        read_all(data);
    }
}

/// Reads a part of the index in every way there is, whatever comes of it.
fn read_all(data: Vec<u8>) {
    let Ok(s) = Segment::open(data) else { return };
    let _ = s.docs();
    let _ = s.defining("abc");
    let _ = s.some(&(0..s.count().min(9)).collect::<Vec<_>>());
    let _ = merge(&[&s, &s], |_, _| true);
    for n in s.matching(Query::read("abc").unwrap().plan()).unwrap_or_default() {
        let _ = s.doc(n);
    }
}

/// A length can say more than all memory there is.
#[test]
fn a_damaged_length_never_asks_for_more_than_is_there() {
    let mut b = Builder::default();
    b.add("a", id("abc"), Some(b"abc abcd"), vec![Named { name: "abc".into(), about: vec![] }]);
    let whole = b.finish();
    for at in 0..=whole.len() - 8 {
        for says in [1 << 50, u64::MAX / 2, u64::MAX - 7, u64::MAX] {
            let mut data = whole.clone();
            data[at..at + 8].copy_from_slice(&u64::to_le_bytes(says));
            read_all(data);
        }
    }
}

#[test]
fn a_name_is_found_among_many() {
    let files: Vec<(String, String)> = (0..2000).map(|i| (format!("f{i}"), format!("name{i} Shared"))).collect();
    let s = build(&files);
    assert_eq!(s.defining("NAME1234").unwrap(), [1234]);
    assert_eq!(s.defining("shared").unwrap().len(), 2000);
    assert_eq!(s.defining("nothing").unwrap(), [] as [u32; 0]);
    assert_eq!(s.doc(1234).unwrap().names[0].about, [8]);
    // Hardly anything needs to be looked at for a word that is rare.
    let q = Query::read("name1234").unwrap();
    assert!(s.matching(q.plan()).unwrap().len() < 20);
    for q in ["symbol:Name1234", "path:F1234", "shared path:f1234"] {
        let q = Query::read(q).unwrap();
        assert!(s.matching(q.plan()).unwrap().len() < 20);
    }
}

#[test]
fn a_search_is_read_as_people_write_it() {
    let q = |t: &str| Query::read(t).unwrap();
    let all = q(r#"retry "two words" /fn \w+\/x/ repo:pay path:src/ -path:*.min.js lang:rust"#);
    assert_eq!((all.wanted(), all.repos.as_slice()), (Wanted::Text, &["pay".to_owned()][..]));
    assert!(all.covers("src/a.rs") && !all.covers("lib/a.rs") && !all.covers("src/a.go"));
    let text = b"Retry\ntwo words fn a/x\n";
    assert_eq!(all.lines(text), Some(vec![(1, vec![(0, 5)]), (2, vec![(0, 9), (10, 16)])]));
    assert_eq!(all.lines(b"retry two words"), None);
    assert_eq!(q("Retry case:yes").lines(b"retry"), None);
    assert_eq!(q("a.b").lines(b"axb"), None);
    assert_eq!(q("/usr/bin").lines(b"/usr/bin"), Some(vec![(1, vec![(0, 8)])]));
    assert_eq!(q("symbol:Wallet::pay").symbol.as_deref(), Some("Wallet.pay"));
    assert_eq!(q("path:*.min.js").wanted(), Wanted::Files);
    assert!(!q("x -path:*.min.js").covers("lib/a.min.js"));
    for bad in ["", "  ", "/(/", "\"open", "lang:klingon x", "repo:x", "symbol:a b"] {
        assert!(Query::read(bad).is_err(), "{bad}");
    }
    assert!(is_text(b"abc") && !is_text(b"a\0c"));
}
