//! What code defines, and where a name is used (CODE-5, CODE-10).
//!
//! Each file is read by itself, by its syntax. So it works at any version of the code and while
//! something does not compile, and it knows names rather than types: two methods called `run` are
//! told apart by what they are inside of, not by which one a call reaches.

mod imports;
mod lean;
mod tree;

pub use imports::imports;

/// What reads a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Language {
    Rust,
    TypeScript,
    Tsx,
    JavaScript,
    Python,
    Go,
    Java,
    Lean,
}
impl Language {
    pub fn of(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next().unwrap_or(path);
        Some(match name.rsplit_once('.')?.1 {
            "rs" => Language::Rust,
            "ts" | "mts" | "cts" => Language::TypeScript,
            "tsx" => Language::Tsx,
            "js" | "mjs" | "cjs" | "jsx" => Language::JavaScript,
            "py" | "pyi" => Language::Python,
            "go" => Language::Go,
            "java" => Language::Java,
            "lean" => Language::Lean,
            _ => return None,
        })
    }
    pub fn name(self) -> &'static str {
        match self {
            Language::Rust => "Rust",
            Language::TypeScript | Language::Tsx => "TypeScript",
            Language::JavaScript => "JavaScript",
            Language::Python => "Python",
            Language::Go => "Go",
            Language::Java => "Java",
            Language::Lean => "Lean",
        }
    }
    /// Files in one can use names from the other.
    pub fn meets(self, other: Self) -> bool {
        let web = |l| matches!(l, Language::TypeScript | Language::Tsx | Language::JavaScript);
        self == other || (web(self) && web(other))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Function,
    Method,
    /// A class, struct, record, union or enumeration.
    Type,
    /// A trait, interface or type class.
    Interface,
    /// Another name for a type.
    Alias,
    Module,
    Constant,
    Variable,
    Field,
    Macro,
    /// Something proved.
    Theorem,
}

/// Something a file defines. Lines count from 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: Kind,
    /// What it is inside of, outermost first.
    pub inside: Vec<String>,
    /// The line its name is on.
    pub line: u32,
    /// Where the definition begins and ends.
    pub from: u32,
    pub to: u32,
}
impl Symbol {
    /// With what it is inside of, such as `Wallet.pay`.
    pub fn full(&self) -> String {
        let parts: Vec<&str> = self.inside.iter().chain([&self.name]).map(String::as_str).collect();
        parts.join(".")
    }
    /// Whether this is what someone means who writes `pay`, `Wallet.pay` or `Wallet::pay`.
    pub fn is(&self, written: &str) -> bool {
        let written = written.replace("::", ".").replace('#', ".");
        let full = self.full();
        full == written || full.strip_suffix(written.as_str()).is_some_and(|before| before.ends_with('.'))
    }
}

/// A place where a name is written in code, so not in a comment or a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mention {
    pub line: u32,
    /// In characters from the start of the line, from 0.
    pub column: u32,
}

/// Something that a file asks for from another file or package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// As the language writes it, such as `crate::pay::Wallet`, `../api/client` or `shop.prices`.
    pub name: String,
    pub line: u32,
}

/// Larger files are made by programs, and not looked for things in.
pub const LARGEST: usize = 1 << 20;

/// What a file defines, in order. Nothing for a language that is not known.
pub fn symbols(path: &str, text: &str) -> Vec<Symbol> {
    match Language::of(path) {
        _ if text.len() > LARGEST => vec![],
        None => vec![],
        Some(Language::Lean) => lean::symbols(text),
        Some(l) => tree::symbols(l, text),
    }
}

/// Where a file uses or defines a name.
pub fn mentions(path: &str, text: &str, name: &str) -> Vec<Mention> {
    match Language::of(path) {
        _ if text.len() > LARGEST || name.is_empty() => vec![],
        None => vec![],
        Some(Language::Lean) => lean::mentions(text, name),
        Some(l) => tree::mentions(l, text, name),
    }
}
