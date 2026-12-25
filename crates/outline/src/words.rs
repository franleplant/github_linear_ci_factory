//! What a part says about itself, in the words of its own files.

/// The first thing that a file says about the part it introduces, with its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    pub text: String,
    pub line: u32,
}

/// Longer ones are cut at the end of a sentence, or of a word.
const LONG: usize = 400;

/// Files of a part that may say what it is, the best first, by their path inside it.
pub fn introduces(path: &str) -> Option<usize> {
    let lower = path.to_lowercase();
    let known = [
        "src/lib.rs",
        "src/main.rs",
        "lib.rs",
        "mod.rs",
        "__init__.py",
        "doc.go",
        "index.ts",
        "index.tsx",
        "index.js",
        "src/index.ts",
        "src/index.tsx",
        "src/index.js",
        "package-info.java",
        "cargo.toml",
        "package.json",
        "pyproject.toml",
        "readme.md",
        "readme",
        "readme.txt",
        "readme.rst",
    ];
    known.iter().position(|k| *k == lower)
}

/// What a file that [`introduces`] a part says about it. Nothing, if it says nothing.
pub fn of(path: &str, text: &str) -> Option<Words> {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    let lines = || (1_u32..).zip(text.lines());
    let found = match name.as_str() {
        "cargo.toml" | "pyproject.toml" => {
            let mut inside = false;
            lines().find_map(|(n, l)| {
                let l = l.trim();
                if l.starts_with('[') {
                    inside = matches!(l, "[package]" | "[project]");
                }
                let (k, v) = l.split_once('=')?;
                let v = v.trim().strip_prefix('"')?.strip_suffix('"')?;
                (inside && k.trim() == "description").then(|| (n, v.to_owned()))
            })
        }
        "package.json" => {
            let v: serde_json::Value = serde_json::from_str(text).ok()?;
            let said = v["description"].as_str()?.to_owned();
            let line = lines().find(|(_, l)| l.trim_start().starts_with("\"description\"")).map_or(1, |l| l.0);
            Some((line, said))
        }
        n if n.starts_with("readme") => paragraph(lines().filter(|(_, l)| !l.trim_start().starts_with("<!--")), true)
            .map(|(n, t)| (n, unlinked(&t))),
        n if n.ends_with(".rs") => {
            let said = lines().skip_while(|(_, l)| l.trim().is_empty()).take_while(|(_, l)| l.starts_with("//!"));
            paragraph(said.map(|(n, l)| (n, &l[3..])), true).map(|(n, t)| (n, unlinked(&t)))
        }
        n if n.ends_with(".py") => {
            let (first, l) = lines().find(|(_, l)| !l.trim().is_empty() && !l.starts_with('#'))?;
            let quotes = ["\"\"\"", "'''"].into_iter().find(|q| l.trim_start().starts_with(q))?;
            let start = text.lines().take(first as usize - 1).map(|l| l.len() + 1).sum::<usize>();
            let rest = text.get(start..)?.split_once(quotes)?.1;
            let said = rest.split(quotes).next().unwrap_or_default();
            paragraph((first..).zip(said.lines()), false)
        }
        // A comment before anything else.
        _ => {
            let mut said = Vec::new();
            let mut block = false;
            for (n, l) in lines() {
                let t = l.trim();
                if block || t.starts_with("/*") {
                    block = !t.ends_with("*/");
                    said.push((n, t.trim_start_matches("/*").trim_end_matches("*/").trim_start_matches('*')));
                } else if let Some(c) = t.strip_prefix("//") {
                    said.push((n, c));
                } else if !t.is_empty() || !said.is_empty() {
                    break;
                }
            }
            paragraph(said.into_iter(), false)
        }
    };
    let (line, text) = found?;
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let any = text.chars().any(char::is_alphabetic) && !is_legal(&text);
    any.then(|| Words { text: cut(text), line })
}

/// The first lines that belong together and are no heading, picture, list or table.
fn paragraph<'a>(lines: impl Iterator<Item = (u32, &'a str)>, markdown: bool) -> Option<(u32, String)> {
    let mut out: Option<(u32, String)> = None;
    let mut fenced = false;
    let mut before = "";
    for (n, l) in lines {
        let t = l.trim();
        let rule = t.len() > 2 && t.chars().all(|c| matches!(c, '=' | '-' | '*' | '~'));
        if markdown && t.starts_with("```") {
            fenced = !fenced;
        }
        let other = markdown
            && (fenced
                || rule
                || t.starts_with(['#', '|', '<', '>'])
                || t.starts_with("![")
                || t.starts_with("[![")
                || t.starts_with("```")
                // Where a link leads that is written elsewhere: `[name]: https://…`.
                || t.starts_with('[') && t.contains("]: "));
        match &mut out {
            None if t.is_empty() || other => {}
            None => out = Some((n, t.to_owned())),
            // A line under it makes the first one a heading.
            Some((_, text)) if markdown && rule && text == before => out = None,
            Some(_) if t.is_empty() || other => break,
            Some((_, text)) => {
                text.push(' ');
                text.push_str(t);
            }
        }
        before = t;
    }
    out
}
/// Text without where its links lead, which means nothing outside of its file.
fn unlinked(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let Some((name, after)) = after.split_once(']') else {
            out.push('[');
            rest = after;
            continue;
        };
        out.push_str(name);
        let target = after.strip_prefix('(').and_then(|a| a.split_once(')'));
        let target = target.or_else(|| after.strip_prefix('[').and_then(|a| a.split_once(']')));
        rest = target.map_or(after, |a| a.1);
    }
    out + rest
}
/// Many files begin with a license and not with what they are.
fn is_legal(text: &str) -> bool {
    let l = text.to_lowercase();
    ["copyright", "license", "spdx", "eslint", "@ts-", "use strict", "generated"]
        .iter()
        .any(|w| l.get(..80.min(l.len())).unwrap_or(&l).contains(w))
}
fn cut(text: String) -> String {
    if text.chars().count() <= LONG {
        return text;
    }
    let short: String = text.chars().take(LONG).collect();
    match short.rfind(". ") {
        Some(end) => short[..=end].to_owned(),
        None => format!("{}…", short.rsplit_once(' ').map_or(short.as_str(), |s| s.0)),
    }
}
