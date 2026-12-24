//! Finding functions, tests and theorems in source text by its shape, without compiling it. Good
//! enough to say which piece of code a line is in and what a test checks. Where the shape is
//! unusual, a piece comes out too large or is not found, and what is shown says so.

use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    /// And JavaScript.
    TypeScript,
    Python,
    Go,
    Java,
    Lean,
    Tla,
}
pub fn language(path: &str) -> Option<Language> {
    Some(match path.rsplit_once('.')?.1 {
        "rs" => Language::Rust,
        "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "mts" | "cts" => Language::TypeScript,
        "py" => Language::Python,
        "go" => Language::Go,
        "java" | "kt" => Language::Java,
        "lean" => Language::Lean,
        "tla" => Language::Tla,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Function,
    Type,
    Test,
    Theorem,
    Axiom,
    /// Holds others, and is not a piece by itself.
    Module,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub what: What,
    /// Lines from 1, with comments and attributes that belong to it.
    pub from: u32,
    /// Where it is named.
    pub at: u32,
    pub to: u32,
}

/// The text with comments and strings blanked out, at the same length, so that brackets and words
/// in them are not taken for code.
pub fn bare(l: Language, s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let blank =
        |out: &mut Vec<u8>, part: &[u8]| out.extend(part.iter().map(|c| if *c == b'\n' { b'\n' } else { b' ' }));
    let until = |from: usize, end: &[u8]| -> usize {
        (from..b.len()).find(|k| b[*k..].starts_with(end)).map_or(b.len(), |k| k + end.len())
    };
    let line_comment: &[u8] = match l {
        Language::Python => b"#",
        Language::Lean => b"--",
        Language::Tla => b"\\*",
        _ => b"//",
    };
    let block: Option<(&[u8], &[u8])> = match l {
        Language::Python => None,
        Language::Lean => Some((b"/-", b"-/")),
        Language::Tla => Some((b"(*", b"*)")),
        _ => Some((b"/*", b"*/")),
    };
    while i < b.len() {
        let rest = &b[i..];
        let end = if rest.starts_with(line_comment) {
            (i..b.len()).find(|k| b[*k] == b'\n').unwrap_or(b.len())
        } else if let Some((_, close)) = block.filter(|(open, _)| rest.starts_with(open)) {
            until(i + 2, close)
        } else if l == Language::Python && (rest.starts_with(b"\"\"\"") || rest.starts_with(b"'''")) {
            until(i + 3, &rest[..3])
        } else if l == Language::Rust && (rest.starts_with(b"r\"") || rest.starts_with(b"r#\"")) && !word_before(b, i) {
            if rest.starts_with(b"r#") { until(i + 3, b"\"#") } else { until(i + 2, b"\"") }
        } else {
            let quote = match (rest[0], l) {
                (b'"', _) => Some(b'"'),
                (b'\'', Language::Python | Language::TypeScript) => Some(b'\''),
                (b'`', Language::TypeScript | Language::Go) => Some(b'`'),
                // A letter in quotes, and not a lifetime or a primed name.
                (b'\'', Language::Rust | Language::Go | Language::Java)
                    if rest.get(1) == Some(&b'\\')
                        || rest.iter().skip(2).take(4).position(|c| *c == b'\'').is_some_and(|n| {
                            std::str::from_utf8(&rest[1..n + 2]).is_ok_and(|s| s.chars().count() == 1)
                        }) =>
                {
                    Some(b'\'')
                }
                _ => None,
            };
            match quote {
                Some(q) => {
                    let mut k = i + 1;
                    while k < b.len() && b[k] != q && (b[k] != b'\n' || q == b'`' || l == Language::Rust) {
                        k += if b[k] == b'\\' && !(q == b'`' && l == Language::Go) { 2 } else { 1 };
                    }
                    (k + 1).min(b.len())
                }
                None => {
                    out.push(rest[0]);
                    i += 1;
                    continue;
                }
            }
        };
        blank(&mut out, &b[i..end]);
        i = end;
    }
    // Only whole characters were kept or blanked, so nothing is replaced here.
    String::from_utf8_lossy(&out).into_owned()
}
fn word_before(b: &[u8], i: usize) -> bool {
    i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')
}

fn ident(s: &str) -> &str {
    let end = s.find(|c: char| !(c.is_alphanumeric() || "_'.$".contains(c))).unwrap_or(s.len());
    &s[..end]
}
fn after<'a>(s: &'a str, words: &[&str]) -> Option<&'a str> {
    words.iter().find_map(|w| s.strip_prefix(w)?.strip_prefix([' ', '\t']).map(str::trim_start))
}

