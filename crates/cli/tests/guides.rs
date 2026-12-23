//! The guides are correct (QUAL-13): each example is run against the real server, and every
//! operation has one. An area added without a guide fails here.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{OWNER, Said, Server, run};
use std::collections::{BTreeMap, BTreeSet};

/// As much of a shell as the examples use: words, quotes, `$NAME`, `NAME=$(…)`, a variable for
/// one command, and comments.
struct Shell {
    env: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
}

impl Shell {
    fn words(&self, line: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut chars = line.chars().peekable();
        let mut quote = None;
        while let Some(c) = chars.next() {
            match (quote, c) {
                (None, ' ') => words.extend(word.take()),
                (None, '#') if word.is_none() => break,
                (None, '\'' | '"') => {
                    quote = Some(c);
                    word.get_or_insert_default();
                }
                (Some(q), c) if c == q => quote = None,
                (Some('"') | None, '\\') => word.get_or_insert_default().extend(chars.next()),
                (Some('"') | None, '$') => {
                    let mut name = String::new();
                    while let Some(n) = chars.next_if(|n| n.is_ascii_alphanumeric() || *n == '_') {
                        name.push(n);
                    }
                    let value = self.names.get(&name).unwrap_or_else(|| panic!("${name} is not set in: {line}"));
                    word.get_or_insert_default().push_str(value);
                }
                (_, c) => word.get_or_insert_default().push(c),
            }
        }
        assert!(quote.is_none(), "a quote is not closed in: {line}");
        words.extend(word);
        words
    }

    /// Runs one line. Also gives the operation it was for.
    fn line(&mut self, line: &str) -> (Said, String) {
        let mut line = line.trim();
        let mut keep = None;
        if let Some((name, rest)) = line.split_once("=$(") {
            keep = Some(name.to_owned());
            line = rest.strip_suffix(')').unwrap_or_else(|| panic!("no closing bracket: {rest}"));
        }
        let mut env = self.env.clone();
        let mut words = self.words(line);
        while let Some((name, value)) = words[0].split_once('=') {
            env.insert(name.into(), value.into());
            words.remove(0);
        }
        assert_eq!(words.remove(0), "plumbline", "{line}");
        let said = run(&words, "", &env);
        if let Some(name) = keep {
            self.names.insert(name, said.out.trim_end().to_owned());
        }
        let mut plain = words.iter().filter(|w| !w.starts_with("--"));
        let op = plain.next().zip(plain.next()).map(|(a, b)| format!("{a}.{}", b.replace('-', "_")));
        (said, op.unwrap_or_default())
    }
}

fn examples(text: &str) -> impl Iterator<Item = &str> {
    text.split("```sh\n").skip(1).filter_map(|b| b.split("\n```").next()).flat_map(str::lines)
}

/// Shown only as refused, until what they need is there. Take them out then, and show them working.
const NOT_YET: &[(&str, &str)] = &[
    ("tickets.hand_back", "needs a pull request, and there are none yet"),
    ("tickets.guidance", "needs a repository with files in it, and guides push nothing"),
];

#[test]
fn every_example_in_the_guides_works() {
    let mut shown = BTreeSet::new();
    let mut ran = 0;
    for (page, text) in docs::PAGES.iter().filter(|(p, _)| p.starts_with("guide/")) {
        // Each guide starts in an organization with one team and nothing in it.
        let server = Server::start();
        assert_eq!(server.run(&["access", "create-team", "Core", "core"]).code, 0);
        let folder = std::env::temp_dir().join(format!("plumbline-guide-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut env = server.env();
        env.insert("PLUMBLINE_FOLDER".into(), folder.display().to_string());
        let mut shell = Shell { env, names: [("TOKEN".to_owned(), OWNER.to_owned())].into() };
        for line in examples(text).filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
            let (said, op) = shell.line(line);
            server.nothing_answers();
            let refused = line.contains("# refused");
            assert_eq!(said.code, u8::from(refused), "{page}: {line}\n{}{}", said.out, said.err);
            ran += 1;
            if !refused || NOT_YET.iter().any(|(o, _)| *o == op) {
                shown.insert(op);
            }
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
    println!("{ran} examples");
    let registry = app::registry();
    let missing: Vec<&&str> = registry.ops.keys().filter(|o| !shown.contains(**o)).collect();
    assert!(
        missing.is_empty(),
        "No example of {missing:?}. Add one that works to docs/guide/AREA.md, in a ```sh block, then run `cargo xtask generate`."
    );
}

#[test]
fn every_area_has_a_guide_that_starts_by_saying_what_it_is() {
    let pages: BTreeMap<&str, &str> = docs::PAGES.iter().copied().collect();
    let areas: BTreeSet<&str> = app::registry().ops.keys().map(|o| o.split('.').next().unwrap()).collect();
    for area in areas {
        for page in [format!("guide/{area}"), format!("reference/{area}")] {
            let text = pages.get(page.as_str());
            assert!(
                text.is_some(),
                "docs/{page}.md is missing. A guide is written by whoever builds the area; `cargo xtask generate` makes the reference."
            );
        }
        let guide = pages[format!("guide/{area}").as_str()];
        let mut lines = guide.lines();
        assert!(lines.next().unwrap().starts_with("# "), "guide/{area} starts with its title");
        assert!(lines.nth(1).unwrap().ends_with('.'), "guide/{area} says in a sentence what the area is");
    }
}

#[test]
fn links_between_pages_lead_somewhere() {
    let pages: BTreeSet<&str> = docs::PAGES.iter().map(|(p, _)| *p).collect();
    for (page, text) in docs::PAGES {
        for link in text.split("](").skip(1).filter_map(|l| l.split(')').next()) {
            if link.starts_with("http") || link.starts_with('#') {
                continue;
            }
            let link = link.split('#').next().unwrap();
            let here = page.split('/').next().unwrap();
            let to = link.trim_end_matches(".md");
            let to = to.strip_prefix("../").map_or_else(|| format!("{here}/{to}"), Into::into);
            assert!(pages.contains(to.as_str()), "{page} links to {link}");
        }
    }
}
