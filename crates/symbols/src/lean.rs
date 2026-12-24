//! Lean, whose syntax programs can extend, so no fixed grammar reads all of it. What defines
//! something begins a line with one of a few words, and that is what is looked for.

use crate::{Kind, Mention, Symbol};

/// The text with comments and quoted text blanked out, so that places stay what they were.
pub fn code_only(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let at = |i: usize, s: &str| s.chars().enumerate().all(|(n, x)| c.get(i + n) == Some(&x));
    let blank = |out: &mut String, x: char| out.push(if x == '\n' { '\n' } else { ' ' });
    while i < c.len() {
        if at(i, "--") {
            while i < c.len() && c[i] != '\n' {
                out.push(' ');
                i += 1;
            }
        } else if at(i, "/-") {
            // Comments can be inside comments.
            let mut deep = 0;
            while i < c.len() {
                let step = if at(i, "/-") {
                    deep += 1;
                    2
                } else if at(i, "-/") {
                    deep -= 1;
                    2
                } else {
                    1
                };
                for _ in 0..step {
                    blank(&mut out, c[i]);
                    i += 1;
                }
                if deep == 0 {
                    break;
                }
            }
        } else if c[i] == '"' {
            blank(&mut out, c[i]);
            i += 1;
            while i < c.len() {
                let (x, last) = (c[i], c[i] == '"');
                blank(&mut out, x);
                i += 1;
                if last {
                    break;
                }
                if x == '\\' && i < c.len() {
                    blank(&mut out, c[i]);
                    i += 1;
                }
            }
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

const BEFORE: [&str; 9] =
    ["private", "protected", "noncomputable", "partial", "unsafe", "nonrec", "scoped", "local", "public"];
fn kind(word: &str) -> Option<Kind> {
    Some(match word {
        "theorem" | "lemma" => Kind::Theorem,
        "def" | "opaque" => Kind::Function,
        "abbrev" => Kind::Alias,
        "structure" | "inductive" | "coinductive" => Kind::Type,
        "class" => Kind::Interface,
        "axiom" => Kind::Constant,
        _ => return None,
    })
}
fn is_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\'' | '.' | '!' | '?' | '«' | '»') || ('₀'..='ₜ').contains(&c)
}

/// The words a line begins with, without attributes such as `@[simp]`.
fn words(line: &str) -> Vec<&str> {
    let mut l = line;
    while let Some(rest) = l.trim_start().strip_prefix("@[") {
        l = rest.split_once(']').map_or("", |(_, r)| r);
    }
    l.split_whitespace().collect()
}

pub fn symbols(text: &str) -> Vec<Symbol> {
    let code = code_only(text);
    let lines: Vec<&str> = code.lines().collect();
    let mut out: Vec<Symbol> = Vec::new();
    // Namespaces, and sections, which have an end too.
    let mut open: Vec<Option<String>> = Vec::new();
    let mut last_open: Option<usize> = None;
    let mut filled = 0;
    for (n, line) in (1_u32..).zip(&lines) {
        let begins = line.starts_with(|c: char| !c.is_whitespace());
        if begins && let Some(i) = last_open.take() {
            out[i].to = filled;
        }
        if !line.trim().is_empty() {
            filled = n;
        }
        if !begins {
            continue;
        }
        let words = words(line);
        let mut w = words.iter().copied().skip_while(|w| BEFORE.contains(w));
        let (Some(first), next) = (w.next(), w.next()) else { continue };
        match first {
            "namespace" => open.push(next.map(str::to_owned)),
            "section" | "mutual" => open.push(None),
            "end" => drop(open.pop()),
            _ => {}
        }
        // `class inductive` is one thing, and its name comes after.
        let (first, next) =
            if first == "class" && next == Some("inductive") { (first, w.next()) } else { (first, next) };
        let (Some(kind), Some(next)) = (kind(first), next) else { continue };
        let name: String = next.chars().take_while(|c| is_name(*c)).collect();
        let name = name.trim_end_matches('.');
        if name.is_empty() {
            continue;
        }
        let mut inside: Vec<String> = open.iter().flatten().flat_map(|o| o.split('.').map(str::to_owned)).collect();
        let mut parts: Vec<&str> = name.split('.').collect();
        let short = parts.pop().unwrap_or(name).to_owned();
        inside.extend(parts.into_iter().map(str::to_owned));
        last_open = Some(out.len());
        out.push(Symbol { name: short, kind, inside, line: n, from: n, to: n });
    }
    if let Some(i) = last_open {
        out[i].to = filled;
    }
    out
}

pub fn mentions(text: &str, name: &str) -> Vec<Mention> {
    if !text.contains(name) {
        return vec![];
    }
    let mut out = Vec::new();
    for (n, line) in (1_u32..).zip(code_only(text).lines()) {
        let c: Vec<char> = line.chars().collect();
        let mut i = 0;
        while i < c.len() {
            if !is_name(c[i]) || c[i] == '.' {
                i += 1;
                continue;
            }
            let start = i;
            while i < c.len() && is_name(c[i]) && c[i] != '.' {
                i += 1;
            }
            if c[start..i].iter().collect::<String>() == name {
                out.push(Mention { line: n, column: start as u32 });
            }
        }
    }
    out
}
