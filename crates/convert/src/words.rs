//! Expressions of GitHub Actions, and what they are called here.

use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Value(Value),
    Path(Vec<String>),
    Call(String, Vec<Expr>),
    Not(Box<Expr>),
    Two(&'static str, Box<Expr>, Box<Expr>),
}

const SIGNS: [&str; 15] = ["&&", "||", "==", "!=", "<=", ">=", "<", ">", "!", "(", ")", "[", "]", ",", "."];
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Value(Value),
    Name(String),
    Sign(&'static str),
}
fn tokens(text: &str) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let taken;
        if c == '\'' {
            let mut end = 1;
            loop {
                end += rest[end..].find('\'')?;
                // Two of them are one.
                if !rest[end + 1..].starts_with('\'') {
                    break;
                }
                end += 2;
            }
            out.push(Token::Value(rest[1..end].replace("''", "'").into()));
            taken = end + 1;
        } else if c.is_ascii_digit() {
            taken = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
            out.push(Token::Value(rest[..taken].parse::<serde_json::Number>().ok()?.into()));
        } else if c.is_ascii_alphabetic() || c == '_' {
            taken = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-').unwrap_or(rest.len());
            out.push(match &rest[..taken] {
                "true" => Token::Value(true.into()),
                "false" => Token::Value(false.into()),
                "null" => Token::Value(Value::Null),
                n => Token::Name(n.into()),
            });
        } else {
            let s = SIGNS.iter().find(|s| rest.starts_with(**s))?;
            out.push(Token::Sign(s));
            taken = s.len();
        }
        rest = rest[taken..].trim_start();
    }
    Some(out)
}
struct Parser(Vec<Token>, usize, usize);
impl Parser {
    fn takes(&mut self, sign: &str) -> bool {
        let is = matches!(self.0.get(self.1), Some(Token::Sign(s)) if *s == sign);
        self.1 += usize::from(is);
        is
    }
    fn level(&mut self, n: usize) -> Option<Expr> {
        const LEVELS: [&[&str]; 4] = [&["||"], &["&&"], &["==", "!="], &["<=", ">=", "<", ">"]];
        let Some(signs) = LEVELS.get(n) else { return self.one() };
        let mut left = self.level(n + 1)?;
        while let Some(s) = signs.iter().find(|s| self.takes(s)) {
            left = Expr::Two(s, Box::new(left), Box::new(self.level(n + 1)?));
        }
        Some(left)
    }
    fn one(&mut self) -> Option<Expr> {
        self.2 += 1;
        if self.2 > 500 {
            return None;
        }
        if self.takes("!") {
            return Some(Expr::Not(Box::new(self.one()?)));
        }
        if self.takes("(") {
            let e = self.level(0)?;
            return self.takes(")").then_some(e);
        }
        let t = self.0.get(self.1)?.clone();
        self.1 += 1;
        let name = match t {
            Token::Value(v) => return Some(Expr::Value(v)),
            Token::Name(n) => n,
            Token::Sign(_) => return None,
        };
        if self.takes("(") {
            let mut all = Vec::new();
            while !self.takes(")") {
                all.push(self.level(0)?);
                if !self.takes(",") && !matches!(self.0.get(self.1), Some(Token::Sign(")"))) {
                    return None;
                }
            }
            return Some(Expr::Call(name, all));
        }
        let mut path = vec![name];
        loop {
            if self.takes(".") {
                let Some(Token::Name(n)) = self.0.get(self.1).cloned() else { return None };
                self.1 += 1;
                path.push(n);
            } else if self.takes("[") {
                let Some(Token::Value(Value::String(n))) = self.0.get(self.1).cloned() else { return None };
                self.1 += 1;
                path.push(n);
                if !self.takes("]") {
                    return None;
                }
            } else {
                return Some(Expr::Path(path));
            }
        }
    }
}
/// Nothing if it is not understood.
pub fn read(text: &str) -> Option<Expr> {
    let text = text.trim();
    let text = text.strip_prefix("${{").and_then(|t| t.strip_suffix("}}")).unwrap_or(text);
    if text.len() > 2000 {
        return None;
    }
    let mut p = Parser(tokens(text)?, 0, 0);
    let e = p.level(0)?;
    (p.1 == p.0.len()).then_some(e)
}

