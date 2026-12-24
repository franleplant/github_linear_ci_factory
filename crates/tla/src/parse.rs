//! Reads the part of TLA+ that our models are written in.

use std::collections::BTreeMap;
use std::sync::Arc;

type Name = Arc<str>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Infix {
    Implies,
    Same,
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
    In,
    NotIn,
    Within,
    Union,
    Both,
    Without,
    To,
    Add,
    Sub,
    Times,
    Pairs,
    Then,
}

/// Names bound together to the members of a set, as in `x, y \in S`.
pub type Bound = (Vec<Name>, Exp);

#[derive(Clone, Debug)]
pub enum Exp {
    Bool(bool),
    Int(i64),
    Text(Name),
    Name(Name),
    Call(Name, Vec<Exp>),
    /// The value being replaced in `EXCEPT`.
    Old,
    Prime(Box<Exp>),
    Unchanged(Box<Exp>),
    Not(Box<Exp>),
    Minus(Box<Exp>),
    Domain(Box<Exp>),
    Subsets(Box<Exp>),
    All(Vec<Exp>),
    Any(Vec<Exp>),
    Infix(Infix, Box<Exp>, Box<Exp>),
    Exists(Vec<Bound>, Box<Exp>),
    Every(Vec<Bound>, Box<Exp>),
    Set(Vec<Exp>),
    Seq(Vec<Exp>),
    Record(Vec<(Name, Exp)>),
    /// With one name for each member, or several for the parts of it.
    Filter(Vec<Name>, Box<Exp>, Box<Exp>),
    Image(Box<Exp>, Vec<Bound>),
    Function(Vec<Bound>, Box<Exp>),
    /// All functions from one set to another. Only membership is asked of it.
    Functions(Box<Exp>, Box<Exp>),
    Except(Box<Exp>, Vec<(Vec<Exp>, Exp)>),
    At(Box<Exp>, Vec<Exp>),
    If(Box<(Exp, Exp, Exp)>),
    Case(Vec<(Exp, Exp)>, Option<Box<Exp>>),
    Let(Vec<(Name, Arc<Def>)>, Box<Exp>),
    Lambda(Vec<Name>, Box<Exp>),
}

#[derive(Debug)]
pub struct Def {
    pub params: Vec<Name>,
    pub body: Exp,
}

/// One file. A definition that says something about time cannot be read, and nobody asks for it.
#[derive(Debug, Default)]
pub struct Module {
    pub name: String,
    pub extends: Vec<String>,
    pub constants: Vec<Name>,
    pub variables: Vec<Name>,
    pub defs: BTreeMap<Name, Result<Arc<Def>, String>>,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Id(Name),
    Int(i64),
    Text(Name),
    Sign(&'static str),
}
#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    line: usize,
    col: usize,
}

/// Longer ones first, so that none hides another.
const SIGNS: [&str; 49] = [
    "\\subseteq",
    "\\notin",
    "\\cup",
    "\\cap",
    "\\in",
    "<=>",
    "|->",
    "\\/",
    "/\\",
    "==",
    "=>",
    "<<",
    ">>",
    "->",
    "[]",
    "<>",
    "~>",
    "/=",
    "<=",
    ">=",
    "=<",
    "..",
    "\\E",
    "\\A",
    "\\X",
    "\\o",
    "\\",
    "=",
    "#",
    "<",
    ">",
    "~",
    "+",
    "-",
    "*",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    ",",
    ":",
    "'",
    "@",
    "!",
    ".",
    "_",
    "|",
];

