//! Conditions and `{{ }}` values: a small language with no loops, no calls out, and an answer for
//! every input, so a condition can be explained as well as decided (WF-19).
//!
//! ```text
//! event.data.branch == 'main' && steps.test.state != 'failed'
//! 'bug' in event.data.labels || event.actor matches 'dep*'
//! ```

use serde_json::Value;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Value(Value),
    /// Something looked up by name. What is not there is null.
    Path(Vec<String>),
    List(Vec<Expr>),
    Not(Box<Expr>),
    Two(Op, Box<Expr>, Box<Expr>),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    Or,
    And,
    Equal,
    NotEqual,
    Less,
    AtMost,
    More,
    AtLeast,
    In,
    Matches,
}
impl Op {
    fn text(self) -> &'static str {
        match self {
            Op::Or => "||",
            Op::And => "&&",
            Op::Equal => "==",
            Op::NotEqual => "!=",
            Op::Less => "<",
            Op::AtMost => "<=",
            Op::More => ">",
            Op::AtLeast => ">=",
            Op::In => "in",
            Op::Matches => "matches",
        }
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Value(v) => f.write_str(&show(v)),
            Expr::Path(p) => f.write_str(&p.join(".")),
            Expr::List(l) => {
                let l: Vec<String> = l.iter().map(ToString::to_string).collect();
                write!(f, "[{}]", l.join(", "))
            }
            Expr::Not(e) => write!(f, "!({e})"),
            Expr::Two(op, a, b) => {
                let part = |e: &Expr| match e {
                    Expr::Two(inner, ..) if inner != op || !matches!(op, Op::And | Op::Or) => format!("({e})"),
                    _ => e.to_string(),
                };
                write!(f, "{} {} {}", part(a), op.text(), part(b))
            }
        }
    }
}
fn show(v: &Value) -> String {
    match v {
        Value::String(s) if !s.contains('\'') => format!("'{s}'"),
        v => v.to_string(),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Value(Value),
    Name(String),
    Sign(&'static str),
}

const SIGNS: [&str; 16] = ["||", "&&", "==", "!=", "<=", ">=", "<", ">", "!", "(", ")", "[", "]", ",", ".", "-"];
/// Longer than any condition a person would want to read.
const LONGEST: usize = 2000;
const DEEPEST: usize = 40;

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut rest = text.trim_start();
    while let Some(c) = rest.chars().next() {
        let taken;
        if c == '\'' || c == '"' {
            let end = rest[1..].find(c).ok_or("A text is missing its closing quote.")? + 1;
            out.push(Token::Value(rest[1..end].into()));
            taken = end + 1;
        } else if c.is_ascii_digit() {
            // After a dot it is a position in a list, and another dot goes on from there: items.0.id.
            let place = matches!(out.last(), Some(Token::Sign(".")));
            taken = rest.find(|c: char| !c.is_ascii_digit() && (place || c != '.')).unwrap_or(rest.len());
            let n: serde_json::Number =
                rest[..taken].parse().map_err(|_| format!("{} is not a number.", &rest[..taken]))?;
            out.push(Token::Value(n.into()));
        } else if c.is_alphabetic() || c == '_' {
            taken = rest.find(|c: char| !c.is_alphanumeric() && c != '_' && c != '-').unwrap_or(rest.len());
            out.push(match &rest[..taken] {
                "true" => Token::Value(true.into()),
                "false" => Token::Value(false.into()),
                "null" => Token::Value(Value::Null),
                "and" => Token::Sign("&&"),
                "or" => Token::Sign("||"),
                "not" => Token::Sign("!"),
                name => Token::Name(name.into()),
            });
        } else if let Some(s) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
            out.push(Token::Sign(s));
            taken = s.len();
        } else {
            return Err(format!("{c} has no meaning in a condition."));
        }
        rest = rest[taken..].trim_start();
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
}
impl Parser {
    fn sign(&mut self, s: &str) -> bool {
        let is = matches!(self.tokens.get(self.at), Some(Token::Sign(t)) if *t == s);
        self.at += usize::from(is);
        is
    }
    fn name(&mut self, s: &str) -> bool {
        let is = matches!(self.tokens.get(self.at), Some(Token::Name(t)) if t == s);
        self.at += usize::from(is);
        is
    }
    fn either(&mut self, depth: usize) -> Result<Expr, String> {
        if depth > DEEPEST {
            return Err("This condition has too many brackets inside each other.".into());
        }
        let mut e = self.both(depth)?;
        while self.sign("||") {
            e = Expr::Two(Op::Or, e.into(), self.both(depth)?.into());
        }
        Ok(e)
    }
    fn both(&mut self, depth: usize) -> Result<Expr, String> {
        let mut e = self.compared(depth)?;
        while self.sign("&&") {
            e = Expr::Two(Op::And, e.into(), self.compared(depth)?.into());
        }
        Ok(e)
    }
    fn compared(&mut self, depth: usize) -> Result<Expr, String> {
        let a = self.one(depth)?;
        let signs = [Op::Equal, Op::NotEqual, Op::AtMost, Op::AtLeast, Op::Less, Op::More];
        let mut op = signs.into_iter().find(|o| self.sign(o.text()));
        if op.is_none() {
            op = [Op::In, Op::Matches].into_iter().find(|o| self.name(o.text()));
        }
        Ok(match op {
            Some(op) => Expr::Two(op, a.into(), self.one(depth)?.into()),
            None => a,
        })
    }
    fn one(&mut self, depth: usize) -> Result<Expr, String> {
        if self.sign("!") {
            if depth > DEEPEST {
                return Err("This condition is nested too deeply.".into());
            }
            return Ok(Expr::Not(self.one(depth + 1)?.into()));
        }
        if self.sign("(") {
            let e = self.either(depth + 1)?;
            return if self.sign(")") {
                Ok(e)
            } else {
                Err("A bracket is not closed. Add the one that is missing.".into())
            };
        }
        if self.sign("[") {
            let mut list = Vec::new();
            while !self.sign("]") {
                if !list.is_empty() && !self.sign(",") {
                    return Err("The values in a list are separated by commas.".into());
                }
                list.push(self.either(depth + 1)?);
            }
            return Ok(Expr::List(list));
        }
        let minus = self.sign("-");
        let token = self.tokens.get(self.at).cloned();
        self.at += 1;
        match token {
            Some(Token::Value(Value::Number(n))) if minus => {
                Ok(Expr::Value(n.as_f64().and_then(|n| number(-n)).unwrap_or_default()))
            }
            Some(Token::Value(v)) if !minus => Ok(Expr::Value(v)),
            Some(Token::Name(n)) if !minus => {
                let mut path = vec![n];
                while self.sign(".") {
                    match self.tokens.get(self.at) {
                        Some(Token::Name(n)) => path.push(n.clone()),
                        Some(Token::Value(Value::Number(n))) => path.push(n.to_string()),
                        _ => return Err(format!("A name is missing after {}.", path.join("."))),
                    }
                    self.at += 1;
                }
                Ok(Expr::Path(path))
            }
            _ => Err("The condition stops where a value should be.".into()),
        }
    }
}
/// Whole numbers stay whole, so that 3 is shown as 3.
#[allow(clippy::cast_possible_truncation)]
fn number(n: f64) -> Option<Value> {
    if n.fract() == 0.0 && n.abs() < 9e15 {
        Some((n as i64).into())
    } else {
        serde_json::Number::from_f64(n).map(Into::into)
    }
}

pub fn parse(text: &str) -> Result<Expr, String> {
    if text.len() > LONGEST {
        return Err(format!("A condition has at most {LONGEST} characters."));
    }
    let mut p = Parser { tokens: tokens(text)?, at: 0 };
    if p.tokens.is_empty() {
        return Err("The condition is empty. Write one, or leave it out.".into());
    }
    let e = p.either(0)?;
    if p.at < p.tokens.len() {
        return Err("There is something after the end of the condition. Join conditions with && or ||.".into());
    }
    Ok(e)
}

/// Every path in the expression, for checking that the names exist.
pub fn paths(e: &Expr) -> Vec<&[String]> {
    match e {
        Expr::Value(_) => vec![],
        Expr::Path(p) => vec![p],
        Expr::List(l) => l.iter().flat_map(paths).collect(),
        Expr::Not(e) => paths(e),
        Expr::Two(_, a, b) => [paths(a), paths(b)].concat(),
    }
}

fn truth(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(_) => true,
    }
}
fn equal(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => a == b,
        _ => a == b,
    }
}
/// `*` is any text, `?` any one character.
pub fn matches(pattern: &str, text: &str) -> bool {
    let (p, t): (Vec<char>, Vec<char>) = (pattern.chars().collect(), text.chars().collect());
    let (mut i, mut j) = (0, 0);
    let mut star = None;
    while j < t.len() {
        if p.get(i) == Some(&'*') {
            star = Some((i, j));
            i += 1;
        } else if p.get(i).is_some_and(|c| *c == '?' || *c == t[j]) {
            (i, j) = (i + 1, j + 1);
        } else if let Some((s, k)) = star {
            star = Some((s, k + 1));
            (i, j) = (s + 1, k + 1);
        } else {
            return false;
        }
    }
    p[i..].iter().all(|c| *c == '*')
}