/// What a value of theirs is here.
#[derive(Clone, Debug, PartialEq)]
pub enum Here {
    /// Known to Plumbline, such as `event.data.branch`.
    Known(String),
    /// Known where the commands run, as a variable.
    Variable(String),
    Secret(String),
    /// Always the same.
    Fixed(String),
}
pub fn here(path: &[String]) -> Option<Here> {
    let p: Vec<&str> = path.iter().map(String::as_str).collect();
    let known = |s: &str| Some(Here::Known(s.into()));
    let var = |s: &str| Some(Here::Variable(s.into()));
    match p.as_slice() {
        ["github", "ref_name"] => known("event.data.branch"),
        ["github", "sha"] => var("COMMIT"),
        ["github", "event", "pull_request", "number"] | ["github", "event", "number"] => known("event.data.pull"),
        ["github", "actor" | "triggering_actor"] => known("event.actor"),
        ["github", "repository"] => known("event.data.repo"),
        ["github", "run_id" | "run_number"] => var("RUN_ID"),
        ["github", "run_attempt"] => var("STEP_ATTEMPT"),
        ["github", "workspace"] => var("PWD"),
        ["github", "token"] | ["secrets", "GITHUB_TOKEN"] => var("FORGE_TOKEN"),
        ["github", "event", "inputs", n] | ["inputs", n] => known(&format!("inputs.{}", super::id(n))),
        ["matrix", n] => known(&format!("each.{n}")),
        ["needs", j, "outputs", n] => known(&format!("steps.{}.output.{n}", super::id(j))),
        ["steps", s, "outputs", n] => var(&super::variable(&["out", s, n])),
        ["env", n] => var(n),
        ["secrets", n] => Some(Here::Secret((*n).into())),
        ["runner", "os"] => Some(Here::Fixed("Linux".into())),
        ["runner", "arch"] => Some(Here::Fixed("X64".into())),
        ["runner", "temp"] => Some(Here::Fixed("/tmp".into())),
        _ => None,
    }
}

const REF: &str = "github ref";
/// The same as a condition here. Nothing if it says something that has no counterpart. What only
/// says that all went well is left out, because that is what a step waits for anyway.
pub fn condition(e: &Expr) -> Option<String> {
    use Expr::*;
    let quoted = |s: &str| (!s.contains('\'')).then(|| format!("'{s}'"));
    let is = |e: &Expr, name: &str| matches!(e, Path(p) if p.join(" ") == name);
    let words = |e: &Expr| match e {
        Value(serde_json::Value::String(s)) => Some(s.clone()),
        _ => None,
    };
    Some(match e {
        Value(serde_json::Value::String(s)) => quoted(s)?,
        Value(v) => v.to_string(),
        Path(p) => match here(p)? {
            Here::Known(k) => k,
            _ => return None,
        },
        Not(e) => format!("!({})", condition(e)?),
        Two(op @ ("==" | "!="), a, b) => {
            let (a, b) = if words(a).is_some() { (b, a) } else { (a, b) };
            if is(a, REF) {
                let r = words(b)?;
                let place = match (r.strip_prefix("refs/heads/"), r.strip_prefix("refs/tags/")) {
                    (Some(b), _) => format!("event.data.branch {op} {}", quoted(b)?),
                    (_, Some(t)) => format!("event.data.tag {op} {}", quoted(t)?),
                    _ => return None,
                };
                return Some(place);
            }
            if is(a, "github event_name") {
                return Some(match words(b)?.as_str() {
                    // Tags are pushed as well there.
                    "push" if *op == "==" => "event.kind in ['branch.moved', 'tag.moved']".into(),
                    "push" => "!(event.kind in ['branch.moved', 'tag.moved'])".into(),
                    "pull_request" | "pull_request_target" => format!("event.kind {op} 'pull.tried'"),
                    "release" => format!("event.kind {op} 'release.published'"),
                    // Neither has an event of its own kind.
                    _ => return None,
                });
            }
            if let (Path(p), Some(r)) = (&**a, words(b))
                && let ["needs", j, "result"] = p.iter().map(String::as_str).collect::<Vec<_>>()[..]
            {
                let state = match r.as_str() {
                    "success" => "succeeded",
                    "failure" => "failed",
                    "cancelled" => "cancelled",
                    "skipped" => "skipped",
                    _ => return None,
                };
                return Some(format!("steps.{}.state {op} '{state}'", super::id(j)));
            }
            format!("{} {op} {}", part(a)?, part(b)?)
        }
        Two(op, a, b) => format!("{} {op} {}", part(a)?, part(b)?),
        Call(f, all) => match (f.to_ascii_lowercase().as_str(), &all[..]) {
            ("contains", [list, one]) => format!("{} in {}", part(one)?, part(list)?),
            ("startswith", [a, b]) if is(a, REF) => {
                let r = words(b)?;
                match (r.strip_prefix("refs/heads/"), r.strip_prefix("refs/tags/")) {
                    (Some(""), _) => "event.data.branch != null".into(),
                    (_, Some("")) => "event.data.tag != null".into(),
                    (Some(b), _) => format!("event.data.branch matches {}", quoted(&format!("{b}*"))?),
                    (_, Some(t)) => format!("event.data.tag matches {}", quoted(&format!("{t}*"))?),
                    _ => return None,
                }
            }
            ("startswith", [a, b]) => format!("{} matches {}", part(a)?, quoted(&format!("{}*", words(b)?))?),
            ("endswith", [a, b]) => format!("{} matches {}", part(a)?, quoted(&format!("*{}", words(b)?))?),
            _ => return None,
        },
    })
}
fn part(e: &Expr) -> Option<String> {
    let text = condition(e)?;
    Some(if matches!(e, Expr::Two(..)) { format!("({text})") } else { text })
}