/// What a line begins, if it begins something.
fn begins(l: Language, line: &str, real: &str, before: &str) -> Option<(String, What)> {
    let mut t = line.trim_start();
    let own = |name: &str| ident(name).to_owned();
    let named = |name: &str, what| (!ident(name).is_empty()).then(|| (own(name), what));
    match l {
        Language::Rust => {
            loop {
                let rest = if let Some(r) = t.strip_prefix("pub(") {
                    r.split_once(')').map(|r| r.1.trim_start())
                } else {
                    after(t, &["pub", "async", "unsafe", "default"]).or_else(|| {
                        after(t, &["const", "extern"])
                            .filter(|r| r.starts_with("fn ") || r.starts_with("unsafe ") || r.contains(" fn "))
                    })
                };
                match rest {
                    Some(r) => t = r,
                    None => break,
                }
            }
            if let Some(n) = after(t, &["fn"]) {
                let test = before.contains("test]") || before.contains("#[kani::proof") || before.contains("test(");
                return named(n, if test { What::Test } else { What::Function });
            }
            if let Some(n) = after(t, &["mod"]) {
                return named(n, What::Module);
            }
            if t.starts_with("impl") && !t.starts_with("impl_") {
                let of = t.trim_end().trim_end_matches('{').trim();
                return Some((of.to_owned(), What::Module));
            }
            after(t, &["struct", "enum", "trait", "type", "union"]).and_then(|n| named(n, What::Type))
        }
        Language::TypeScript => {
            for w in ["test(", "it(", "test.only(", "it.only(", "test.skip(", "it.skip("] {
                if t.starts_with(w) {
                    let text = real.trim_start()[w.len()..].trim_start();
                    let quote = text.chars().next().filter(|c| "\"'`".contains(*c))?;
                    let name = text[1..].split(quote).next().unwrap_or_default();
                    return Some((name.to_owned(), What::Test));
                }
            }
            while let Some(r) = after(
                t,
                &[
                    "export",
                    "default",
                    "async",
                    "declare",
                    "abstract",
                    "public",
                    "private",
                    "protected",
                    "static",
                    "readonly",
                    "override",
                ],
            ) {
                t = r;
            }
            if let Some(n) = after(t, &["function", "function*"]) {
                return named(n, What::Function);
            }
            if let Some(n) = after(t, &["class", "interface", "type", "enum"]) {
                return named(n, What::Type);
            }
            if let Some(n) = after(t, &["const", "let", "var"]) {
                let is_function = n.contains("=>") || n.contains("function");
                return if is_function { named(n, What::Function) } else { None };
            }
            // A method.
            let name = ident(t);
            let control = ["if", "for", "while", "switch", "catch", "return", "function", "super", "new", "await"];
            let ends = t.trim_end().ends_with('{');
            (ends
                && !name.is_empty()
                && !name.contains('.')
                && t[name.len()..].starts_with(['(', '<'])
                && !control.contains(&name))
            .then(|| (name.to_owned(), What::Function))
        }
        Language::Python => {
            let t = after(t, &["async"]).unwrap_or(t);
            if let Some(n) = after(t, &["def"]) {
                return named(n, if ident(n).starts_with("test") { What::Test } else { What::Function });
            }
            after(t, &["class"]).and_then(|n| named(n, What::Type))
        }
        Language::Go => {
            if let Some(n) = after(line, &["func"]) {
                let n = if n.starts_with('(') { n.split_once(')')?.1.trim_start() } else { n };
                let test = before.is_empty()
                    && ["Test", "Fuzz", "Benchmark"].iter().any(|p| n.starts_with(p))
                    && n.contains("testing.");
                return named(n, if test { What::Test } else { What::Function });
            }
            after(line, &["type"]).and_then(|n| named(n, What::Type))
        }
        Language::Java => {
            while let Some(r) = after(
                t,
                &[
                    "public",
                    "private",
                    "protected",
                    "static",
                    "final",
                    "abstract",
                    "synchronized",
                    "default",
                    "override",
                    "suspend",
                    "sealed",
                ],
            ) {
                t = r;
            }
            // Annotations on the same line.
            while t.starts_with('@') {
                t = t.split_once(' ')?.1.trim_start();
            }
            if let Some(n) = after(t, &["class", "interface", "enum", "record"]) {
                return named(n, What::Type);
            }
            let head = t.split_once('(')?.0;
            let (kind, name) = head.trim_end().rsplit_once([' ', '>']).unwrap_or(("", head));
            let control = ["if", "for", "while", "switch", "catch", "return", "new", "else", "throw", "do", "try"];
            let ok = !kind.is_empty()
                && !kind.contains(['=', '.', '('])
                && !name.contains('.')
                && !control.contains(&kind.split(' ').next().unwrap_or_default());
            let body = t.trim_end().ends_with('{') || t.trim_end().ends_with('}');
            let test = before.contains("@Test")
                || before.contains("@Property")
                || line.contains("@Test")
                || line.contains("@Property");
            (ok && body).then(|| named(name, if test { What::Test } else { What::Function })).flatten()
        }
        Language::Lean => {
            while let Some(r) = after(t, &["private", "protected", "noncomputable", "partial", "unsafe"]) {
                t = r;
            }
            while t.starts_with("@[") {
                t = t.split_once(']')?.1.trim_start();
            }
            if let Some(n) = after(t, &["theorem", "lemma"]) {
                return named(n, What::Theorem);
            }
            if let Some(n) = after(t, &["axiom", "opaque"]) {
                return named(n, What::Axiom);
            }
            if let Some(n) = after(t, &["structure", "inductive", "class", "abbrev"]) {
                return named(n, What::Type);
            }
            after(t, &["def", "instance"]).and_then(|n| named(n, What::Function))
        }
        Language::Tla => {
            let name = ident(line);
            let rest = line[name.len()..].trim_start();
            let rest = if rest.starts_with('(') { rest.split_once(')')?.1.trim_start() } else { rest };
            (!name.is_empty() && rest.starts_with("==")).then(|| (name.to_owned(), What::Function))
        }
    }
}

