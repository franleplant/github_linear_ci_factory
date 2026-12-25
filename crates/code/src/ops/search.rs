//! Searching code, and going from a name to where it is defined and used.

use super::find;
use crate::model::Repo;
use crate::packs::fault;
use crate::search::{About, Defines, Place, TOGETHER, about, visible};
use ::search::{Doc, Query as Search, Wanted};
use kernel::*;
use objects::Oid;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use symbols::Language;

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SearchIn {
    /// Words that all have to be in a file, and files that have them side by side come first, `"text with spaces"` or `/a regular expression/`.
    /// `symbol:name` finds definitions and `path:name` files. Narrow it down with `repo:`, `path:`,
    /// `-path:` and `lang:`. Large and small letters are the same unless you add `case:yes`.
    pub query: String,
    /// `next` of the page before.
    #[serde(default)]
    pub after: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Match {
    pub repo: String,
    pub repo_name: String,
    /// The commit it was found in, which may be a moment behind the branch.
    pub commit: Oid,
    pub path: String,
    /// The first few lines that match. None in a search for files.
    pub lines: Vec<MatchedLine>,
    /// How many more lines of the file match.
    pub more: usize,
    /// In a search for a symbol, what was found.
    pub symbol: Option<Definition>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct MatchedLine {
    pub line: u32,
    /// The line, or the part of a long one that matches.
    pub text: String,
    /// Where in the text it matches, from and to, counted as JavaScript does.
    pub at: Vec<Span>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Span {
    pub from: usize,
    pub to: usize,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Definition {
    pub name: String,
    pub kind: Defines,
    /// What it is inside of, such as the class of a method.
    pub inside: String,
    pub line: u32,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct SearchOut {
    pub items: Vec<Match>,
    /// Give it as `after` for more. Absent if everything was looked through.
    pub next: Option<String>,
    /// Repositories that are not ready to be searched yet, which takes a moment after the first push.
    pub waiting: Vec<String>,
}

const PAGE: usize = 30;
const LINES: usize = 5;
/// How much is read for one page. A search that finds little then goes on from there.
const ENOUGH: usize = 64 << 20;
const FILES: usize = 5000;
/// Longer files are looked at last for where a name is used.
const LONG: usize = 128 << 10;

/// A line with matches, cut around the first if it is long.
fn show(data: &[u8], line: u32, at: &[(usize, usize)]) -> MatchedLine {
    let text = data.split(|b| *b == b'\n').nth(line as usize - 1).unwrap_or_default();
    let first = at.first().map_or(0, |a| a.0);
    let from = if text.len() > 400 { first.saturating_sub(100) } else { 0 };
    let to = (from + 400).min(text.len());
    let long = |b: &[u8]| String::from_utf8_lossy(b).encode_utf16().count();
    let part = &text[from..to];
    let at = at.iter().filter(|a| a.0 >= from && a.1 <= to);
    MatchedLine {
        line,
        text: String::from_utf8_lossy(part).trim_end().to_owned(),
        at: at.map(|a| Span { from: long(&text[from..a.0]), to: long(&text[from..a.1]) }).collect(),
    }
}
fn shown(p: &Place, path: &str) -> Match {
    let (repo, repo_name) = (p.repo.id.clone(), p.repo.name.clone());
    Match { repo, repo_name, commit: p.index.commit, path: path.into(), lines: vec![], more: 0, symbol: None }
}
fn defined(name: &str, a: About) -> Definition {
    Definition { name: name.into(), kind: a.kind, inside: a.inside, line: a.line }
}
/// Whether a definition is what someone means who writes a name, perhaps with what it is inside of.
/// Best first: exactly, but for the size of letters, or only as a part of it.
fn fits(name: &str, a: &About, wanted: &str) -> Option<u8> {
    let (inside, last) = wanted.rsplit_once('.').map_or((None, wanted), |(i, l)| (Some(i), l));
    if inside.is_some_and(|i| a.inside != i && !a.inside.ends_with(&format!(".{i}"))) {
        return None;
    }
    if name == last {
        Some(0)
    } else if name.eq_ignore_ascii_case(last) {
        Some(1)
    } else {
        name.to_lowercase().contains(&last.to_lowercase()).then_some(2)
    }
}

operation!(SearchCode: SearchIn => SearchOut, "code.search", "Search code", "Searches the default branch of every repository you can read: text, regular expressions, file paths, and definitions by name.");
impl Query for SearchCode {
    fn run(v: &View, i: SearchIn) -> Result<SearchOut, Fault> {
        let q = Search::read(&i.query).map_err(Fault::invalid)?;
        let mut out = SearchOut { items: vec![], next: None, waiting: vec![] };
        // What fits best comes first, wherever it is, so everything is gone through more than once: for
        // the words side by side and then for the rest, and for a name as written, in other sizes of
        // letters, and as a part of others.
        let rounds: u8 = match (&q.symbol, q.together()) {
            (Some(_), _) => 3,
            (None, Some(_)) => 2,
            _ => 1,
        };
        // Where the page before stopped: a round, a repository, one part of its index, and a file in that.
        let mut start = i.after.as_deref().map(|a| {
            let mut parts = a.rsplitn(4, '/');
            let mut number = || parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or_default();
            let (file, part) = (number(), number());
            let repo = parts.next().unwrap_or_default().to_owned();
            (parts.next().and_then(|n| n.parse::<u8>().ok()).unwrap_or_default(), repo, part, file as u32)
        });
        let (mut bytes, mut files) = (0, 0);
        let repos = visible(v, &q.repos)?;
        for (round, repo) in (0..rounds).flat_map(|r| repos.iter().map(move |repo| (r, repo))) {
            if start.as_ref().is_some_and(|s| s.0 != round || s.1 != repo.id) {
                continue;
            }
            let from = start.take();
            let Some(mut p) = Place::open(v, repo.clone())? else {
                if round == 0 {
                    out.waiting.push(repo.name.clone());
                }
                continue;
            };
            let side_by_side = q.together().filter(|_| round == 0);
            let mut todo = Vec::new();
            for (n, part, gone) in p.parts() {
                if from.as_ref().is_some_and(|f| n < f.2) {
                    continue;
                }
                let begin = from.as_ref().filter(|f| f.2 == n).map_or(0, |f| f.3);
                let all = match &q.symbol {
                    Some(s) if round < 2 => part.defining(s.rsplit('.').next().unwrap_or_default()),
                    _ => part.matching(side_by_side.unwrap_or(&q).plan()),
                };
                let mut some: Vec<u32> =
                    all.map_err(fault)?.into_iter().filter(|d| *d >= begin && !gone.contains(d)).collect();
                some.sort_unstable();
                some.dedup();
                todo.extend(some.chunks(TOGETHER).map(|c| (n, c.to_vec())));
            }
            for (n, some) in todo {
                for (d, doc) in some.iter().zip(p.some(n, &some)?) {
                    if out.items.len() >= PAGE || bytes > ENOUGH || files > FILES && q.wanted() == Wanted::Text {
                        out.next = Some(format!("{round}/{}/{n}/{d}", p.repo.id));
                        return Ok(out);
                    }
                    if !q.covers(&doc.path) {
                        continue;
                    }
                    match (q.wanted(), &q.symbol) {
                        (Wanted::Symbols, Some(s)) => {
                            for x in &doc.names {
                                if let Some(a) = about(x)
                                    && fits(&x.name, &a, s) == Some(round)
                                {
                                    out.items.push(Match { symbol: Some(defined(&x.name, a)), ..shown(&p, &doc.path) });
                                }
                            }
                        }
                        (Wanted::Text, _) if doc.text => {
                            let data = p.text(v, &doc)?;
                            files += 1;
                            bytes += data.len();
                            let best = q.together().and_then(|t| t.lines(&data));
                            if q.together().is_some() && best.is_some() != (round == 0) {
                                continue;
                            }
                            if let Some(all) = q.lines(&data) {
                                let first = best.as_ref().unwrap_or(&all).iter().take(LINES);
                                let lines: Vec<_> = first.map(|(l, at)| show(&data, *l, at)).collect();
                                let more = all.len().saturating_sub(lines.len());
                                out.items.push(Match { lines, more, ..shown(&p, &doc.path) });
                            }
                        }
                        (Wanted::Files, _) => out.items.push(shown(&p, &doc.path)),
                        _ => {}
                    }
                }
            }
        }
        Ok(out)
    }
}

#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NameIn {
    pub repo: String,
    /// The name, such as `pay` or `Wallet.pay`.
    pub name: String,
    /// The file it was read in, which decides the language and what is nearest.
    #[serde(default)]
    pub path: Option<String>,
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct NameOut {
    /// Where it is defined, the likeliest first.
    pub defined: Vec<Match>,
    /// Where else it is written in code, in this repository.
    pub used: Vec<Match>,
    /// There are more uses than are listed.
    pub more: bool,
}
/// How far apart two files are: how many folders lie between them.
fn far(a: &str, b: &str) -> usize {
    let (a, b): (Vec<&str>, Vec<&str>) = (a.split('/').collect(), b.split('/').collect());
    let same = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    a.len() + b.len() - 2 * same
}
operation!(LookUp: NameIn => NameOut, "code.look_up", "Look up name", "Where a name is defined and where it is used, for Rust, TypeScript, JavaScript, Python, Go, Java and Lean. Goes by names and not by types, so it lists every definition with that name, the likeliest first.");
impl Query for LookUp {
    fn run(v: &View, i: NameIn) -> Result<NameOut, Fault> {
        let repo = find(v, &i.repo)?;
        let name = i.name.trim().replace("::", ".");
        let last = name.rsplit('.').next().unwrap_or_default().to_owned();
        if last.is_empty() || last.len() > 200 || last.contains(char::is_whitespace) {
            return Err(Fault::invalid("Give one name, such as pay or Wallet.pay."));
        }
        let language = i.path.as_deref().and_then(Language::of);
        let meets = |path: &str| {
            let theirs = Language::of(path);
            theirs.is_some_and(|t| language.is_none_or(|l| l.meets(t)))
        };
        let near = |path: &str| i.path.as_deref().map_or(0, |p| far(p, path));
        let mut out = NameOut { defined: vec![], used: vec![], more: false };
        let id = repo.id.clone();
        let Some(mut here) = Place::open(v, repo)? else { return Ok(out) };
        out.defined = definitions(&here, &name, &last, meets)?;
        if out.defined.is_empty() {
            for r in visible(v, &[])?.into_iter().filter(|r: &Repo| r.id != id) {
                if let Some(p) = Place::open(v, r)? {
                    out.defined.extend(definitions(&p, &name, &last, meets)?);
                }
                if out.defined.len() > PAGE {
                    break;
                }
            }
        }
        out.defined.sort_by_cached_key(|m| (near(&m.path), m.path.clone()));
        out.defined.truncate(PAGE);

        let quoted = format!("{last:?} case:yes");
        let q = Search::read(&quoted).map_err(Fault::invalid)?;
        let mut docs = Vec::new();
        for (_, part, gone) in here.parts() {
            let all = part.matching(q.plan()).map_err(fault)?;
            let all: Vec<u32> = all.into_iter().filter(|d| !gone.contains(d)).collect();
            for some in all.chunks(TOGETHER) {
                docs.extend(part.some(some).map_err(fault)?.into_iter().filter(|d| meets(&d.path)));
            }
        }
        docs.sort_by_cached_key(|d| (near(&d.path), d.path.clone()));
        // Nearest first, but very long files last: a program wrote most of them, and one takes as long
        // as a hundred others.
        let mut todo: VecDeque<(Doc, bool)> = docs.into_iter().map(|d| (d, false)).collect();
        let (mut bytes, mut parsed) = (0, 0);
        while let Some((d, late)) = todo.pop_front() {
            if out.used.len() >= PAGE || bytes > ENOUGH / 4 || parsed > ENOUGH / 16 {
                out.more = true;
                break;
            }
            let data = here.text(v, &d)?;
            bytes += data.len();
            // Most files have the letters only, and not the name.
            if q.lines(&data).is_none() {
                continue;
            }
            if data.len() > LONG && !late {
                todo.push_back((d, true));
                continue;
            }
            parsed += data.len();
            let text = String::from_utf8_lossy(&data);
            let defined: Vec<u32> =
                d.names.iter().filter(|x| x.name == last).filter_map(about).map(|a| a.line).collect();
            let mut found = symbols::mentions(&d.path, &text, &last);
            found.retain(|m| !defined.contains(&m.line));
            found.dedup_by_key(|m| m.line);
            if found.is_empty() {
                continue;
            }
            let lines: Vec<&str> = text.lines().collect();
            let line = |m: &symbols::Mention| {
                let t = lines.get(m.line as usize - 1).copied().unwrap_or_default();
                let from = t.char_indices().nth(m.column as usize).map_or(0, |c| c.0);
                show(&data, m.line, &[(from, (from + last.len()).min(t.len()))])
            };
            let more = found.len().saturating_sub(LINES);
            let lines = found.iter().take(LINES).map(line).collect();
            out.used.push(Match { lines, more, ..shown(&here, &d.path) });
        }
        out.used.sort_by_cached_key(|m| (near(&m.path), m.path.clone()));
        Ok(out)
    }
}
fn definitions(p: &Place, name: &str, last: &str, meets: impl Fn(&str) -> bool) -> Result<Vec<Match>, Fault> {
    let mut out = Vec::new();
    for (n, part, gone) in p.parts() {
        for d in part.defining(last).map_err(fault)?.into_iter().filter(|d| !gone.contains(d)) {
            let doc = p.doc(n, d)?;
            for x in doc.names.iter().filter(|_| meets(&doc.path)) {
                if let Some(a) = about(x)
                    && fits(&x.name, &a, name) == Some(0)
                {
                    out.push(Match { symbol: Some(defined(&x.name, a)), ..shown(p, &doc.path) });
                }
            }
        }
    }
    Ok(out)
}