/// When a job or a step runs, besides its condition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Success,
    Failure,
    Always,
}
/// Takes `failure()` and its like out of a condition, where they are all that has to hold or one of
/// the things that have to.
pub fn apart(e: Expr) -> Option<(After, Option<Expr>)> {
    match e {
        Expr::Call(f, all) if all.is_empty() => match f.to_ascii_lowercase().as_str() {
            "success" => Some((After::Success, None)),
            "failure" => Some((After::Failure, None)),
            "always" => Some((After::Always, None)),
            _ => None,
        },
        // Anything but cancelled is what cleanup is for as well.
        Expr::Not(e) if matches!(&*e, Expr::Call(f, _) if f.eq_ignore_ascii_case("cancelled")) => {
            Some((After::Always, None))
        }
        Expr::Two("&&", a, b) => {
            let ((x, a), (y, b)) = (apart(*a)?, apart(*b)?);
            let after = match (x, y) {
                (After::Success, z) | (z, After::Success) => z,
                (x, y) if x == y => x,
                _ => return None,
            };
            let both = match (a, b) {
                (Some(a), Some(b)) => Some(Expr::Two("&&", Box::new(a), Box::new(b))),
                (a, b) => a.or(b),
            };
            Some((after, both))
        }
        e if says(&e) => None,
        e => Some((After::Success, Some(e))),
    }
}
fn says(e: &Expr) -> bool {
    match e {
        Expr::Call(f, all) => {
            ["success", "failure", "always", "cancelled"].contains(&f.to_ascii_lowercase().as_str())
                || all.iter().any(says)
        }
        Expr::Not(e) => says(e),
        Expr::Two(_, a, b) => says(a) || says(b),
        _ => false,
    }
}

/// The parts of a text: as it is, or an expression in it.
pub fn pieces(text: &str) -> Vec<Result<&str, &str>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("${{") {
        let Some(end) = rest[at..].find("}}") else { break };
        if at > 0 {
            out.push(Ok(&rest[..at]));
        }
        out.push(Err(rest[at + 3..at + end].trim()));
        rest = &rest[at + end + 2..];
    }
    if !rest.is_empty() {
        out.push(Ok(rest));
    }
    out
}