fn is_note(l: Language, real: &str) -> bool {
    let t = real.trim_start();
    match l {
        Language::Rust => t.starts_with("///") || t.starts_with("#["),
        Language::TypeScript | Language::Java => {
            t.starts_with('@')
                || t.starts_with("/**")
                || t.starts_with("* ")
                || t.starts_with("*/")
                || t == "*"
                || t.starts_with("//")
        }
        Language::Python => t.starts_with('@') || t.starts_with('#'),
        Language::Go => t.starts_with("//"),
        Language::Lean => t.starts_with("/--") || t.starts_with("@[") || t.ends_with("-/") || t.starts_with("--"),
        Language::Tla => t.starts_with("\\*") || t.starts_with("(*"),
    }
}

/// Everything named in a file, in order. What is inside something else comes after it.
pub fn symbols(l: Language, text: &str) -> Vec<Symbol> {
    symbols_in(l, text, &bare(l, text))
}
/// The same, for who has the bare text already.
pub fn symbols_in(l: Language, text: &str, bare: &str) -> Vec<Symbol> {
    let real: Vec<&str> = text.lines().collect();
    let lines: Vec<&str> = bare.lines().collect();
    let mut starts: Vec<usize> = vec![0];
    starts.extend(bare.char_indices().filter(|(_, c)| *c == '\n').map(|(i, _)| i + 1));
    let line_of = |at: usize| starts.partition_point(|s| *s <= at);
    let mut out: Vec<Symbol> = Vec::new();
    for (n, line) in lines.iter().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let mut from = n;
        while from > 0 && is_note(l, real[from - 1]) {
            from -= 1;
        }
        let before = real[from..n].join("\n");
        let Some((name, what)) = begins(l, line, real.get(n).copied().unwrap_or_default(), &before) else { continue };
        let to = match l {
            Language::Python => {
                let depth = |s: &str| s.len() - s.trim_start().len();
                let own = depth(line);
                let mut last = n;
                // A signature can go on over several lines before the colon.
                let (mut open, mut brackets) = (true, 0_i32);
                for (k, next) in lines.iter().enumerate().skip(n) {
                    if next.trim().is_empty() {
                        continue;
                    }
                    if k > n && !open && depth(next) <= own {
                        break;
                    }
                    for c in next.chars() {
                        match c {
                            '(' | '[' | '{' => brackets += 1,
                            ')' | ']' | '}' => brackets -= 1,
                            ':' if brackets <= 0 => {
                                open = false;
                                break;
                            }
                            _ => {}
                        }
                    }
                    last = k;
                }
                last + 1
            }
            Language::Lean | Language::Tla => {
                let mut last = n;
                for (k, next) in lines.iter().enumerate().skip(n + 1) {
                    let top = !next.starts_with([' ', '\t']) && !next.trim().is_empty();
                    // Conjunctions of a definition can start in the first column.
                    if top && !next.starts_with("/\\") && !next.starts_with("\\/") && !next.starts_with('|') {
                        break;
                    }
                    if !next.trim().is_empty() {
                        last = k;
                    }
                }
                last + 1
            }
            _ => line_of(end_of(bare, starts[n])),
        };
        let number = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        out.push(Symbol { name, what, from: number(from + 1), at: number(n + 1), to: number(to) });
    }
    out
}

