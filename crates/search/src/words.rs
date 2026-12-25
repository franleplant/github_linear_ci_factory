//! What someone writes to search for something.

use crate::Plan;
use objects::paths;
use regex::bytes::{Regex, RegexBuilder};
use std::collections::BTreeSet;

/// What kind of thing is looked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wanted {
    /// Lines with some text.
    Text,
    /// Places where a name is defined.
    Symbols,
    /// Files by their path.
    Files,
}

/// A search, such as `retry path:src lang:rust` or `/fn \w+_all/ repo:payments`.
#[derive(Clone, Debug)]
pub struct Query {
    /// All of them have to be in a file, each in some line.
    texts: Vec<Regex>,
    plan: Plan,
    /// Its words side by side, in the order they were written, if there are several.
    together: Option<Box<Query>>,
    /// A name that is defined.
    pub symbol: Option<String>,
    pub repos: Vec<String>,
    /// Each with whether files that it covers are wanted, or left out.
    paths: Vec<(String, bool)>,
    /// Endings of files.
    endings: Option<BTreeSet<&'static str>>,
}

/// The number of a line, and where in it something is, from and to, in bytes.
pub type Line = (u32, Vec<(usize, usize)>);

/// What languages are called here, and how their files end.
const LANGUAGES: &[(&str, &[&str])] = &[
    ("c", &["c", "h"]),
    ("cpp", &["cc", "cpp", "cxx", "h", "hh", "hpp"]),
    ("csharp", &["cs"]),
    ("css", &["css", "scss", "less"]),
    ("go", &["go"]),
    ("html", &["html", "htm"]),
    ("java", &["java"]),
    ("javascript", &["js", "mjs", "cjs", "jsx"]),
    ("json", &["json"]),
    ("kotlin", &["kt", "kts"]),
    ("lean", &["lean"]),
    ("markdown", &["md", "markdown"]),
    ("php", &["php"]),
    ("python", &["py", "pyi"]),
    ("ruby", &["rb"]),
    ("rust", &["rs"]),
    ("shell", &["sh", "bash", "zsh"]),
    ("sql", &["sql"]),
    ("swift", &["swift"]),
    ("tla", &["tla"]),
    ("toml", &["toml"]),
    ("typescript", &["ts", "tsx", "mts", "cts"]),
    ("yaml", &["yaml", "yml"]),
];

/// Splits at spaces, except inside quotes and slashes. Each part has the word before a colon, if
/// that is one of ours, and how it was written.
#[derive(Debug, PartialEq)]
enum Part {
    Plain(String),
    Pattern(String),
    With(&'static str, String),
}
const WORDS: [&str; 6] = ["repo", "path", "-path", "lang", "symbol", "case"];
fn parts(text: &str) -> Result<Vec<Part>, String> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let word = WORDS.iter().find(|w| rest.strip_prefix(**w).is_some_and(|r| r.starts_with(':')));
        if let Some(w) = word {
            rest = &rest[w.len() + 1..];
        }
        let (value, pattern) = match rest.chars().next() {
            Some(q @ ('"' | '/')) if q == '"' || word.is_none() => {
                let mut value = String::new();
                let mut escaped = false;
                let mut end = None;
                for (i, c) in rest.char_indices().skip(1) {
                    match c {
                        _ if escaped => {
                            // In a pattern, only the slash loses its backslash.
                            if c != q {
                                value.push('\\');
                            }
                            value.push(c);
                            escaped = false;
                        }
                        '\\' => escaped = true,
                        c if c == q => {
                            end = Some(i + 1);
                            break;
                        }
                        c => value.push(c),
                    }
                }
                match end {
                    // `/usr/bin` is a path and not a pattern.
                    Some(e) if q == '"' || rest[e..].chars().next().is_none_or(char::is_whitespace) => {
                        rest = &rest[e..];
                        (value, q == '/')
                    }
                    _ if q == '/' => (word_of(&mut rest), false),
                    _ => {
                        return Err(
                            "A quotation mark is missing at the end of a text. Add it, or take out the one before."
                                .into(),
                        );
                    }
                }
            }
            _ => (word_of(&mut rest), false),
        };
        out.push(match word {
            Some(w) => Part::With(w, value),
            None if pattern => Part::Pattern(value),
            None => Part::Plain(value),
        });
        rest = rest.trim_start();
    }
    Ok(out)
}
fn word_of(rest: &mut &str) -> String {
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let (a, b) = rest.split_at(end);
    *rest = b;
    a.to_owned()
}

fn regex(s: &str, any_case: bool) -> Result<Regex, String> {
    let r = RegexBuilder::new(s).case_insensitive(any_case).multi_line(true).size_limit(4 << 20).build();
    r.map_err(|e| match e {
        regex::Error::CompiledTooBig(_) => format!("The pattern {s} is too large. Search for less at once."),
        _ => format!("{s} is not a pattern that can be read. To search for it as it is, put it in quotation marks."),
    })
}