fn tokens(text: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut deep = 0;
    for (n, line) in text.lines().enumerate() {
        if deep == 0 && (line.starts_with("----") || line.starts_with("====")) {
            // The first of them names the module.
            if let Some((_, rest)) = line.split_once("MODULE ") {
                let name = rest.trim_end_matches('-').trim();
                out.push(Token { tok: Tok::Id("MODULE".into()), line: n + 1, col: 1 });
                out.push(Token { tok: Tok::Id(name.into()), line: n + 1, col: 2 });
            }
            continue;
        }
        let mut at = 0;
        while let Some(rest) = line.get(at..).filter(|r| !r.is_empty()) {
            if rest.starts_with("(*") {
                (deep, at) = (deep + 1, at + 2);
                continue;
            }
            if deep > 0 {
                if rest.starts_with("*)") {
                    (deep, at) = (deep - 1, at + 2);
                } else {
                    at += rest.chars().next().map_or(1, char::len_utf8);
                }
                continue;
            }
            if rest.starts_with("\\*") {
                break;
            }
            let word = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let first = rest.chars().next().unwrap_or(' ');
            let (tok, long) = if first == ' ' {
                at += 1;
                continue;
            } else if first == '"' {
                let end = rest[1..].find('"').ok_or_else(|| format!("line {}: a text without an end", n + 1))?;
                (Tok::Text(rest[1..=end].into()), end + 2)
            } else if word > 0 && rest[..word].bytes().all(|b| b.is_ascii_digit()) {
                (Tok::Int(rest[..word].parse().map_err(|e| format!("line {}: {e}", n + 1))?), word)
            } else if word > 1 || (word == 1 && first != '_') {
                (Tok::Id(rest[..word].into()), word)
            } else if let Some(s) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
                (Tok::Sign(s), s.len())
            } else {
                return Err(format!("line {}: {first:?} is not known", n + 1));
            };
            out.push(Token { tok, line: n + 1, col: at + 1 });
            at += long;
        }
    }
    Ok(out)
}

pub fn module(text: &str) -> Result<Module, String> {
    let all = tokens(text)?;
    let mut m = Module::default();
    // Everything at the top starts at the left edge, and only that does.
    let starts: Vec<usize> = (0..all.len()).filter(|i| all[*i].col == 1).collect();
    for (n, from) in starts.iter().enumerate() {
        let unit = &all[*from..starts.get(n + 1).copied().unwrap_or(all.len())];
        let names = || unit[1..].iter().filter_map(|t| if let Tok::Id(n) = &t.tok { Some(n.clone()) } else { None });
        let Tok::Id(first) = &unit[0].tok else {
            return Err(format!("line {}: a definition is expected", unit[0].line));
        };
        match &**first {
            "MODULE" => m.name = names().map(|n| n.to_string()).collect(),
            "EXTENDS" => m.extends = names().map(|n| n.to_string()).collect(),
            "CONSTANT" | "CONSTANTS" => m.constants.extend(names()),
            "VARIABLE" | "VARIABLES" => m.variables.extend(names()),
            "RECURSIVE" => {}
            _ => {
                let mut p = Parser { all: unit, at: 0, edge: 0 };
                let (name, def) = match p.head() {
                    Ok((name, params)) => (name, p.exp(0).map(|body| Def { params, body })),
                    Err(e) => (first.clone(), Err(e)),
                };
                let def = match def {
                    Ok(_) if p.at < unit.len() => Err(p.wrong("the end")),
                    d => d,
                };
                m.defs.insert(name, def.map(Arc::new));
            }
        }
    }
    Ok(m)
}

struct Parser<'a> {
    all: &'a [Token],
    at: usize,
    /// A token this far left or further ends the item of a list that is being read.
    edge: usize,
}