/// Whether a path fits a pattern: `*` is any part of a name and `**` any folders. A folder's name
/// stands for everything in it.
pub fn fits(pattern: &str, path: &str) -> bool {
    fn all(pattern: &[&str], path: &[&str]) -> bool {
        match (pattern.split_first(), path.split_first()) {
            (None, _) => true,
            (Some((&"**", rest)), _) => (0..=path.len()).any(|n| all(rest, &path[n..])),
            (Some(_), None) => false,
            (Some((p, rest)), Some((name, below))) => matches(p, name) && all(rest, below),
        }
    }
    let parts: Vec<&str> = pattern.split('/').filter(|p| !p.is_empty() && *p != ".").collect();
    all(&parts, &path.split('/').collect::<Vec<_>>())
}

pub fn value(e: &Expr, about: &Value) -> Value {
    match e {
        Expr::Value(v) => v.clone(),
        Expr::Path(p) => {
            let step = |at: &Value, name: &String| match at {
                Value::Array(a) => name.parse::<usize>().ok().and_then(|i| a.get(i)).cloned(),
                at => at.get(name).cloned(),
            };
            p.iter().try_fold(about.clone(), |at, name| step(&at, name)).unwrap_or_default()
        }
        Expr::List(l) => l.iter().map(|e| value(e, about)).collect(),
        Expr::Not(e) => (!truth(&value(e, about))).into(),
        Expr::Two(op, a, b) => {
            let a = value(a, about);
            match op {
                Op::And if !truth(&a) => return false.into(),
                Op::Or if truth(&a) => return true.into(),
                _ => {}
            }
            let b = value(b, about);
            let order = match (&a, &b) {
                (Value::String(a), Value::String(b)) => Some(a.cmp(b)),
                _ => a.as_f64().zip(b.as_f64()).and_then(|(a, b)| a.partial_cmp(&b)),
            };
            match op {
                Op::And | Op::Or => truth(&b),
                Op::Equal => equal(&a, &b),
                Op::NotEqual => !equal(&a, &b),
                Op::Less => order.is_some_and(|o| o.is_lt()),
                Op::AtMost => order.is_some_and(|o| o.is_le()),
                Op::More => order.is_some_and(|o| o.is_gt()),
                Op::AtLeast => order.is_some_and(|o| o.is_ge()),
                Op::In => match &b {
                    Value::Array(l) => l.iter().any(|x| equal(x, &a)),
                    Value::String(s) => a.as_str().is_some_and(|a| s.contains(a)),
                    Value::Object(o) => a.as_str().is_some_and(|a| o.contains_key(a)),
                    _ => false,
                },
                Op::Matches => a.as_str().zip(b.as_str()).is_some_and(|(a, b)| matches(b, a)),
            }
            .into()
        }
    }
}