/// Where a declaration with braces ends: at the brace that closes its body, or at a semicolon.
fn end_of(s: &str, from: usize) -> usize {
    let mut depth = 0_i32;
    let mut in_body = false;
    for (i, c) in s[from..].char_indices() {
        match c {
            '{' if depth == 0 => {
                in_body = true;
                depth += 1;
            }
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => {
                depth -= 1;
                if depth < 0 || (depth == 0 && c == '}' && in_body) {
                    return from + i;
                }
            }
            ';' if depth == 0 => return from + i,
            _ => {}
        }
    }
    s.len().saturating_sub(1)
}

/// The smallest piece that contains a line. Modules only count if nothing else does.
pub fn around(symbols: &[Symbol], line: u32) -> Option<&Symbol> {
    let inside = symbols.iter().filter(|s| s.from <= line && line <= s.to && s.what != What::Module);
    inside.min_by_key(|s| s.to - s.from)
}

/// The piece a tool calls `name`, such as `tests::adds` or `pkg.TestAdds`. With several of one
/// name, the one whose surroundings fit the rest of the name best.
pub fn named<'a>(symbols: &'a [Symbol], name: &str) -> Option<&'a Symbol> {
    let parts: Vec<&str> =
        name.split("::").flat_map(|p| if p.contains(' ') { vec![p] } else { p.split(['.', '/']).collect() }).collect();
    let last = parts.last()?;
    // Cases of one test: `test_adds[1-2]`, `adds(int)`.
    let plain = if last.contains(' ') { *last } else { last.split(['[', '(']).next().unwrap_or(last) };
    let fits = |s: &Symbol| {
        let around = symbols.iter().filter(|o| o.from <= s.from && s.to <= o.to && *o != s);
        around.filter(|o| parts.contains(&o.name.as_str())).count()
    };
    let whole = symbols.iter().filter(|s| s.name == name || s.name == plain);
    whole.filter(|s| s.what != What::Module).max_by_key(|s| (matches!(s.what, What::Test | What::Theorem), fits(s)))
}

/// Lines `from` to `to` of a text.
pub fn lines(text: &str, from: u32, to: u32) -> Cow<'_, str> {
    let from = (from as usize).saturating_sub(1);
    let count = (to as usize).saturating_sub(from);
    text.lines().skip(from).take(count).collect::<Vec<_>>().join("\n").into()
}

/// Whether a file holds tests, by its place and name.
pub fn is_test_file(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let folder = path
        .split('/')
        .rev()
        .skip(1)
        .any(|p| matches!(p, "test" | "tests" | "__tests__" | "e2e" | "spec" | "testdata" | "proofs"));
    folder
        || [".test.", ".spec."].iter().any(|m| file.contains(m))
        || file.starts_with("test_")
        || ["_test.py", "_test.go", "Test.java", "Tests.java"].iter().any(|e| file.ends_with(e))
}