type Read<T> = Result<T, String>;

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.all.get(self.at).filter(|t| t.col > self.edge).map(|t| &t.tok)
    }
    fn is(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Sign(x)) if *x == s)
    }
    fn is_word(&self, s: &str) -> bool {
        matches!(self.peek(), Some(Tok::Id(x)) if **x == *s)
    }
    fn skip(&mut self, s: &str) -> bool {
        let there = self.is(s) || self.is_word(s);
        self.at += usize::from(there);
        there
    }
    fn wrong(&self, want: &str) -> String {
        match self.all.get(self.at) {
            Some(t) => format!("line {}: {want} is expected, not {:?}", t.line, t.tok),
            None => format!("{want} is expected at the end of what starts in line {}", self.all[0].line),
        }
    }
    fn want(&mut self, s: &str) -> Read<()> {
        if self.skip(s) { Ok(()) } else { Err(self.wrong(s)) }
    }
    fn name(&mut self) -> Read<Name> {
        match self.peek().cloned() {
            Some(Tok::Id(n)) => {
                self.at += 1;
                Ok(n)
            }
            _ => Err(self.wrong("a name")),
        }
    }
    fn names(&mut self) -> Read<Vec<Name>> {
        let mut all = vec![self.name()?];
        while self.skip(",") {
            all.push(self.name()?);
        }
        Ok(all)
    }
    /// The name and parameters of a definition.
    fn head(&mut self) -> Read<(Name, Vec<Name>)> {
        let name = self.name()?;
        let mut params = Vec::new();
        if self.skip("(") {
            params = self.names()?;
            self.want(")")?;
        }
        self.want("==")?;
        Ok((name, params))
    }
    fn many(&mut self, end: &str) -> Read<Vec<Exp>> {
        let mut all = Vec::new();
        if self.skip(end) {
            return Ok(all);
        }
        loop {
            all.push(self.exp(0)?);
            if !self.skip(",") {
                break;
            }
        }
        self.want(end)?;
        Ok(all)
    }
    fn bounds(&mut self) -> Read<Vec<Bound>> {
        let mut all = Vec::new();
        loop {
            let names = self.names()?;
            self.want("\\in")?;
            all.push((names, self.exp(0)?));
            if !self.skip(",") {
                return Ok(all);
            }
        }
    }

    fn infix(&self) -> Option<(Infix, u8)> {
        let Some(Tok::Sign(s)) = self.peek() else { return None };
        Some(match *s {
            "=>" => (Infix::Implies, 1),
            "<=>" => (Infix::Same, 2),
            "\\/" => (Infix::Or, 3),
            "/\\" => (Infix::And, 4),
            "=" => (Infix::Eq, 6),
            "#" | "/=" => (Infix::Ne, 6),
            "<" => (Infix::Lt, 6),
            ">" => (Infix::Gt, 6),
            "<=" | "=<" => (Infix::Le, 6),
            ">=" => (Infix::Ge, 6),
            "\\in" => (Infix::In, 6),
            "\\notin" => (Infix::NotIn, 6),
            "\\subseteq" => (Infix::Within, 6),
            "\\cup" => (Infix::Union, 8),
            "\\cap" => (Infix::Both, 8),
            "\\" => (Infix::Without, 8),
            ".." => (Infix::To, 9),
            "+" => (Infix::Add, 10),
            "\\X" => (Infix::Pairs, 10),
            "-" => (Infix::Sub, 11),
            "*" => (Infix::Times, 13),
            "\\o" => (Infix::Then, 13),
            _ => return None,
        })
    }
    fn exp(&mut self, least: u8) -> Read<Exp> {
        let mut left = self.prefix()?;
        while let Some((op, level)) = self.infix().filter(|(_, l)| *l >= least) {
            self.at += 1;
            let right = self.exp(level + 1)?;
            left = match (op, left) {
                (Infix::And, Exp::All(mut all)) => {
                    all.push(right);
                    Exp::All(all)
                }
                (Infix::Or, Exp::Any(mut all)) => {
                    all.push(right);
                    Exp::Any(all)
                }
                (Infix::And, l) => Exp::All(vec![l, right]),
                (Infix::Or, l) => Exp::Any(vec![l, right]),
                (op, l) => Exp::Infix(op, Box::new(l), Box::new(right)),
            };
        }
        Ok(left)
    }
    /// A list whose items stand below each other behind `/\` or `\/`.
    fn list(&mut self, sign: &'static str) -> Read<Exp> {
        let (edge, col) = (self.edge, self.all[self.at].col);
        let mut all = Vec::new();
        while self.all.get(self.at).is_some_and(|t| t.col == col && t.tok == Tok::Sign(sign)) {
            self.at += 1;
            self.edge = col;
            let item = self.exp(0);
            self.edge = edge;
            all.push(item?);
        }
        Ok(if sign == "/\\" { Exp::All(all) } else { Exp::Any(all) })
    }
    fn prefix(&mut self) -> Read<Exp> {
        let boxed = |r: Read<Exp>| r.map(Box::new);
        if self.is("/\\") {
            return self.list("/\\");
        }
        if self.is("\\/") {
            return self.list("\\/");
        }
        if self.skip("~") {
            return Ok(Exp::Not(boxed(self.exp(5))?));
        }
        if self.skip("-") {
            return Ok(Exp::Minus(boxed(self.exp(12))?));
        }
        for (sign, every) in [("\\E", false), ("\\A", true)] {
            if self.skip(sign) {
                let bounds = self.bounds()?;
                self.want(":")?;
                let body = boxed(self.exp(0))?;
                return Ok(if every { Exp::Every(bounds, body) } else { Exp::Exists(bounds, body) });
            }
        }
        if self.skip("DOMAIN") {
            return Ok(Exp::Domain(boxed(self.exp(9))?));
        }
        if self.skip("SUBSET") {
            return Ok(Exp::Subsets(boxed(self.exp(8))?));
        }
        if self.skip("UNCHANGED") {
            return Ok(Exp::Unchanged(boxed(self.exp(5))?));
        }
        if self.skip("IF") {
            let a = self.exp(0)?;
            self.want("THEN")?;
            let b = self.exp(0)?;
            self.want("ELSE")?;
            return Ok(Exp::If(Box::new((a, b, self.exp(0)?))));
        }
        if self.skip("CASE") {
            let (mut all, mut other) = (Vec::new(), None);
            loop {
                if self.skip("OTHER") {
                    self.want("->")?;
                    other = Some(boxed(self.exp(0))?);
                } else {
                    let when = self.exp(0)?;
                    self.want("->")?;
                    all.push((when, self.exp(0)?));
                }
                if !self.skip("[]") {
                    return Ok(Exp::Case(all, other));
                }
            }
        }
        if self.skip("LET") {
            let mut all = Vec::new();
            while !self.skip("IN") {
                let (name, params) = self.head()?;
                all.push((name, Arc::new(Def { params, body: self.exp(0)? })));
            }
            return Ok(Exp::Let(all, boxed(self.exp(0))?));
        }
        if self.skip("LAMBDA") {
            let names = self.names()?;
            self.want(":")?;
            return Ok(Exp::Lambda(names, boxed(self.exp(0))?));
        }
        self.postfix()
    }
    fn postfix(&mut self) -> Read<Exp> {
        let mut e = self.atom()?;
        loop {
            if self.skip("'") {
                e = Exp::Prime(Box::new(e));
            } else if self.skip("[") {
                e = Exp::At(Box::new(e), self.many("]")?);
            } else if self.skip(".") {
                e = Exp::At(Box::new(e), vec![Exp::Text(self.name()?)]);
            } else {
                return Ok(e);
            }
        }
    }
    fn atom(&mut self) -> Read<Exp> {
        let Some(tok) = self.peek().cloned() else { return Err(self.wrong("something")) };
        self.at += 1;
        Ok(match tok {
            Tok::Int(n) => Exp::Int(n),
            Tok::Text(s) => Exp::Text(s),
            Tok::Id(n) => match &*n {
                "TRUE" => Exp::Bool(true),
                "FALSE" => Exp::Bool(false),
                "THEN" | "ELSE" | "IN" | "OTHER" => {
                    self.at -= 1;
                    return Err(self.wrong("something"));
                }
                _ if self.skip("(") => Exp::Call(n, self.many(")")?),
                _ => Exp::Name(n),
            },
            Tok::Sign("@") => Exp::Old,
            Tok::Sign("(") => {
                let e = self.exp(0)?;
                self.want(")")?;
                e
            }
            Tok::Sign("<<") => Exp::Seq(self.many(">>")?),
            Tok::Sign("{") => self.braces()?,
            Tok::Sign("[") => self.brackets()?,
            _ => {
                self.at -= 1;
                return Err(self.wrong("something"));
            }
        })
    }
    fn braces(&mut self) -> Read<Exp> {
        if self.skip("}") {
            return Ok(Exp::Set(vec![]));
        }
        let start = self.at;
        // `{x \in S : ...}` begins like `{x \in S, ...}`, a set of truths, which nobody writes.
        let names = if self.skip("<<") {
            self.names().and_then(|n| self.want(">>").map(|()| n))
        } else {
            self.name().map(|n| vec![n])
        };
        if let Ok(names) = names
            && self.skip("\\in")
        {
            let of = Box::new(self.exp(0)?);
            self.want(":")?;
            let e = Box::new(self.exp(0)?);
            self.want("}")?;
            return Ok(Exp::Filter(names, of, e));
        }
        self.at = start;
        let first = self.exp(0)?;
        if self.skip(":") {
            let bounds = self.bounds()?;
            self.want("}")?;
            return Ok(Exp::Image(Box::new(first), bounds));
        }
        let mut all = vec![first];
        while self.skip(",") {
            all.push(self.exp(0)?);
        }
        self.want("}")?;
        Ok(Exp::Set(all))
    }
    fn brackets(&mut self) -> Read<Exp> {
        let start = self.at;
        if let Ok(names) = self.names() {
            if self.skip("|->") {
                let mut all = vec![(names[0].clone(), self.exp(0)?)];
                while self.skip(",") {
                    let n = self.name()?;
                    self.want("|->")?;
                    all.push((n, self.exp(0)?));
                }
                self.want("]")?;
                return Ok(Exp::Record(all));
            }
            if self.is("\\in") {
                self.at = start;
                let bounds = self.bounds()?;
                self.want("|->")?;
                let e = Box::new(self.exp(0)?);
                self.want("]")?;
                return Ok(Exp::Function(bounds, e));
            }
        }
        self.at = start;
        let first = Box::new(self.exp(0)?);
        if self.skip("->") {
            let to = Box::new(self.exp(0)?);
            self.want("]")?;
            return Ok(Exp::Functions(first, to));
        }
        self.want("EXCEPT")?;
        let mut all = Vec::new();
        loop {
            self.want("!")?;
            let mut way = Vec::new();
            loop {
                if self.skip("[") {
                    let mut at = self.many("]")?;
                    way.push(if at.len() == 1 { at.remove(0) } else { Exp::Seq(at) });
                } else if self.skip(".") {
                    way.push(Exp::Text(self.name()?));
                } else {
                    break;
                }
            }
            self.want("=")?;
            all.push((way, self.exp(0)?));
            if !self.skip(",") {
                break;
            }
        }
        self.want("]")?;
        Ok(Exp::Except(first, all))
    }
}

/// What a definition says about the first state, as if it were a step to that state.
pub fn primed(m: &Module, name: &str) -> Result<Exp, String> {
    let def = match m.defs.get(name) {
        Some(Ok(d)) => d,
        Some(Err(e)) => return Err(e.clone()),
        None => return Err(format!("{name} is not defined")),
    };
    fn prime(m: &Module, e: &Exp) -> Result<Exp, String> {
        Ok(match e {
            Exp::All(all) => Exp::All(all.iter().map(|e| prime(m, e)).collect::<Result<_, _>>()?),
            Exp::Any(all) => Exp::Any(all.iter().map(|e| prime(m, e)).collect::<Result<_, _>>()?),
            Exp::Exists(b, e) => Exp::Exists(b.clone(), Box::new(prime(m, e)?)),
            Exp::Name(n) if !m.variables.contains(n) => primed(m, n)?,
            Exp::Infix(op, a, b) => {
                let primed = |e: &Exp| Box::new(Exp::Prime(Box::new(e.clone())));
                Exp::Infix(*op, primed(a), primed(b))
            }
            e => Exp::Prime(Box::new(e.clone())),
        })
    }
    prime(m, &def.body)
}