pub fn holds(e: &Expr, about: &Value) -> bool {
    truth(&value(e, about))
}

/// `None` if it holds, and otherwise the part that did not, with what was found instead (WF-19).
pub fn why_not(e: &Expr, about: &Value) -> Option<String> {
    if holds(e, about) {
        return None;
    }
    if let Expr::Two(Op::And, a, b) = e {
        return why_not(a, about).or_else(|| why_not(b, about));
    }
    let mut seen: Vec<String> = Vec::new();
    for p in paths(e) {
        let path = Expr::Path(p.to_vec());
        let found = match value(&path, about) {
            Value::Null => format!("{path} is not set"),
            v => format!("{path} is {}", cut(&show(&v), 200)),
        };
        if !seen.contains(&found) {
            seen.push(found);
        }
    }
    let but = if seen.is_empty() { String::new() } else { format!(": {}", seen.join(", ")) };
    Some(format!("{e} does not hold{but}"))
}

/// The start of a text, cut between characters.
pub fn cut(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_owned(),
    }
}

/// The parts of a text with `{{ value }}` in it.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Value(Expr),
}
pub fn pieces(text: &str) -> Result<Vec<Piece>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let end = rest[start..].find("}}").ok_or("A {{ is missing its }}.")? + start;
        if start > 0 {
            out.push(Piece::Text(rest[..start].into()));
        }
        out.push(Piece::Value(parse(&rest[start + 2..end])?));
        rest = &rest[end + 2..];
    }
    if !rest.is_empty() {
        out.push(Piece::Text(rest.into()));
    }
    Ok(out)
}
/// Fills in every `{{ }}`. A text that is only one value keeps that value's type. Fills once:
/// braces inside a value that is filled in stay as they are, so content cannot become a formula.
pub fn fill(v: &Value, about: &Value) -> Result<Value, String> {
    Ok(match v {
        Value::String(s) => match pieces(s)?.as_slice() {
            [Piece::Value(e)] => value(e, about),
            all => {
                let part = |p: &Piece| match p {
                    Piece::Text(t) => t.clone(),
                    Piece::Value(e) => match value(e, about) {
                        Value::String(s) => s,
                        Value::Null => String::new(),
                        v => v.to_string(),
                    },
                };
                all.iter().map(part).collect::<String>().into()
            }
        },
        Value::Array(a) => a.iter().map(|v| fill(v, about)).collect::<Result<_, _>>()?,
        Value::Object(o) => {
            let filled: Result<serde_json::Map<_, _>, String> =
                o.iter().map(|(k, v)| Ok((k.clone(), fill(v, about)?))).collect();
            filled?.into()
        }
        v => v.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn about() -> Value {
        json!({ "event": { "kind": "code.pushed", "data": { "branch": "main", "files": ["a.rs", "b.md"], "n": 3, "parts": [{}, { "names": ["b"] }] } } })
    }

    #[test]
    fn conditions_mean_what_they_say() {
        for (text, expected) in [
            ("event.data.branch == 'main'", true),
            ("event.data.branch == \"dev\" || event.data.n >= 3", true),
            ("event.data.branch == 'main' && event.data.n > 3", false),
            ("not (event.data.n == 3)", false),
            ("'a.rs' in event.data.files", true),
            ("event.data.files.1 matches '*.md'", true),
            ("event.data.parts.1.names.0 == 'b' && 1.5 < 2", true),
            ("event.data.missing == null", true),
            ("event.data.missing", false),
            ("event.data.branch in ['main', 'release']", true),
            ("event.data.n < -1", false),
            ("event.data.n == 3.0", true),
        ] {
            assert_eq!(holds(&parse(text).unwrap(), &about()), expected, "{text}");
        }
    }

    #[test]
    fn a_condition_that_fails_says_which_part_and_what_was_there() {
        let e = parse("event.kind == 'code.pushed' && event.data.branch == 'release' && event.data.n == 9").unwrap();
        let why = why_not(&e, &about()).unwrap();
        assert_eq!(why, "event.data.branch == 'release' does not hold: event.data.branch is 'main'");
    }

    #[test]
    fn values_are_filled_in_once() {
        let about = json!({ "a": "{{ b }}", "b": 1 });
        assert_eq!(
            fill(&json!({ "x": "{{ a }}", "y": ["n {{ b }}", "{{ b }}"] }), &about).unwrap(),
            json!({ "x": "{{ b }}", "y": ["n 1", 1] })
        );
        assert!(fill(&json!("{{ a"), &about).is_err());
    }

    proptest! {
        /// Written down and read back, a condition is the same.
        #[test]
        fn what_is_shown_reads_back_the_same(e in expr()) {
            prop_assert_eq!(parse(&e.to_string()).unwrap(), e);
        }
        #[test]
        fn anything_typed_gets_an_answer(text in "\\PC{0,60}") {
            if let Ok(e) = parse(&text) {
                let _ = why_not(&e, &about());
            }
            let _ = pieces(&text);
        }
        #[test]
        fn a_reason_is_given_exactly_when_it_does_not_hold(e in expr()) {
            prop_assert_eq!(why_not(&e, &about()).is_none(), holds(&e, &about()));
        }
        #[test]
        fn a_pattern_without_signs_matches_only_itself(a in "[a-z]{0,5}", b in "[a-z]{0,5}") {
            prop_assert_eq!(matches(&a, &b), a == b);
            let around = format!("{a}{b}{a}");
            let within = format!("*{b}*");
            prop_assert!(matches(&within, &around));
        }
    }
    fn expr() -> impl Strategy<Value = Expr> {
        let leaf = prop_oneof![
            "[a-z ]{0,5}".prop_map(|s| Expr::Value(s.into())),
            (0..9_i64).prop_map(|n| Expr::Value(n.into())),
            any::<bool>().prop_map(|b| Expr::Value(b.into())),
            ("x[a-z]{0,3}|event", prop::collection::vec("x[a-z]{0,3}|data|branch|0|[1-9][0-9]?", 0..4))
                .prop_map(|(first, rest)| Expr::Path([vec![first], rest].concat())),
        ];
        leaf.prop_recursive(4, 24, 3, |inner| {
            let op = prop::sample::select(vec![
                Op::Equal,
                Op::NotEqual,
                Op::Less,
                Op::AtMost,
                Op::More,
                Op::AtLeast,
                Op::In,
                Op::Matches,
            ]);
            prop_oneof![
                prop::collection::vec(inner.clone(), 0..3).prop_map(Expr::List),
                inner.clone().prop_map(|e| Expr::Not(e.into())),
                (op, inner.clone(), inner.clone()).prop_map(|(o, a, b)| Expr::Two(o, a.into(), b.into())),
                // Chains are read from the left, so only the left side is made of the same sign.
                (any::<bool>(), inner.clone(), inner).prop_map(|(and, a, b)| {
                    let op = if and { Op::And } else { Op::Or };
                    let b = if matches!(&b, Expr::Two(o, ..) if *o == op) { Expr::Not(b.into()) } else { b };
                    Expr::Two(op, a.into(), b.into())
                }),
            ]
        })
    }
}