impl Query {
    /// Reads a search, or says what is wrong with it.
    pub fn read(text: &str) -> Result<Query, String> {
        if text.len() > 1000 {
            return Err("A search has at most 1,000 characters.".into());
        }
        let mut q = Query {
            texts: vec![],
            plan: Plan::Any,
            together: None,
            symbol: None,
            repos: vec![],
            paths: vec![],
            endings: None,
        };
        let mut sources = Vec::new();
        let mut plain = true;
        let mut any_case = true;
        for p in parts(text)? {
            match p {
                Part::Plain(t) | Part::With(_, t) if t.is_empty() => {}
                Part::Plain(t) => sources.push(regex::escape(&t)),
                Part::Pattern(t) => {
                    plain = false;
                    sources.push(t);
                }
                Part::With("repo", t) => q.repos.push(t),
                Part::With("path", t) => q.paths.push((t, true)),
                Part::With("-path", t) => q.paths.push((t, false)),
                Part::With("symbol", t) => q.symbol = Some(t.replace("::", ".")),
                Part::With("case", t) => any_case = t != "yes",
                Part::With(_, t) => {
                    let t = t.to_lowercase();
                    let found = LANGUAGES.iter().find(|(n, e)| *n == t || e.contains(&t.as_str()));
                    let Some((_, endings)) = found else {
                        let all: Vec<&str> = LANGUAGES.iter().map(|l| l.0).collect();
                        return Err(format!(
                            "{t} is not a language that can be searched for. These are: {}.",
                            all.join(", ")
                        ));
                    };
                    q.endings.get_or_insert_default().extend(endings.iter());
                }
            }
        }
        for s in &sources {
            q.texts.push(regex(s, any_case)?);
        }
        let plans = sources.iter().map(|s| Plan::pattern(s, any_case).unwrap_or(Plan::Any));
        let names = q.symbol.iter().map(|s| Plan::name(s.rsplit('.').next().unwrap_or_default()));
        // Of a pattern, only what stands in it as it is.
        let odd = |c: char| !c.is_ascii_alphanumeric() && !matches!(c, '.' | '-' | '_');
        let paths = q
            .paths
            .iter()
            .filter(|p| p.1)
            .map(|(p, _)| if p.contains('*') { Plan::all(p.split(odd).map(Plan::path)) } else { Plan::path(p) });
        let endings = q.endings.iter().map(|all| Plan::one(all.iter().map(|e| Plan::path(&format!(".{e}")))));
        q.plan = Plan::all(plans.chain(names).chain(paths).chain(endings));
        if q.texts.is_empty() && q.symbol.is_none() && q.paths.iter().all(|p| !p.1) {
            return Err("Write what to look for: some text, /a pattern/, symbol:name or path:name.".into());
        }
        if q.symbol.is_some() && !q.texts.is_empty() {
            return Err("Search for a symbol by itself, or with repo:, path: and lang:.".into());
        }
        if plain && sources.len() > 1 {
            let phrase = sources.join("[ \\t]+");
            let plan = Plan::all([Plan::pattern(&phrase, any_case).unwrap_or(Plan::Any), q.plan.clone()]);
            q.together = Some(Box::new(Query { texts: vec![regex(&phrase, any_case)?], plan, ..q.clone() }));
        }
        Ok(q)
    }
    pub fn wanted(&self) -> Wanted {
        match (&self.symbol, self.texts.is_empty()) {
            (Some(_), _) => Wanted::Symbols,
            (None, false) => Wanted::Text,
            (None, true) => Wanted::Files,
        }
    }
    /// The same search for its words side by side, which is what most people mean by several.
    pub fn together(&self) -> Option<&Query> {
        self.together.as_deref()
    }
    /// Which files can have what is looked for.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }
    /// Whether to look in a file, by its path.
    pub fn covers(&self, path: &str) -> bool {
        let ending = path.rsplit('/').next().and_then(|n| n.rsplit_once('.')).map_or("", |n| n.1);
        if self.endings.as_ref().is_some_and(|e| !e.contains(ending)) {
            return false;
        }
        let low = path.to_lowercase();
        self.paths.iter().all(|(p, wanted)| {
            let is = if p.contains('*') { paths::covers(p, path) } else { low.contains(&p.to_lowercase()) };
            is == *wanted
        })
    }
    /// The lines that have what is looked for, from 1, each with where in it that is, in bytes.
    /// None if anything is missing.
    pub fn lines(&self, data: &[u8]) -> Option<Vec<Line>> {
        let mut all: Vec<(usize, usize)> = Vec::new();
        for r in &self.texts {
            let mut found = r.find_iter(data).filter(|m| !m.is_empty()).take(1000).peekable();
            found.peek()?;
            all.extend(found.map(|m| (m.start(), m.end())));
        }
        all.sort_unstable();
        let mut out: Vec<Line> = Vec::new();
        let (mut line, mut start) = (1, 0);
        for (from, to) in all {
            while let Some(n) = data[start..from].iter().position(|b| *b == b'\n') {
                start += n + 1;
                line += 1;
            }
            let end = data[from..].iter().position(|b| *b == b'\n').map_or(data.len(), |n| from + n);
            let at = (from - start, to.min(end) - start);
            match out.last_mut() {
                Some((l, places)) if *l == line => {
                    // Two that meet are shown as one.
                    match places.last_mut() {
                        Some(last) if last.1 >= at.0 => last.1 = last.1.max(at.1),
                        _ => places.push(at),
                    }
                }
                _ => out.push((line, vec![at])),
            }
        }
        Some(out)
    }
}