/// Files that a program writes, or that are copied in, which nobody reads line by line.
pub fn is_generated(path: &str, start: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let locks = [
        "Cargo.lock",
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "go.sum",
        "poetry.lock",
        "uv.lock",
        "flake.lock",
        "Gemfile.lock",
    ];
    let head: String = start.lines().take(5).collect::<Vec<_>>().join("\n").to_lowercase();
    locks.contains(&file)
        || path.split('/').any(|p| matches!(p, "node_modules" | "vendor" | "dist" | "third_party"))
        || [".min.js", ".min.css", ".gen.ts", ".gen.go", ".pb.go", ".g.dart", "_pb2.py"]
            .iter()
            .any(|e| file.ends_with(e))
        || head.contains("@generated")
        || (head.contains("generated") && head.contains("do not edit"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(l: Language, s: &str) -> Vec<(String, What, u32, u32)> {
        symbols(l, s).into_iter().map(|s| (s.name, s.what, s.from, s.to)).collect()
    }

    #[test]
    fn pieces_are_found_in_each_language() {
        let rust = "/// Adds.\npub(crate) async fn add<'a>(x: &'a str) -> char {\n    let c = '{';\n    \"}\";\n    c\n}\nstruct A;\nimpl A {\n    fn b() {}\n}\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn adds() {\n    }\n}\n";
        assert_eq!(
            found(Language::Rust, rust),
            [
                ("add".into(), What::Function, 1, 6),
                ("A".into(), What::Type, 7, 7),
                ("impl A".into(), What::Module, 8, 10),
                ("b".into(), What::Function, 9, 9),
                ("tests".into(), What::Module, 11, 16),
                ("adds".into(), What::Test, 13, 15),
            ]
        );
        let ts = "export const go = async (x: number) => {\n  return `}${x}`;\n};\nclass A {\n  run(x: string) {\n    if (x) {\n    }\n  }\n}\ntest(\"it (really) works\", () => {\n});\n";
        assert_eq!(
            found(Language::TypeScript, ts),
            [
                ("go".into(), What::Function, 1, 3),
                ("A".into(), What::Type, 4, 9),
                ("run".into(), What::Function, 5, 8),
                ("it (really) works".into(), What::Test, 10, 11),
            ]
        );
        let py = "@given(x)\ndef test_a(\n    x,\n):\n    '''doc\n    def no(): '''\n    pass\n\nclass B:\n    def c(self): return 1\n\nx = 1\n";
        assert_eq!(
            found(Language::Python, py),
            [
                ("test_a".into(), What::Test, 1, 7),
                ("B".into(), What::Type, 9, 10),
                ("c".into(), What::Function, 10, 10),
            ]
        );
        let go = "func (s *S) Do(x int) error {\n\treturn nil\n}\nfunc TestDo(t *testing.T) {\n}\n";
        assert_eq!(found(Language::Go, go), [("Do".into(), What::Function, 1, 3), ("TestDo".into(), What::Test, 4, 5)]);
        let java = "class A {\n  @Test\n  void adds() {\n    if (x) { }\n  }\n  private static int b(int c) { return new B(c).d(); }\n}\n";
        assert_eq!(
            found(Language::Java, java),
            [("A".into(), What::Type, 1, 7), ("adds".into(), What::Test, 2, 5), ("b".into(), What::Function, 6, 6),]
        );
        let lean = "/-- Same. -/\ntheorem a (n : Nat) :\n    n = n := by\n  rfl\n\naxiom b : 1 = 2\n";
        assert_eq!(found(Language::Lean, lean), [("a".into(), What::Theorem, 1, 4), ("b".into(), What::Axiom, 6, 6)]);
        let tla = "One ==\n  /\\ a\n  /\\ b\n\nTwo(x) == x\n";
        assert_eq!(
            found(Language::Tla, tla),
            [("One".into(), What::Function, 1, 3), ("Two".into(), What::Function, 5, 5)]
        );
    }

    #[test]
    fn a_tools_name_leads_to_the_right_piece() {
        let s = symbols(
            Language::Rust,
            "mod a {\n fn go() {}\n}\nmod b {\n #[test]\n fn go() {}\n}\nmod c {\n #[test]\n fn go() {}\n}\n",
        );
        assert_eq!(named(&s, "shop::c::go").map(|s| s.at), Some(10));
        assert_eq!(named(&s, "shop::b::go").map(|s| s.at), Some(6));
        assert!(named(&s, "shop::b::stop").is_none());
        let p = symbols(Language::Python, "def test_a(x):\n  pass\n");
        assert!(named(&p, "test_shop::test_a[1-2]").is_some());
    }

    /// Anything can be in a repository.
    #[test]
    fn any_text_is_read_to_its_end() {
        let mut roll = 3_u64;
        let parts = [
            "fn a",
            "{",
            "}",
            "'",
            "\"",
            "\\",
            "/*",
            "*/",
            "\n",
            "é",
            "(",
            ")",
            "`",
            "r#\"",
            "def x",
            ":",
            "theorem é",
            "==",
            " ",
            "test(\"",
            "func (",
            "@",
            "#[",
        ];
        for l in [
            Language::Rust,
            Language::TypeScript,
            Language::Python,
            Language::Go,
            Language::Java,
            Language::Lean,
            Language::Tla,
        ] {
            for _ in 0..3000 {
                let mut s = String::new();
                for _ in 0..12 {
                    roll = roll.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                    s.push_str(parts[(roll >> 33) as usize % parts.len()]);
                }
                assert_eq!(bare(l, &s).len(), s.len());
                let many = u32::try_from(s.lines().count()).unwrap() + 1;
                assert!(symbols(l, &s).iter().all(|x| x.from <= x.at && x.at <= x.to && x.to <= many), "{s:?}");
            }
        }
    }
}
